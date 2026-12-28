//! Host-only Docker transport. Never inherit a provider key, account, context, bind mount or proxy.
use crate::{
    limit::Limit,
    safety::{matches, random_id},
    wire::*,
};
use serde_json::json;
use std::{
    fs,
    io::{BufReader, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};
const BLOCK: &str = "docker_refused";
pub fn pin(image: &str) -> R<()> {
    ensure(matches(image, r"^sha256:[0-9a-f]{64}$"), "need_image_id")
}
#[cfg(windows)]
const LOCAL: &str = "--host=npipe:////./pipe/docker_engine";
#[cfg(not(windows))]
const LOCAL: &str = "--host=unix:///var/run/docker.sock";
fn binary() -> R<PathBuf> {
    #[cfg(windows)]
    let allowed = [r"C:\Program Files\Docker\Docker\resources\bin\docker.exe"];
    #[cfg(not(windows))]
    let allowed = ["/usr/bin/docker", "/usr/local/bin/docker"];
    allowed
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
        .ok_or("local_docker_required")
}
struct Context(PathBuf);
impl Drop for Context {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}
impl Context {
    fn new() -> R<Self> {
        let dir = std::env::temp_dir().join(format!("kryzz-{}", random_id(24)?));
        ensure(dir.is_absolute(), BLOCK)?;
        let mut b = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        b.create(&dir).map_err(|_| BLOCK)?;
        Ok(Self(dir))
    }
    fn command(&self) -> R<Command> {
        let mut cmd = Command::new(binary()?);
        cmd.env_clear()
            .arg(LOCAL)
            .arg("--config")
            .arg(&self.0)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        for k in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(k) {
                cmd.env(k, v);
            }
        }
        Ok(cmd)
    }
}
pub fn base(name: &str) -> Vec<String> {
    [
        "run",
        "--rm",
        "--name",
        name,
        "--interactive",
        "--pull=never",
        "--network=none",
        "--ipc=none",
        "--read-only",
        "--user=65534:65534",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--log-driver=none",
        "--ulimit=core=0:0",
        "--stop-timeout=1",
    ]
    .map(String::from)
    .to_vec()
}
fn worker_args(image: &str, name: &str) -> Vec<String> {
    let mut args = base(name);
    args.extend(
        [
            "--memory=1g",
            "--memory-swap=1g",
            "--cpus=2",
            "--pids-limit=150",
            "--ulimit=cpu=45:45",
            "--ulimit=nproc=150:150",
            "--ulimit=nofile=1024:1024",
            "--ulimit=fsize=33554432:33554432",
            "--tmpfs=/tmp:rw,nosuid,nodev,noexec,size=170m,mode=1777",
            "--tmpfs=/work:rw,nosuid,nodev,noexec,size=8m,mode=1777",
            "--env=GPG_KEY=",
            "--workdir=/tmp",
            "--entrypoint=/usr/local/bin/kryzz-native-worker",
            image,
        ]
        .map(String::from),
    );
    args
}
pub fn name() -> R<String> {
    Ok(format!("kryzz-{}", random_id(24)?))
}
struct Job {
    ctx: Context,
    child: Child,
    key: Option<String>,
    finished: bool,
}
impl Job {
    fn launch(args: Vec<String>, key: Option<String>) -> R<Self> {
        let ctx = Context::new()?;
        let child = ctx.command()?.args(args).spawn().map_err(|_| BLOCK)?;
        Ok(Self {
            child,
            ctx,
            key,
            finished: false,
        })
    }
    fn finish(&mut self, limit: Limit) -> R<()> {
        loop {
            limit.left()?;
            if let Some(status) = self.child.try_wait().map_err(|_| BLOCK)? {
                ensure(status.success(), "sandbox_failed")?;
                self.finished = true;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(12));
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(k) = &self.key
            && let Ok(mut cmd) = self.ctx.command()
            && let Ok(mut p) = cmd
                .args(["rm", "--force", k])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .spawn()
        {
            let end = Instant::now() + Duration::from_secs(6);
            while Instant::now() < end {
                if p.try_wait().ok().flatten().is_some() {
                    return;
                }
                thread::sleep(Duration::from_millis(30));
            }
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}
pub fn once(
    args: Vec<String>,
    key: Option<String>,
    input: Vec<u8>,
    cap: usize,
    limit: Limit,
) -> R<V> {
    limit.left()?;
    let mut job = Job::launch(args, key)?;
    let mut w = job.child.stdin.take().ok_or(BLOCK)?;
    let r = job.child.stdout.take().ok_or(BLOCK)?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = w.write_all(&input);
    });
    thread::spawn(move || {
        let mut b = Vec::new();
        if r.take((cap + 1) as u64).read_to_end(&mut b).is_ok() && b.len() <= cap {
            let _ = tx.send(b);
        }
    });
    let answer = limit.receive(&rx)?;
    job.finish(limit)?;
    parse(answer)
}
fn inspect(row: &V, image: &str) -> R<()> {
    let config = &row["Config"];
    ensure(
        row["Id"] == image && row["Os"] == "linux" && config.is_object(),
        "unexpected_image",
    )?;
    for k in ["Volumes", "Healthcheck", "Entrypoint"] {
        let v = &config[k];
        ensure(
            v.is_null() || v == &json!([]) || v == &json!({}),
            "image_hooks_or_mounts",
        )?;
    }
    if let Some(vars) = config.get("Env").filter(|v| !v.is_null()) {
        for v in arr(vars)? {
            ensure(
                matches!(
                    txt(v)?.split('=').next(),
                    Some(
                        "PATH"
                            | "LANG"
                            | "TZ"
                            | "HOME"
                            | "GPG_KEY"
                            | "PYTHON_VERSION"
                            | "PYTHON_SHA256"
                    )
                ),
                "unexpected_image_environment",
            )?;
        }
    }
    Ok(())
}
type Rx = Receiver<R<Option<Vec<u8>>>>;
pub struct Session {
    job: Job,
    incoming: Rx,
    outgoing: SyncSender<Vec<u8>>,
    pub info: V,
}
impl Session {
    pub fn open(image: &str, worker: &str, limit: Limit) -> R<Self> {
        pin(image)?;
        ensure(matches(worker, r"^[a-f0-9]{64}$"), "need_worker_hash")?;
        let args = ["image", "inspect", "--format", "{{json .}}", image]
            .map(String::from)
            .to_vec();
        inspect(&once(args, None, vec![], 300000, limit.shorter(12))?, image)?;
        let id = name()?;
        let mut job = Job::launch(worker_args(image, &id), Some(id))?;
        let mut w = job.child.stdin.take().ok_or(BLOCK)?;
        let mut r = BufReader::new(job.child.stdout.take().ok_or(BLOCK)?);
        let (tx, incoming) = mpsc::sync_channel(12);
        let (outgoing, rx) = mpsc::sync_channel::<Vec<u8>>(2);
        thread::spawn(move || {
            for _ in 0..72 {
                let row = read_line(&mut r, LIMIT);
                let end = !matches!(row, Ok(Some(_)));
                if tx.send(row).is_err() || end {
                    return;
                }
            }
        });
        thread::spawn(move || {
            for buf in rx {
                if w.write_all(&buf).and_then(|()| w.flush()).is_err() {
                    return;
                }
            }
        });
        let mut session = Self {
            job,
            incoming,
            outgoing,
            info: V::Null,
        };
        let info = session.next(limit)?.ok_or("sandbox_preflight_failed")?;
        ensure(
            info["type"] == "ready"
                && info["worker"] == worker
                && matches(txt(&info["cli_sha256"])?, r"^[a-f0-9]{64}$")
                && info["cgroup"].is_boolean()
                && matches!(
                    txt(&info["version"])?,
                    "opencode v2.6.7" | "2.6.7" | "v2.6.7"
                ),
            "unverified_runtime",
        )?;
        session.info = info;
        Ok(session)
    }
    fn send(&self, v: &V, limit: Limit) -> R<()> {
        limit.left()?;
        let mut raw = v.to_string().into_bytes();
        raw.push(b'\n');
        ensure(raw.len() <= LIMIT, "frame_too_large")?;
        self.outgoing
            .try_send(raw)
            .map_err(|_| "worker_backpressure")
    }
    fn next(&self, limit: Limit) -> R<Option<V>> {
        limit.receive(&self.incoming)??.map(parse).transpose()
    }
    pub fn probe(mut self, limit: Limit) -> R<V> {
        self.send(&json!({"type":"probe"}), limit)?;
        ensure(self.next(limit)?.is_none(), "unexpected_probe_data")?;
        self.job.finish(limit)?;
        Ok(
            json!({"schema":"kryzz.native-probe/v1","cli":self.info["version"],"cli_sha256":self.info["cli_sha256"],"worker":self.info["worker"],"live_supported":self.info["cgroup"]}),
        )
    }
    pub fn exchange(
        mut self,
        init: V,
        limit: Limit,
        mut handle: impl FnMut(V) -> R<Option<V>>,
    ) -> R<V> {
        ensure(
            self.info["cgroup"] == true || init["fixture"] == true,
            "live_requires_cgroup_v2",
        )?;
        self.send(&init, limit)?;
        let mut result = None;
        while let Some(v) = self.next(limit)? {
            ensure(result.is_none(), "late_worker_data")?;
            if v["type"] == "result" {
                result = Some(v["files"].clone());
            } else if let Some(row) = handle(v)? {
                self.send(&row, limit)?;
            }
        }
        self.job.finish(limit)?;
        result.ok_or("missing_result")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_implicit_daemon_or_credentials() {
        let args = worker_args("id", "name");
        for flag in [
            "--network=none",
            "--pull=never",
            "--ipc=none",
            "--user=65534:65534",
            "--cap-drop=ALL",
            "--memory=1g",
            "--pids-limit=150",
            "--cpus=2",
            "--read-only",
            "--security-opt=no-new-privileges",
        ] {
            assert!(args.iter().any(|v| v == flag));
        }
        assert!(args.iter().all(|s| !s.contains("mount")
            && !s.starts_with("--privileged")
            && !s.contains("API_KEY")));
        assert!(pin("latest").is_err())
    }
    #[test]
    fn reject_image_hooks() {
        for config in [
            json!({"Env":["CUSTOM=value"]}),
            json!({"Volumes":{"/data":{}}}),
            json!({"Healthcheck":{"Test":["command"]}}),
            json!({"Entrypoint":["other"]}),
        ] {
            assert!(inspect(&json!({"Config":config,"Id":"id","Os":"linux"}), "id").is_err());
        }
    }
}
