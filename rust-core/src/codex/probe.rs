//! Only these four fixed invocations are supported. No prompt, account data,
//! login flow, app server, exec operation or arbitrary argument passthrough.
use crate::{desktop, safe_path};
use anyhow::{ensure, Context, Result};
use clap::Args;
use serde_json::{json, Value};
use std::{
    env,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Args)]
pub struct Probe {
    /// Absolute path to the separately trusted native codex or codex.exe.
    #[arg(long)]
    pub(super) executable: PathBuf,
    /// SHA-256 of that reviewed installation. Never take it from a project.
    #[arg(long)]
    pub(super) sha256: String,
}

#[derive(Debug)]
struct Unavailable;
impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Status command unavailable.")
    }
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

enum Step {
    Version,
    Help,
    LoginHelp,
    Status,
}
impl Step {
    fn argv(&self) -> &'static [&'static str] {
        match self {
            Self::Version => &["--version"],
            Self::Help => &["--help"],
            Self::LoginHelp => &["login", "--help"],
            Self::Status => &["login", "status"],
        }
    }
}

fn private_temp() -> Result<tempfile::TempDir> {
    let mut b = tempfile::Builder::new();
    b.prefix("kryzz-codex-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        b.permissions(std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(target_os = "linux")]
    let d = b.tempdir_in("/tmp")?;
    #[cfg(not(target_os = "linux"))]
    let d = b.tempdir()?;
    desktop::private(d.path())?;
    Ok(d)
}

fn user_dir() -> Result<PathBuf> {
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .context("User home required.")?;
    ensure!(home.is_absolute() && home.is_dir(), "User home required.");
    safe_path(&home)?;
    // Never infer a different account when a deployment uses a custom home.
    if let Some(custom) = env::var_os("CODEX_HOME") {
        ensure!(
            custom == home.join(".codex"),
            "Default Codex home required."
        );
    }
    Ok(home)
}

fn invoke(path: &Path, file: &File, step: Step, end: Instant) -> Result<(i32, String)> {
    let cwd = private_temp()?;
    let isolated = private_temp()?;
    let mut cmd = desktop::isolated(path, file, cwd.path());
    let actual = matches!(step, Step::Status);
    let home = if actual {
        user_dir()?
    } else {
        isolated.path().to_owned()
    };
    cmd.args(step.argv())
        .env("HOME", &home)
        .env("LANG", "C")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        cmd.env("USERPROFILE", &home)
            .env("TEMP", isolated.path())
            .env("TMP", isolated.path());
        for key in ["SystemRoot", "WINDIR"] {
            if let Some(v) = env::var_os(key) {
                cmd.env(key, v);
            }
        }
    }
    ensure!(Instant::now() < end, "Probe deadline.");
    let mut child = Running(cmd.spawn().context(Unavailable)?);
    // CLI versions use different streams for status. Never print, persist or
    // pass through either stream. Bound both and also bound the time to EOF.
    let limit = if actual { 2048 } else { 32768 };
    let (tx, rx) = mpsc::sync_channel(2);
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(child.0.stdout.take().context("Missing output.")?),
        Box::new(child.0.stderr.take().context("Missing diagnostic.")?),
    ];
    for (index, pipe) in pipes.into_iter().enumerate() {
        let tx = tx.clone();
        thread::Builder::new().spawn(move || {
            let mut bytes = Vec::new();
            let ok = pipe.take(limit + 1).read_to_end(&mut bytes).is_ok()
                && bytes.len() <= limit as usize;
            let _ = tx.send((index, ok.then_some(bytes)));
        })?;
    }
    drop(tx);
    let mut lines = Vec::new();
    let mut received = 0;
    loop {
        ensure!(Instant::now() < end, "Probe deadline.");
        for (index, bytes) in rx.try_iter() {
            received += 1;
            let data = bytes.context("Output limit.")?;
            // For --help and --version only stdout defines the contract.
            // Codex warns on stderr about skipped helper aliases in a temp home.
            // A status response must still use exactly one unambiguous stream.
            if index == 1 && !actual {
                continue;
            }
            let line = std::str::from_utf8(&data)?.trim();
            if !line.is_empty() {
                lines.push(line.to_owned());
            }
        }
        if let Some(exit) = child.0.try_wait()? {
            if received == 2 {
                ensure!(lines.len() == 1, "Ambiguous response.");
                return Ok((exit.code().context("Interrupted.")?, lines.remove(0)));
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn classify(path: &Path, file: &File, end: Instant) -> Result<(&'static str, Option<String>)> {
    let (code, version) = invoke(path, file, Step::Version, end)?;
    let Some(number) = version.strip_prefix("codex-cli ") else {
        return Ok(("unknown", None));
    };
    if code != 0
        || !regex::Regex::new(
            r"^[0-9]{1,3}\.[0-9]{1,5}\.[0-9]{1,4}(-(alpha|beta|rc)\.[0-9]{1,4})?$",
        )?
        .is_match(number)
    {
        return Ok(("unknown", None));
    }
    let version = Some(number.to_owned());
    let (code, help) = invoke(path, file, Step::Help, end)?;
    if code != 0
        || ![
            "--sandbox",
            "read-only",
            "--ask-for-approval",
            "--disable",
            "--model",
            "--config",
        ]
        .iter()
        .all(|s| help.contains(s))
    {
        return Ok(("unsupported", version));
    }
    let (code, login) = invoke(path, file, Step::LoginHelp, end)?;
    if code != 0 || !login.contains("status") {
        return Ok(("unsupported", version));
    }
    let (code, login) = invoke(path, file, Step::Status, end)?;
    Ok((
        match (code, login.as_str()) {
            (0, "Logged in using ChatGPT") => "chatgpt",
            (1, "Not logged in") => "login_required",
            (0, _) if !login.contains(['\r', '\n']) && login.starts_with("Logged in using ") => {
                "other_login"
            }
            _ => "unknown",
        },
        version,
    ))
}

pub(super) fn status(args: &Probe) -> Value {
    let result = |state: &str, version: Option<String>| {
        json!({
            "schema":"kryzz.codex-status/v1","state":state,"chatgpt":state=="chatgpt",
            "cli_version":version,"model_calls":0,"automated":false,"quota_verified":false,
            "login_command":["codex","login"],"status_command":["codex","login","status"]
        })
    };
    let path = &args.executable;
    let name = if cfg!(windows) { "codex.exe" } else { "codex" };
    if !cfg!(any(target_os = "linux", windows)) {
        return result("unsupported", None);
    }
    if !path.is_absolute()
        || path.file_name().and_then(|s| s.to_str()) != Some(name)
        || args.sha256.len() != 64
        || !args.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || safe_path(path).is_err()
    {
        return result("untrusted", None);
    }
    if !path.exists() {
        return result("unavailable", None);
    }
    let Ok(file) = desktop::image(path) else {
        return result("untrusted", None);
    };
    if desktop::verify(&file, &args.sha256.to_ascii_lowercase()).is_err() {
        return result("untrusted", None);
    }
    let end = Instant::now() + Duration::from_secs(8);
    match classify(path, &file, end) {
        _ if Instant::now() >= end => result("timeout", None),
        Ok((state, version)) => result(state, version),
        Err(e) if e.is::<Unavailable>() => result("unavailable", None),
        Err(_) => result("unknown", None),
    }
}
