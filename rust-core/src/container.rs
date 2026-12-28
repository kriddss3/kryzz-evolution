//! Local Docker transport for the v0.3 browser-app checker.
//!
//! The trusted image and local Docker daemon supply the execution boundary.
//! Only the static worker enters argv. Candidate modules and inputs travel
//! over a private stdin pipe, with expected answers kept in Rust.
use crate::{dump, parse, safe_path, sha, snapshot, Project};
use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{mpsc, LazyLock},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

pub const DEFAULT_IMAGE: &str = "node:24-bookworm";
// Preserve the exact v0.3 worker including its leading and trailing LF.
const WORKER: &str = include_str!("container_worker.js");
const BLOCKED: &str = "Docker sandbox unavailable, unsafe or over limit. No score recorded.";
const UNPINNED: &str = "Pin a verified Docker sandbox with app runtime.";
const BAD_RESULT: &str = "Malformed sandbox observation. No score recorded.";
const CAP: usize = 65_536;
const WALL: Duration = Duration::from_secs(10);
static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9./:_@-]{0,140}$").unwrap());
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^sha256:[0-9a-f]{64}$").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^kryzz-[0-9a-f]{24}$").unwrap());
static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^v24\.[0-9]{1,5}\.[0-9]{1,5}$").unwrap());

#[cfg(windows)]
const ENDPOINT: &str = "--host=npipe:////./pipe/docker_engine";
#[cfg(not(windows))]
const ENDPOINT: &str = "--host=unix:///var/run/docker.sock";

fn cli() -> Result<&'static Path> {
    // Never resolve a tool from the project, PATH or a user-controlled variable.
    #[cfg(windows)]
    let known = [r"C:\Program Files\Docker\Docker\resources\bin\docker.exe"];
    #[cfg(target_os = "macos")]
    let known = ["/Applications/Docker.app/Contents/Resources/bin/docker"];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let known = ["/usr/bin/docker", "/usr/local/bin/docker"];
    for name in known {
        let path = Path::new(name);
        if path.is_file() && safe_path(path).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                // Reject writable install paths, including a writable ancestor.
                if path
                    .ancestors()
                    .any(|a| !a.metadata().is_ok_and(|m| m.mode() & 0o022 == 0))
                {
                    continue;
                }
            }
            return Ok(path);
        }
    }
    bail!("A trusted Docker CLI at a supported installation path is required.")
}

fn check(p: Option<&Project>, deadline: Instant) -> Result<()> {
    if let Some(p) = p {
        p.check()?;
    }
    ensure!(Instant::now() < deadline, "Sandbox deadline reached.");
    Ok(())
}

