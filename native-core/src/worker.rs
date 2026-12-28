use crate::wire::*;
use serde_json::json;
use std::{
    collections::HashSet,
    fs,
    io::{BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
const ROOT: &str = "/work/project";
const CLI: &str = "/usr/local/bin/opencode";
const BAD: &str = "worker_refused";
fn get(path: &str) -> R<String> {
    fs::read_to_string(path).map_err(|_| BAD)
}
fn quotas(mem: &str, pids: &str, cpu: &str) -> bool {
    let number = |x: &str| x.trim().parse::<u64>().unwrap_or(0);
    let parts = cpu.split_whitespace().collect::<Vec<_>>();
    (1..=1073741824).contains(&number(mem))
        && (1..=150).contains(&number(pids))
        && parts.len() == 2
        && number(parts[0]) > 0
        && number(parts[0]) <= number(parts[1]).saturating_mul(2)
}
fn limits() -> R<bool> {
    let status = get("/proc/self/status")?;
    for (k, v) in [
        ("CapEff:", "0000000000000000"),
        ("NoNewPrivs:", "1"),
        ("Seccomp:", "2"),
        ("Uid:", "65534\t65534\t65534\t65534"),
        ("Gid:", "65534\t65534\t65534\t65534"),
    ] {
        ensure(
            status
                .lines()
                .any(|line| line.strip_prefix(k).is_some_and(|s| s.trim() == v)),
            BAD,
        )?;
    }
    let mounts = get("/proc/self/mountinfo")?;
    for (path, flags) in [
        ("/", "ro"),
        ("/tmp", "nosuid,nodev,noexec"),
        ("/work", "nosuid,nodev,noexec"),
    ] {
        let mut lines = mounts
            .lines()
            .filter(|r| r.split_whitespace().nth(4) == Some(path));
        let line = lines.next().ok_or(BAD)?;
        ensure(
            lines.next().is_none() && (path == "/" || line.contains(" - tmpfs ")),
            BAD,
        )?;
        let opts = line.split_whitespace().nth(5).ok_or(BAD)?;
        ensure(
            flags.split(',').all(|k| opts.split(',').any(|v| v == k)),
            BAD,
        )?;
    }
    let dev = get("/proc/net/dev")?;
    ensure(
        dev.lines()
            .skip(2)
            .map(|l| l.split(':').next().unwrap_or("").trim())
            .eq(["lo"]),
        BAD,
    )?;
    ensure(
        ![
            "/var/run/docker.sock",
            "/etc/opencode",
            "/opencode.json",
            "/opencode.jsonc",
            "/work/opencode.json",
            "/work/opencode.jsonc",
        ]
        .iter()
        .any(|p| Path::new(p).exists()),
        BAD,
    )?;
    ensure(
        std::env::vars().all(|(key, v)| {
            v.is_empty()
                || matches!(
                    key.as_str(),
                    "PATH"
                        | "HOME"
                        | "HOSTNAME"
                        | "LANG"
                        | "TZ"
                        | "PYTHON_VERSION"
                        | "PYTHON_SHA256"
                )
        }),
        BAD,
    )?;
    for (key, n) in [
        (libc::RLIMIT_CPU, 45),
        (libc::RLIMIT_NPROC, 150),
        (libc::RLIMIT_NOFILE, 1024),
        (libc::RLIMIT_FSIZE, 33554432),
        (libc::RLIMIT_CORE, 0),
    ] {
        let mut r = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: r is writable for this synchronous system call.
        ensure(
            unsafe { libc::getrlimit(key, &mut r) } == 0 && r.rlim_cur == n && r.rlim_max == n,
            BAD,
        )?;
    }
    let cg = |key: &str| get(&format!("/sys/fs/cgroup/{key}.max")).unwrap_or_default();
    Ok(quotas(&cg("memory"), &cg("pids"), &cg("cpu")))
}
fn cli() -> Command {
    let mut c = Command::new(CLI);
    c.env_clear()
        .env("PATH", "/bin:/usr/bin:/usr/local/bin")
        .env("SHELL", "/bin/sh")
        .env("KRYZZ_LOCAL_STUB", "unused")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for name in [
        "HOME",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "TMPDIR",
        "TMP",
        "TEMP",
    ] {
        c.env(name, "/tmp");
    }
    c
}
fn cli_hash() -> R<String> {
    use sha2::{Digest, Sha256};
    let meta = fs::symlink_metadata(CLI).map_err(|_| BAD)?;
    ensure(meta.is_file() && meta.len() <= 512 * 1024 * 1024, BAD)?;
    let mut digest = Sha256::new();
    let mut file = fs::File::open(CLI).map_err(|_| BAD)?;
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|_| BAD)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
    }
    Ok(format!("{:x}", digest.finalize()))
}
fn info(args: &[&str]) -> R<String> {
    let mut c = cli().args(args).spawn().map_err(|_| BAD)?;
    let mut s = String::new();
    c.stdout
        .take()
        .ok_or(BAD)?
        .take(65537)
        .read_to_string(&mut s)
        .map_err(|_| BAD)?;
    ensure(s.len() <= 65536 && c.wait().is_ok_and(|r| r.success()), BAD)?;
    Ok(s.trim().to_owned())
}
fn next() -> R<V> {
    parse(read_line(&mut std::io::stdin().lock(), LIMIT)?.ok_or(BAD)?)
}
fn handle(mut stream: TcpStream) -> R<()> {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| BAD)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| BAD)?;
    let mut r = BufReader::new(&stream);
    ensure(
        read_line(&mut r, 160)?.as_deref() == Some(b"POST /v1/chat/completions HTTP/1.1\r\n"),
        BAD,
    )?;
    let mut length = None;
    let mut max = 16384;
    loop {
        let raw = read_line(&mut r, max)?.ok_or(BAD)?;
        max -= raw.len();
        if raw == b"\r\n" {
            break;
        }
        let (k, value) = std::str::from_utf8(&raw)
            .map_err(|_| BAD)?
            .split_once(':')
            .ok_or(BAD)?;
        ensure(
            !k.trim().eq_ignore_ascii_case("transfer-encoding") && k.trim() == k,
            BAD,
        )?;
        if k.eq_ignore_ascii_case("content-length") {
            ensure(length.is_none(), BAD)?;
            length = value.trim().parse::<usize>().ok();
            ensure(length.is_some(), BAD)?;
        }
    }
    let count = length.ok_or(BAD)?;
    ensure((1..=512000).contains(&count), BAD)?;
    let mut raw = vec![0; count];
    r.read_exact(&mut raw).map_err(|_| BAD)?;
    send(&json!({"type":"request","request":parse(raw)?}))?;
    let answer = next()?;
    ensure(answer["type"] == "response", BAD)?;
    let sse = txt(&answer["sse"])?;
    write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",sse.len(),sse).map_err(|_|BAD)
}
fn observe(row: V) -> R<()> {
    let event = txt(&row["type"])?;
    let p = &row["part"];
    let mut out = json!({"type":"event","session":txt(&row["sessionID"])?,"event":event,"message":txt(&p["messageID"])?});
    match event {
        "tool_use" => {
            out["tool"] = p["tool"].clone();
            out["call"] = p["id"].clone();
            out["status"] = p["state"]["status"].clone();
        }
        "step_finish" => out["reason"] = p["reason"].clone(),
        "text" | "step_start" => {}
        _ => return Err(BAD),
    }
    send(&out)
}
fn safe(path: &str) -> R<PathBuf> {
    ensure(
        !path.is_empty()
            && path.len() <= 170
            && path != "opencode.jsonc"
            && path != "opencode.json"
            && !path.contains("..")
            && path.split('/').count() <= 7
            && path.split('/').all(|s| {
                s.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
            }),
        BAD,
    )?;
    Ok(Path::new(ROOT).join(path))
}
fn inventory(root: &Path, names: &V, cfg: &str) -> R<V> {
    ensure(root.symlink_metadata().is_ok_and(|m| m.is_dir()), BAD)?;
    let mut expected = HashSet::from([root.join("opencode.jsonc")]);
    for name in obj(names)?.keys() {
        safe(name)?;
        let path = root.join(name);
        for entry in path.ancestors().take_while(|k| *k != root) {
            expected.insert(entry.to_owned());
        }
    }
    let mut dirs = vec![root.to_owned()];
    let mut result = json!({});
    let mut total = 0;
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).map_err(|_| BAD)? {
            let path = entry.map_err(|_| BAD)?.path();
            ensure(expected.remove(&path), BAD)?;
            let meta = path.symlink_metadata().map_err(|_| BAD)?;
            if meta.is_dir() {
                dirs.push(path);
                continue;
            }
            ensure(meta.is_file() && meta.nlink() == 1, BAD)?;
            let name = path
                .strip_prefix(root)
                .map_err(|_| BAD)?
                .to_str()
                .ok_or(BAD)?;
            if name == "opencode.jsonc" {
                ensure(
                    meta.len() == cfg.len() as u64
                        && fs::read_to_string(&path).is_ok_and(|s| s == cfg),
                    BAD,
                )?;
            } else {
                total += meta.len();
                ensure(
                    meta.len() <= 49152 && total <= 196608 && names.get(name).is_some(),
                    BAD,
                )?;
                result[name] = fs::read_to_string(&path).map_err(|_| BAD)?.into();
            }
        }
    }
    ensure(
        expected.is_empty() && obj(&result)?.len() == obj(names)?.len(),
        BAD,
    )?;
    Ok(result)
}
pub fn run() -> R<()> {
    // SAFETY: set a process-wide deadline in this dedicated single-session worker.
    unsafe {
        libc::alarm(100);
    }
    let cg = limits()?;
    let version = info(&["--version"])?;
    ensure(
        matches!(version.as_str(), "opencode v2.6.7" | "2.6.7" | "v2.6.7"),
        BAD,
    )?;
    let help = info(&["run", "--help"])?;
    ensure(
        ["--standalone", "--format", "--agent", "--model", "--title"]
            .iter()
            .all(|s| help.contains(s)),
        BAD,
    )?;
    let worker = hash(fs::read("/proc/self/exe").map_err(|_| BAD)?);
    send(
        &json!({"type":"ready","version":version,"cgroup":cg,"worker":worker,"cli_sha256":cli_hash()?}),
    )?;
    let session = next()?;
    if session == json!({"type":"probe"}) {
        return Ok(());
    }
    ensure(
        session["type"] == "run" && (cg || session["fixture"] == true),
        BAD,
    )?;
    fs::create_dir(ROOT).map_err(|_| BAD)?;
    for (name, s) in obj(&session["files"])? {
        let file = safe(name)?;
        fs::create_dir_all(file.parent().ok_or(BAD)?).map_err(|_| BAD)?;
        fs::write(file, txt(s)?).map_err(|_| BAD)?;
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| BAD)?;
    let addr = listener.local_addr().map_err(|_| BAD)?;
    let mut config = session["config"].clone();
    config["providers"]["kryzzroute"]["settings"]["baseURL"] = format!("http://{addr}/v1").into();
    let cfg = config.to_string();
    fs::write(Path::new(ROOT).join("opencode.jsonc"), &cfg).map_err(|_| BAD)?;
    std::thread::spawn(move || {
        for conn in listener.incoming().take(8) {
            if conn.map_err(|_| BAD).and_then(handle).is_err() {
                std::process::exit(76)
            }
        }
    });
    let model = format!("kryzzroute/{}", txt(&session["model"])?);
    let mut agent = cli()
        .args([
            "run",
            "--standalone",
            "--model",
            &model,
            "--agent",
            "kryzz",
            "--format",
            "json",
            "--title",
            "Kryzz workspace",
        ])
        .current_dir(ROOT)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| BAD)?;
    agent
        .stdin
        .take()
        .ok_or(BAD)?
        .write_all(txt(&session["prompt"])?.as_bytes())
        .map_err(|_| BAD)?;
    let mut lines = BufReader::new(agent.stdout.take().ok_or(BAD)?);
    let mut total = 0;
    while let Some(line) = read_line(&mut lines, 1048576)? {
        total += line.len();
        ensure(total <= 4194304, BAD)?;
        observe(parse(line)?)?;
    }
    ensure(agent.wait().is_ok_and(|s| s.success()), BAD)?;
    send(&json!({"type":"result","files":inventory(Path::new(ROOT), &session["files"],&cfg)?}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotas_must_all_hold() {
        assert!(quotas("1073741824", "150", "200000 100000"));
        for (mem, pids, cpu) in [
            ("max", "100", "1 1"),
            ("1024", "max", "1 1"),
            ("1024", "100", "max 1000"),
            ("1024", "100", "3 1"),
            ("1024", "151", "2 1"),
            ("0", "10", "2 1"),
        ] {
            assert!(!quotas(mem, pids, cpu));
        }
    }
    #[test]
    fn no_control_paths() {
        for name in [
            "../a",
            "/foo",
            ".git/hooks",
            "one//two",
            "opencode.json",
            "a/../../b",
        ] {
            assert!(safe(name).is_err());
        }
        assert!(safe("src/view.js").is_ok());
    }

    #[test]
    fn inventory_rejects_links_substitutions_and_added_files() {
        let folder = std::env::temp_dir().join(format!("kryzz-worker-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let base = folder.join("project");
        fs::create_dir(&base).unwrap();
        let src = base.join("view.js");
        let external = folder.join("data");
        let cfg = base.join("opencode.jsonc");
        let names = json!({"view.js":"ok"});
        fs::write(&cfg, "{}").unwrap();
        fs::write(&external, "unselected").unwrap();
        std::os::unix::fs::symlink(&external, &src).unwrap();
        assert!(inventory(&base, &names, "{}").is_err());
        fs::remove_file(&src).unwrap();
        fs::hard_link(&external, &src).unwrap();
        assert!(inventory(&base, &names, "{}").is_err());
        fs::remove_file(&src).unwrap();
        assert!(inventory(&base, &names, "{}").is_err());
        fs::write(&src, "ok").unwrap();
        assert_eq!(inventory(&base, &names, "{}").unwrap(), names);
        assert!(inventory(&base, &names, "modified").is_err());
        fs::write(base.join("extra"), "extra").unwrap();
        assert!(inventory(&base, &names, "{}").is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