// All launches use a new, empty CLI configuration. Docker contexts, proxy
// presets, registry credentials and build environment variables stay out.
fn command(wd: &Path) -> Result<Command> {
    let mut c = Command::new(cli()?);
    c.env_clear()
        .env("HOME", wd)
        .env("USERPROFILE", wd)
        .env("TMPDIR", wd)
        .env("TEMP", wd)
        .env("TMP", wd)
        .current_dir(wd)
        .args([ENDPOINT, "--config"])
        .arg(wd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    for key in ["SystemRoot", "WINDIR"] {
        if let Some(value) = std::env::var_os(key) {
            c.env(key, value);
        }
    }
    Ok(c)
}

// Reap the specific CLI we spawned on every error, including partial pipe setup.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

pub(crate) fn transport(
    p: Option<&Project>,
    mut command: Command,
    input: Vec<u8>,
    cap: usize,
    deadline: Instant,
) -> Result<Vec<u8>> {
    check(p, deadline)?;
    let mut child = Running(command.spawn().context(BLOCKED)?);
    let mut stdin = child.0.stdin.take().context(BLOCKED)?;
    let stdout = child.0.stdout.take().context(BLOCKED)?;
    // Drain stdout concurrently so a full pipe in either direction cannot
    // disable deadline checks. Read one extra byte to distinguish truncation.
    enum Event {
        Sent(bool),
        Read(Option<Vec<u8>>),
    }
    let (tx, rx) = mpsc::channel();
    let writer = tx.clone();
    thread::Builder::new()
        .spawn(move || {
            let ok = stdin.write_all(&input).is_ok();
            drop(stdin);
            let _ = writer.send(Event::Sent(ok));
        })
        .context(BLOCKED)?;
    thread::Builder::new()
        .spawn(move || {
            let mut buf = Vec::new();
            let ok = stdout.take(cap as u64 + 1).read_to_end(&mut buf).is_ok();
            let _ = tx.send(Event::Read((ok && buf.len() <= cap).then_some(buf)));
        })
        .context(BLOCKED)?;
    let mut sent = false;
    let mut output = None;
    loop {
        check(p, deadline)?;
        for event in rx.try_iter() {
            match event {
                Event::Sent(true) => sent = true,
                Event::Read(Some(bytes)) => output = Some(bytes),
                _ => bail!(BLOCKED),
            }
        }
        if let Some(status) = child.0.try_wait().context(BLOCKED)? {
            ensure!(status.success(), BLOCKED);
            if sent {
                if let Some(bytes) = output {
                    return Ok(bytes);
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn workdir(p: Option<&Project>) -> Result<TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("kryzz-docker-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let wd = if let Some(p) = p {
        safe_path(&p.root)?;
        builder.tempdir_in(&p.root)?
    } else {
        builder.tempdir()?
    };
    safe_path(wd.path())?;
    Ok(wd)
}

fn validate_metadata(row: &Value) -> Result<&str> {
    let image = row["Id"]
        .as_str()
        .filter(|s| IMAGE.is_match(s))
        .context(BLOCKED)?;
    let cfg = row["Config"].as_object().context(BLOCKED)?;
    ensure!(
        row["Os"] == "linux"
            && ["Volumes", "Healthcheck"].iter().all(|&key| cfg
                .get(key)
                .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|o| o.is_empty()))),
        "Use a plain Linux Node 24 image without volumes or health checks."
    );
    if let Some(env) = cfg.get("Env").filter(|v| !v.is_null()) {
        for entry in env.as_array().context(BLOCKED)? {
            let (key, value) = entry
                .as_str()
                .and_then(|s| s.split_once('='))
                .context(BLOCKED)?;
            ensure!(
                matches!(
                    key,
                    "PATH" | "NODE_VERSION" | "YARN_VERSION" | "LANG" | "TZ" | "HOME"
                ) && value.len() <= 4096
                    && !value.chars().any(char::is_control),
                "Unexpected environment in runtime image."
            );
        }
    }
    Ok(image)
}

fn inspect(p: Option<&Project>, tag: &str, deadline: Instant) -> Result<String> {
    ensure!(TAG.is_match(tag), "Use a trusted local Docker image.");
    check(p, deadline)?;
    let wd = workdir(p)?;
    let mut c = command(wd.path())?;
    c.args(["image", "inspect", "--format", "{{json .}}", tag]);
    let raw = transport(
        p,
        c,
        Vec::new(),
        300_000,
        deadline.min(Instant::now() + Duration::from_secs(4)),
    )?;
    let row = parse(&raw).map_err(|_| anyhow::anyhow!(BLOCKED))?;
    Ok(validate_metadata(&row)?.to_owned())
}

fn launch<'a>(image: &'a str, name: &'a str) -> Result<Vec<&'a str>> {
    ensure!(IMAGE.is_match(image) && NAME.is_match(name), UNPINNED);
    Ok(vec![
        "run",
        "--pull=never",
        "--rm",
        "--name",
        name,
        "--interactive",
        "--network=none",
        "--ipc=none",
        "--read-only",
        "--user=65534:65534",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--log-driver=none",
        "--ulimit=cpu=4:4",
        "--ulimit=nproc=16:16",
        "--ulimit=nofile=64:64",
        "--ulimit=fsize=0:0",
        "--ulimit=core=0:0",
        "--stop-timeout=1",
        "--workdir=/",
        "--entrypoint=/usr/bin/prlimit",
        image,
        "--as=805306368:805306368",
        "--",
        "/usr/local/bin/node",
        "--jitless",
        "--max-old-space-size=48",
        "--v8-pool-size=1",
        "--no-addons",
        "--permission",
        "--allow-fs-read=/proc/self/limits",
        "--allow-fs-read=/proc/self/status",
        "--experimental-vm-modules",
        "--no-warnings",
        "-e",
        WORKER,
    ])
}

fn observe(p: Option<&Project>, image: &str, query: &Value, deadline: Instant) -> Result<Value> {
    check(p, deadline)?;
    let mut random = [0; 12];
    getrandom::fill(&mut random).map_err(|_| anyhow::anyhow!(BLOCKED))?;
    let name = format!(
        "kryzz-{}",
        random
            .iter()
            .map(|n| format!("{n:02x}"))
            .collect::<String>()
    );
    let wd = workdir(p)?;
    let mut c = command(wd.path())?;
    c.args(launch(image, &name)?);
    let payload = dump(query).into_bytes();
    ensure!(payload.len() <= 2_000_000, "Sandbox input too large.");
    match transport(p, c, payload, CAP, deadline.min(Instant::now() + WALL)) {
        Ok(bytes) => {
            check(p, deadline)?;
            parse(&bytes).map_err(|_| anyhow::anyhow!(BAD_RESULT))
        }
        Err(error) => {
            // Only our unpredictable disposable container. No project stop
            // check here: cancellation must still request bounded cleanup.
            if let Ok(mut cleanup) = command(wd.path()) {
                cleanup.args(["rm", "--force", &name]);
                let _ = transport(
                    None,
                    cleanup,
                    Vec::new(),
                    1024,
                    Instant::now() + Duration::from_secs(6),
                );
            }
            Err(error)
        }
    }
}

fn validate_proof(proof: &Value) -> Result<()> {
    let version = proof["version"]
        .as_str()
        .filter(|s| VERSION.is_match(s))
        .context(BLOCKED)?;
    ensure!(
        *proof
            == json!({"version":version,"uid":65534,"seccomp":true,"limits":{
                "Max cpu time":4,"Max open files":64,"Max processes":16,
                "Max address space":805306368,"Max file size":0,"Max core file size":0
            }}),
        "Container isolation self-check failed."
    );
    Ok(())
}

fn verify(p: Option<&Project>, image: &str, deadline: Instant) -> Result<Value> {
    let proof = observe(p, image, &json!({"op":"probe"}), deadline)?;
    validate_proof(&proof)?;
    Ok(proof)
}

/// Check the local daemon and image before accepting any evaluation inputs.
pub fn probe(image: &str, deadline: Instant) -> Result<Value> {
    ensure!(
        IMAGE.is_match(image) && inspect(None, image, deadline)? == image,
        UNPINNED
    );
    verify(None, image, deadline)
}

/// Bind a local tag once. Later work uses only its immutable image ID.
pub fn bind(p: &mut Project, tag: &str) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(180);
    let image = inspect(Some(p), tag, deadline)?;
    if p.data.get("app_runtime").is_some() {
        ensure!(
            runtime(p)? == image,
            "Use a fresh project to change the pinned runtime."
        );
    }
    let proof = verify(Some(p), &image, deadline)?;
    let record = json!({"image":image,"worker":sha(WORKER),"proof":proof});
    if let Some(old) = p.data.get("app_runtime") {
        ensure!(old == &record, "Runtime proof changed.");
    } else {
        p.data["app_runtime"] = record.clone();
        p.save("runtime-pinned", &image)?;
    }
    Ok(record)
}

/// Validate the stored receipt without contacting a daemon.
pub fn runtime(p: &Project) -> Result<String> {
    let pin = &p.data["app_runtime"];
    let image = pin["image"]
        .as_str()
        .filter(|s| IMAGE.is_match(s))
        .context(UNPINNED)?;
    ensure!(pin["worker"] == sha(WORKER), UNPINNED);
    validate_proof(&pin["proof"])?;
    Ok(image.to_owned())
}

/// Compare raw observations on the host. A broken build fails behavioral
/// checks but still permits literal checks. Transport failures abort grading.
pub fn grade(
    p: &Project,
    manifest: &Value,
    files: &BTreeMap<String, String>,
    deadline: Instant,
) -> Result<Value> {
    let start = Instant::now();
    check(Some(p), deadline)?;
    let image = runtime(p)?;
    snapshot::validate_grade(manifest, files)?;
    ensure!(inspect(Some(p), &image, deadline)? == image, UNPINNED);
    let proof = verify(Some(p), &image, deadline)?;
    ensure!(
        proof == p.data["app_runtime"]["proof"],
        "Runtime proof changed."
    );
    let modules: BTreeMap<_, _> = files
        .iter()
        .filter(|(k, _)| k.ends_with(".js") || k.ends_with(".mjs"))
        .collect();
    let linked = observe(
        Some(p),
        &image,
        &json!({"op":"link","files":modules}),
        deadline,
    )?;
    let build = linked == json!({"value":true});
    ensure!(build || linked == json!({"failed":true}), BAD_RESULT);
    let mut checks = json!({"build":build});
    for c in manifest["checks"].as_array().context(BAD_RESULT)? {
        check(Some(p), deadline)?;
        let id = c["id"].as_str().context(BAD_RESULT)?;
        let file = c["file"].as_str().context(BAD_RESULT)?;
        let ok = match c["kind"].as_str() {
            Some("call") if !build => false,
            Some("call") => {
                let query = json!({"op":"call","files":modules,"file":file,"name":c["name"],"args":c["args"]});
                let observed = observe(Some(p), &image, &query, deadline)?;
                if observed == json!({"failed":true}) {
                    false
                } else {
                    ensure!(
                        observed
                            .as_object()
                            .is_some_and(|obj| obj.len() == 1 && obj.contains_key("value")),
                        BAD_RESULT
                    );
                    dump(&observed["value"]) == dump(&c["expect"])
                }
            }
            Some(kind @ ("contains" | "absent")) => {
                files
                    .get(file)
                    .context(BAD_RESULT)?
                    .contains(c["text"].as_str().context(BAD_RESULT)?)
                    == (kind == "contains")
            }
            _ => bail!(BAD_RESULT),
        };
        checks[id] = json!(ok);
    }
    check(Some(p), deadline)?;
    let passed = checks
        .as_object()
        .context(BAD_RESULT)?
        .values()
        .all(|v| v == true);
    let wall_ms = (start.elapsed().as_secs_f64() * 100_000.0).round() / 100.0;
    Ok(
        json!({"runtime":image,"worker":sha(WORKER),"checks":checks,"passed":passed,"wall_ms":wall_ms}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_runtime_no_mounts_network_shell_or_pulls() {
        let id = format!("sha256:{}", "a".repeat(64));
        let name = format!("kryzz-{}", "0".repeat(24));
        let args = launch(&id, &name).unwrap();
        for f in [
            "--pull=never",
            "--rm",
            "--network=none",
            "--ipc=none",
            "--read-only",
            "--user=65534:65534",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--log-driver=none",
            "--ulimit=cpu=4:4",
            "--ulimit=nproc=16:16",
            "--ulimit=nofile=64:64",
            "--ulimit=fsize=0:0",
            "--ulimit=core=0:0",
            "--entrypoint=/usr/bin/prlimit",
            "--as=805306368:805306368",
            "/usr/local/bin/node",
            "--jitless",
            "--max-old-space-size=48",
            "--no-addons",
            "--permission",
        ] {
            assert!(args.contains(&f), "Missing isolation setting {f}");
        }
        for prefix in [
            "--mount",
            "--volume",
            "-v",
            "sh",
            "--privileged",
            "--allow-child-process",
            "--allow-worker",
            "--env",
            "--device",
        ] {
            assert!(!args
                .iter()
                .any(|s| *s == prefix || s.starts_with(&format!("{prefix}="))));
        }
        assert!(!WORKER.contains("expect"));
        assert_eq!(args.last(), Some(&WORKER));
        assert_eq!(
            sha(WORKER),
            "5e260e85ed88ed54d548262cad653f511ae9b75c0d9989ac1be7e78f5f90ddcb"
        );
        assert!(launch("node:latest", &name).is_err());
        assert!(launch(&id, "foreign").is_err());
    }

    #[test]
    fn reject_unsafe_image_metadata_before_probe() {
        let id = format!("sha256:{}", "1".repeat(64));
        let good =
            json!({"Id":id,"Os":"linux","Config":{"Env":["PATH=/usr/bin","NODE_VERSION=24.0.0"]}});
        assert_eq!(validate_metadata(&good).unwrap(), id);
        for config in [
            json!({"Volumes":{"/etc":{}}}),
            json!({"Healthcheck":{"Test":["none"]}}),
            json!({"Env":["NODE_OPTIONS=--inspect"]}),
            json!({"Env":["LD_PRELOAD=/bad"]}),
            json!({"Env":"PATH=test"}),
            json!({"Env":["PATH=/usr/bin\nBAD=value"]}),
        ] {
            let mut row = good.clone();
            row["Config"] = config;
            assert!(validate_metadata(&row).is_err());
        }
        assert!(validate_metadata(&json!({"Id":id,"Os":"windows","Config":{}})).is_err());
        assert!(validate_metadata(&json!({"Id":"tag","Os":"linux","Config":{}})).is_err());
    }

    #[test]
    fn probe_requires_exact_isolation_proof() {
        let proof = json!({"version":"v24.1.0","uid":65534,"seccomp":true,"limits":{
            "Max cpu time":4,"Max open files":64,"Max processes":16,
            "Max address space":805306368,"Max file size":0,"Max core file size":0}});
        validate_proof(&proof).unwrap();
        for (key, val) in [
            ("uid", json!(0)),
            ("version", json!("v22.1.0")),
            ("seccomp", json!(false)),
            ("limits", json!({})),
            ("extra", json!(false)),
        ] {
            let mut changed = proof.clone();
            changed[key] = val;
            assert!(validate_proof(&changed).is_err());
        }
        for k in proof["limits"].as_object().unwrap().keys() {
            let mut changed = proof.clone();
            changed["limits"][k] = json!(1);
            assert!(validate_proof(&changed).is_err());
        }
    }
}
