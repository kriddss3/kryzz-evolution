//! Fixed command bridge for the local Kryzz CLI. Only a trusted harness path
//! belongs in --harness. No directory picked in the GUI is an import root.
use crate::{
    catalog::{valid_slug, Catalog, Route},
    diff::{self, Line},
};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, String>;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const CLI_MISSING:&str="Kryzz unavailable. Install Python 3.11+ and Kryzz or launch with --harness pointing to the trusted source root.";
const IO_ERROR: &str =
    "Private demo storage unavailable. Check permissions and avoid links or shared locations.";
const FOREIGN: &str =
    "This project does not match the retry fixture. Choose a fresh desktop project.";
const STALE: &str = "The stored receipt differs from the project status. Reload before continuing.";

// Only complete, internally consistent receipts count toward the display.
// The CLI remains the sole authority for the gate and for activation.
fn checks_for(row: &Value, expected: usize) -> Option<Vec<bool>> {
    let checks = row["checks"].as_array()?;
    if checks.len() != expected || checks.is_empty() {
        return None;
    }
    let result = checks
        .iter()
        .map(Value::as_bool)
        .collect::<Option<Vec<_>>>()?;
    (row["passed"] == result.iter().all(|v| *v)).then_some(result)
}

fn training_checks(row: &Value) -> Option<Vec<bool>> {
    checks_for(row, diff::TASK["checks"].as_array()?.len())
}

fn comparison(proposal: &Value) -> Option<Vec<bool>> {
    // Keep the denominator fixed to the pinned fixture even if a stop
    // happened after one complete split and before the next one.
    static SUITE: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::from_str(diff::SUITE).expect("embedded suite"));
    let mut result = Vec::new();
    for split in ["train", "validation", "holdout"] {
        let mut rows = proposal["evidence"][split]["pairs"].as_array()?.iter();
        for task in SUITE["tasks"]
            .as_array()?
            .iter()
            .filter(|t| t["split"] == split)
        {
            let row = rows.next()?;
            let count = task["checks"].as_array()?.len();
            checks_for(&row["old"], count)?;
            checks_for(&row["new"], count)?;
            result.push(row["new"]["passed"].as_bool()?);
        }
        if rows.next().is_some() {
            return None;
        }
    }
    Some(result)
}

fn validate_run(run: &Value, key: &str) -> Result<()> {
    if run["id"] != key
        || run["task"] != "retry"
        || run["suite"] != "retry-v1"
        || run["config"]["backend"] != "repair"
        || run["source_sha256"] != diff::digest(diff::source())
        || run["trusted_sha256"] != diff::digest(diff::SUITE)
        || training_checks(run).is_none()
    {
        return Err(
            "The run receipt is incomplete or belongs to another task. Inspect it with the CLI."
                .into(),
        );
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Cli {
    pub runtime: crate::runtime::Runtime,
    pub root: Option<PathBuf>,
    pub home: PathBuf,
    pub project: String,
}

#[derive(Default, Clone, Debug)]
pub struct Snapshot {
    pub status: Value,
    pub routes: Value,
    pub plan: Value,
    pub skills: Value,
    pub run: Value,
    pub proposal: Value,
    pub rows: Option<Vec<Line>>,
    pub catalog: Catalog,
    pub version: String,
}

impl Snapshot {
    /// Pin exactly the receipt the confirmation dialog displayed. The CLI
    /// still recomputes its own evidence before promotion.
    pub fn reviewed(&self) -> String {
        diff::digest(&self.proposal.to_string())
    }
    pub fn state(&self) -> &str {
        self.proposal["state"].as_str().unwrap_or("idle")
    }
    pub fn active(&self) -> bool {
        self.status["active"]["retry-bounds"].as_u64().unwrap_or(0) > 0
    }
    pub fn stopped(&self) -> bool {
        self.status["stopped"] == true
    }
    pub fn loaded(&self) -> bool {
        self.status.is_object()
    }
    pub fn checks(&self) -> Vec<bool> {
        training_checks(&self.run).unwrap_or_default()
    }
    pub fn pairs(&self) -> Vec<bool> {
        comparison(&self.proposal).unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub enum Action {
    Load,
    Run,
    Replay,
    Verify(String),
    Approve(String, String),
    Reject(String, String),
    Rollback(String),
    Resume,
    Save(Route),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Build,
    Critique,
    Verify,
}
impl Phase {
    pub fn title(self) -> &'static str {
        match self {
            Self::Build => "Build",
            Self::Critique => "Critique",
            Self::Verify => "Verify",
        }
    }
}

fn private_dir(path: &Path) -> Result<()> {
    if path.ancestors().any(link) {
        return Err(IO_ERROR.into());
    }
    let mut d = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        d.mode(0o700);
    }
    d.recursive(true).create(path).map_err(|_| IO_ERROR)?;
    if !path.is_dir() || link(path) {
        return Err(IO_ERROR.into());
    }
    Ok(())
}

pub(crate) fn link(p: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if p.symlink_metadata()
            .is_ok_and(|m| m.file_attributes() & 0x400 != 0)
        {
            return true;
        }
    }
    p.is_symlink()
}

fn safe_read(p: &Path) -> Result<String> {
    if link(p) || !p.is_file() {
        return Err(IO_ERROR.into());
    }
    let mut data = String::new();
    File::open(p)
        .and_then(|f| f.take(65537).read_to_string(&mut data))
        .map_err(|_| IO_ERROR)?;
    if data.len() > 65536 {
        return Err(IO_ERROR.into());
    }
    Ok(data)
}

fn write_new(path: &Path, data: &str) -> Result<()> {
    File::create_new(path)
        .and_then(|mut f| f.write_all(data.as_bytes()))
        .map_err(|_| IO_ERROR.into())
}

// Resolve only from the desktop executable, never the shell's current
// directory or the project. The embedded runtime's ._pth includes ../core.
#[cfg(any(windows, test))]
fn bundled_python(exe: &Path) -> Option<PathBuf> {
    let bin = exe.parent()?;
    if bin.file_name()? != "bin" || exe.file_name()? != "kryzz-desktop.exe" {
        return None;
    }
    let release = bin.parent()?;
    let python = release.join("runtime/python.exe");
    let entry = release.join("core/kryzz/__main__.py");
    let pth = release.join("runtime/python314._pth");
    if safe_read(&pth).ok()?.lines().collect::<Vec<_>>() != ["python314.zip", ".", r"..\core"] {
        return None;
    }
    let marker = release.join("KRYZZ-RELEASE.json");
    if [&python, &entry, &marker]
        .iter()
        .all(|p| p.is_file() && !p.ancestors().any(link))
    {
        Some(python)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn linux_bundle(exe: &Path) -> Result<Option<PathBuf>> {
    let Some(bin) = exe
        .parent()
        .filter(|p| p.ends_with("bin") && exe.ends_with("kryzz-desktop"))
    else {
        return Ok(None);
    };
    let Some(release) = bin.parent() else {
        return Ok(None);
    };
    let marker = bin.join("kryzz-desktop.version");
    let core = release.join("core");
    if !marker.exists() && !link(&marker) && !core.join("kryzz").exists() {
        return Ok(None);
    }
    if safe_read(&marker)
        .ok()
        .is_none_or(|s| s.trim() != env!("CARGO_PKG_VERSION"))
        || [
            marker,
            release.join("LICENSE"),
            core.join("kryzz/__main__.py"),
            core.join("kryzz/cli.py"),
        ]
        .iter()
        .any(|p| !p.is_file() || p.ancestors().any(link))
    {
        return Err(
            "Incomplete Linux package. Verify the archive and extract it into a private directory."
                .into(),
        );
    }
    Ok(Some(core))
}

// The CLI launcher deliberately strips PATH. Installed builds resolve paths
// relative to their own binary and never fall back to a different project.
fn executable(root: Option<&Path>, exe: &Path) -> Result<(PathBuf, bool, Option<PathBuf>)> {
    #[cfg(target_os = "linux")]
    if let Some(core) = linux_bundle(exe)? {
        if root.is_some() {
            return Err(
                "Use the installed CLI without --harness or start a standalone development build."
                    .into(),
            );
        }
        const PY: &str = "/usr/bin/python3";
        static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let supported = SUPPORTED.get_or_init(|| {
            Command::new(PY)
                .env_clear()
                .args(["-I", "-S", "-B", "--version"])
                .output()
                .is_ok_and(|output| {
                    output.status.success()
                        && String::from_utf8_lossy(&output.stdout)
                            .strip_prefix("Python 3.")
                            .and_then(|v| v.split('.').next()?.parse::<u32>().ok())
                            .is_some_and(|minor| minor >= 11)
                })
        });
        if !supported {
            return Err(
                "The Linux bundle requires /usr/bin/python3 version 3.11 or newer with SQLite."
                    .into(),
            );
        }
        return Ok((PathBuf::from(PY), false, Some(core)));
    }
    #[cfg(windows)]
    {
        if let Some(python) = bundled_python(exe) {
            if root.is_some() {
                return Err("Use the installed CLI without --harness or start a standalone development build.".into());
            }
            return Ok((python, false, None));
        }
        if let Some(bin) = exe
            .parent()
            .filter(|p| p.file_name().is_some_and(|n| n == "bin"))
        {
            if bin.parent().is_some_and(|r| {
                r.join("KRYZZ-RELEASE.json").exists() || r.join(".kryzz-managed").exists()
            }) {
                return Err(
                    "Incomplete Windows package. Verify the release archive and reinstall.".into(),
                );
            }
        }
    }
    let paths = env::var_os("PATH").ok_or(CLI_MISSING)?;
    let names = if cfg!(windows) {
        &["py.exe", "python.exe"][..]
    } else {
        &["python3"][..]
    };
    for name in names {
        for dir in env::split_paths(&paths).filter(|p| p.is_absolute()) {
            let p = dir.join(name);
            if p.is_file() {
                return Ok((p, *name == "py.exe", root.map(Path::to_path_buf)));
            }
        }
    }
    Err(CLI_MISSING.into())
}

fn read_pipe(pipe: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.take(MAX_BYTES as u64 + 1).read_to_end(&mut buf)?;
        Ok(buf)
    })
}

fn decode(exit: Option<i32>, data: &[u8]) -> Result<Value> {
    let v: Value = serde_json::from_slice(data)
        .map_err(|_| "Missing or invalid CLI JSON. Refresh the project.")?;
    if exit == Some(0) || (exit == Some(1) && (v["passed"] == false || v["state"] == "rejected")) {
        return Ok(v);
    }
    Err("Unexpected exit code. Inspect project state before retrying.".into())
}

fn native_receipt(command: &str, exit: Option<i32>, data: &[u8]) -> Result<Value> {
    let receipt = decode(exit, data)?;
    let run_result = || {
        receipt["passed"]
            .as_bool()
            .is_some_and(|passed| exit == Some(if passed { 0 } else { 1 }))
    };
    let valid = match command {
        "inspect" if receipt.get("passed").is_some() => run_result(),
        "run" => run_result(),
        "evolve" => matches!(
            (receipt["state"].as_str(), exit),
            (Some("eligible"), Some(0)) | (Some("rejected"), Some(1))
        ),
        _ => exit == Some(0),
    };
    if !valid {
        return Err("Native exit status disagrees with the receipt.".into());
    }
    Ok(receipt)
}

fn id(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| valid_slug(s))
        .ok_or_else(|| "Unexpected CLI identifier.".into())
}

impl Cli {
    pub fn new(root: Option<PathBuf>, project: String) -> Self {
        let home = env::var_os("KRYZZ_DESKTOP_HOME")
            .map(PathBuf::from)
            .or_else(|| env::home_dir().map(|p| p.join(".kryzz-desktop")))
            .unwrap_or_default();
        Self {
            runtime: Default::default(),
            home,
            project,
            root,
        }
    }

    fn folder(&self) -> PathBuf {
        self.home.join(format!("project-{}", self.project))
    }
    fn suite(&self) -> PathBuf {
        self.folder().join("retry-v1.json")
    }

    pub fn projects(&self) -> Vec<String> {
        if !self.home.is_absolute() || self.home.ancestors().any(link) {
            return vec![];
        }
        let mut names: Vec<_> = fs::read_dir(&self.home)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !link(&e.path()))
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_prefix("project-")
                    .filter(|s| valid_slug(s))
                    .map(String::from)
            })
            .collect();
        names.sort();
        names
    }

    pub fn branch(&self) -> Option<String> {
        let git = self.root.as_ref()?.join(".git");
        if link(&git) {
            return None;
        }
        let head = safe_read(&git.join("HEAD")).ok()?;
        head.trim()
            .strip_prefix("ref: refs/heads/")
            .filter(|s| s.len() <= 120 && !s.chars().any(char::is_control))
            .map(String::from)
    }

    fn prepare(&self) -> Result<()> {
        if !valid_slug(&self.project) {
            return Err("Use a lowercase project ID up to 48 characters with digits, dots, hyphens or underscores.".into());
        }
        if !self.home.is_absolute() {
            return Err("Use an absolute KRYZZ_DESKTOP_HOME outside the source tree.".into());
        }
        if self
            .home
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(IO_ERROR.into());
        }
        if let Some(root) = self.root.as_ref().and_then(|r| r.canonicalize().ok()) {
            if self
                .home
                .ancestors()
                .find(|p| p.exists())
                .and_then(|p| p.canonicalize().ok())
                .is_some_and(|parent| parent.starts_with(&root) && root.join("kryzz").is_dir())
            {
                return Err(
                    "Choose a private KRYZZ_DESKTOP_HOME outside the harness source tree.".into(),
                );
            }
        }
        self.check_separation()?;
        private_dir(&self.home)?;
        let folder = self.folder();
        if link(&folder) {
            return Err(IO_ERROR.into());
        }
        for name in [
            "native-state.json",
            "native.lock",
            "state.sqlite",
            "state.sqlite-journal",
            "state.sqlite-shm",
            "state.sqlite-wal",
            "STOP",
            "retry-v1.json",
        ] {
            if link(&folder.join(name)) {
                return Err(IO_ERROR.into());
            }
        }
        Ok(())
    }

    fn command(&self, exe: &Path, args: &[&str], json: bool) -> Result<Command> {
        if self.is_native() {
            let bin = self.binding()?.checked()?;
            let mut command = Command::new(bin);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            command
                .env_clear()
                .current_dir(&self.home)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
                if let Some(value) = env::var_os(key) {
                    command.env(key, value);
                }
            }
            if !json && args == ["--version"] {
                command.arg("--version");
                return Ok(command);
            }
            if !json
                || !matches!(
                    args.first(),
                    Some(
                        &("providers"
                            | "status"
                            | "skills"
                            | "app"
                            | "task"
                            | "run"
                            | "inspect"
                            | "review"
                            | "evolve"
                            | "approve"
                            | "reject"
                            | "rollback"
                            | "stop"
                            | "resume")
                    )
                )
            {
                return Err("Unsupported Rust bridge operation.".into());
            }
            if args[0] == "app"
                && !matches!(args.get(1), Some(&("route" | "routes" | "engine-plan")))
            {
                return Err("Live engine execution is unavailable in this preview.".into());
            }
            command
                .arg("--home")
                .arg(&self.home)
                .args(["-p", &self.project, "--json"])
                .args(args);
            return Ok(command);
        }
        let (python, launcher, root) = executable(self.root.as_deref(), exe)?;
        let mut c = Command::new(python);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        if launcher {
            c.arg("-3");
        }
        if let Some(r) = &root {
            if !r.join("kryzz/__main__.py").is_file() || !r.join("kryzz/cli.py").is_file() {
                return Err(CLI_MISSING.into());
            }
            c.current_dir(r).args(["-E", "-s", "-S"]);
        } else {
            c.arg("-I").current_dir(&self.home);
        }
        c.args(["-B", "-X", "utf8", "-m", "kryzz", "--home"])
            .arg(&self.home)
            .args(["-p", &self.project]);
        if json {
            c.arg("--json");
        }
        c.args(args).env_clear();
        for key in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "TMPDIR",
            "LANG",
            "LOCALAPPDATA",
            "USERPROFILE",
        ] {
            if let Some(value) = env::var_os(key) {
                c.env(key, value);
            }
        }
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(c)
    }

    fn invoke(&self, args: &[&str], json: bool) -> Result<(Option<i32>, Vec<u8>)> {
        let mut c = self.command(&env::current_exe().map_err(|_| CLI_MISSING)?, args, json)?;
        let unavailable = if self.is_native() {
            "Rust CLI unavailable or incompatible. Check the selected binary in Settings."
        } else {
            CLI_MISSING
        };
        let mut proc = c.spawn().map_err(|_| unavailable)?;
        let out = read_pipe(proc.stdout.take().unwrap());
        let err = read_pipe(proc.stderr.take().unwrap());
        let limit = if args.first() == Some(&"evolve") {
            195
        } else {
            35
        };
        let timeout = Instant::now() + Duration::from_secs(limit);
        let exit = loop {
            match proc.try_wait() {
                Ok(Some(exit)) => break exit.code(),
                Ok(None) if Instant::now() < timeout => thread::sleep(Duration::from_millis(12)),
                _ => {
                    let _ = proc.kill();
                    let _ = proc.wait();
                    return Err("CLI timed out or lost contact. Reload before resuming.".into());
                }
            }
        };
        let bytes = out
            .join()
            .ok()
            .and_then(|r| r.ok())
            .ok_or("CLI output unavailable.")?;
        let errors = err.join().ok().and_then(|r| r.ok()).unwrap_or_default();
        if bytes.len() > MAX_BYTES || errors.len() > MAX_BYTES {
            return Err("CLI response too large. Inspect using the terminal.".into());
        }
        if !matches!(exit, Some(0 | 1)) || (exit == Some(1) && bytes.is_empty()) {
            // Only the harness's bounded, explicitly safe Blocked messages.
            let raw = String::from_utf8_lossy(&errors);
            if let Some(line) = raw.lines().find(|s| {
                s.starts_with("Blocked. ") && s.len() < 192 && !s.chars().any(char::is_control)
            }) {
                return Err(line.into());
            }
            if raw.contains("Invalid arguments.") {
                return Err(
                    "Unsupported CLI arguments. Check the model ID and backend version.".into(),
                );
            }
            if exit == Some(130) {
                return Err("Interrupted. Inspect state before resuming.".into());
            }
            return Err(unavailable.into());
        }
        Ok((exit, bytes))
    }

    fn json(&self, args: &[&str]) -> Result<Value> {
        let (exit, buf) = self.invoke(args, true)?;
        if self.is_native() {
            return native_receipt(args.first().ok_or(STALE)?, exit, &buf);
        }
        decode(exit, &buf)
    }

    fn text(&self, args: &[&str]) -> Result<String> {
        let (code, buf) = self.invoke(args, false)?;
        if code != Some(0) {
            return Err("CLI version check failed.".into());
        }
        String::from_utf8(buf).map_err(|_| "Non-UTF-8 CLI response.".into())
    }

    fn catalog(&self, version: &str) -> Catalog {
        if version.starts_with("0.2.") {
            return Catalog::legacy();
        }
        // v0.3 publishes a static directory. This command never probes a
        // model, reads a key or invokes the configured engine.
        if version.starts_with("0.3.") || version == crate::job::RUST_RELEASE {
            if let Ok(doc) = self.json(&["providers"]) {
                if doc["count"].is_u64() {
                    return Catalog::discover(&doc);
                }
            }
        }
        Catalog::unknown()
    }

    fn version(&self) -> Result<String> {
        let version = self.text(&["--version"])?.trim().to_owned();
        if self.is_native() {
            if version != crate::runtime::RUST_VERSION && version != crate::job::RUST_RELEASE {
                return Err(
                    "Unsupported Rust CLI version. Use a reviewed Rust demo pairing.".into(),
                );
            }
        } else if !version.starts_with("0.2.") && !version.starts_with("0.3.") {
            return Err("Use a compatible v0.2 or v0.3 legacy harness.".into());
        }
        Ok(version)
    }

    // The current Rust preview has no capabilities command. Pair an exact
    // version with the shapes of its documented, non-executing JSON reads.
    // Do this before mutating a project. No model probing or app execution.
    fn probe(&self) -> Result<(String, Catalog)> {
        let version = self.version()?;
        let catalog = self.catalog(&version);
        if self.is_native() {
            if !["manual", "rules", "opencode"]
                .iter()
                .all(|k| catalog.providers.iter().any(|p| p.id == *k))
            {
                return Err("The native provider directory is missing or incompatible.".into());
            }
            self.status()?;
            self.native_plan(&self.json(&["app", "routes"])?, &self.json(&["skills"])?)?;
        }
        Ok((version, catalog))
    }

    fn native_plan(&self, routes: &Value, skills: &Value) -> Result<Value> {
        if !self.is_native() {
            return Ok(Value::Null);
        }
        let plan = self.json(&["app", "engine-plan", "--max-calls", "3"])?;
        let valid = crate::catalog::ROLES.iter().all(|k| {
            routes[*k]["role"] == *k
                && routes[*k]["provider"].as_str().is_some_and(valid_slug)
                && routes[*k]["model"]
                    .as_str()
                    .is_some_and(crate::catalog::valid_model)
        });
        if !valid
            || !skills["history"].is_object()
            || !skills["active"].is_object()
            || plan["invocations"].as_array().is_none_or(|v| v.len() > 3)
            || !plan["requires_spend"].is_boolean()
        {
            return Err(
                "The Rust CLI lacks a required offline capability. Check the paired build.".into(),
            );
        }
        Ok(plan)
    }

    pub fn learned_records(&self) -> Result<Vec<kryzz_skills::Record>> {
        if !self.is_native() || !valid_slug(&self.project) {
            return Err("Select a native project.".into());
        }
        self.check_separation()?;
        let path = self.folder().join("native-state.json");
        if path.ancestors().any(link) {
            return Err(IO_ERROR.into());
        }
        if !path.try_exists().map_err(|_| IO_ERROR)? {
            return Ok(vec![]);
        }
        if !path.is_file() {
            return Err(IO_ERROR.into());
        }
        self.version()?;
        crate::native_lessons::read(&self.project, |args| {
            if !matches!(args, ["status"] | ["skills"] | ["inspect", _]) {
                return Err("Unsupported lesson read.".into());
            }
            self.json(args)
        })
    }

    fn status(&self) -> Result<Value> {
        let s = self.json(&["status"])?;
        let (Some(suites), Some(proposals), Some(runs), Some(active)) = (
            s["suites"].as_object(),
            s["proposals"].as_object(),
            s["runs"].as_array(),
            s["active"].as_object(),
        ) else {
            return Err("Unsupported status document.".into());
        };
        if s["project"] != self.project || !s["stopped"].is_boolean() {
            return Err("Unsupported status document.".into());
        }
        if suites
            .iter()
            .any(|(k, v)| k != "retry-v1" || v["sha256"] != diff::digest(diff::SUITE))
            || (suites.is_empty()
                && (!runs.is_empty() || !proposals.is_empty() || !active.is_empty()))
            || runs
                .iter()
                .any(|v| v["task"] != "retry" || id(&v["id"]).is_err())
            || active.keys().any(|k| k != "retry-bounds")
            || proposals.len() > 1
            || proposals
                .iter()
                .any(|(k, v)| !valid_slug(k) || v["key"] != "retry-bounds")
        {
            return Err(FOREIGN.into());
        }
        Ok(s)
    }

    fn inspect_proposal(&self, status: &Value, pid: &str) -> Result<Value> {
        if !valid_slug(pid) || status["proposals"][pid]["key"] != "retry-bounds" {
            return Err(STALE.into());
        }
        let proposal = self.json(&["inspect", pid])?;
        if proposal["id"] != pid || proposal["state"] != status["proposals"][pid]["state"] {
            return Err(STALE.into());
        }
        let origin = &proposal["candidate"]["provenance"];
        if proposal["suite"] != "retry-v1"
            || proposal["candidate"]["key"] != "retry-bounds"
            || origin["backend"] != "repair"
            || origin["task"] != "retry"
            || origin["suite"] != "retry-v1"
            || origin["source_sha256"] != diff::digest(diff::source())
            || (proposal.get("config").is_some()
                && (proposal["config"]["backend"] != "repair"
                    || proposal["trusted_sha256"] != diff::digest(diff::SUITE)))
        {
            return Err(FOREIGN.into());
        }
        if matches!(proposal["state"].as_str(), Some("eligible" | "approved"))
            && (proposal["config"]["backend"] != "repair"
                || comparison(&proposal).is_none()
                || status["suites"]["retry-v1"]["holdout"] != "spent")
        {
            return Err(
                "Incomplete comparison. Inspect the saved project with the CLI before continuing."
                    .into(),
            );
        }
        Ok(proposal)
    }

    fn snapshot(&self, version: String, catalog: Catalog) -> Result<Snapshot> {
        let status = self.status()?;
        let routes = self.json(&["app", "routes"])?;
        let skills = self.json(&["skills"])?;
        let plan = self.native_plan(&routes, &skills)?;
        let mut s = Snapshot {
            plan,
            status,
            routes,
            skills,
            version,
            catalog,
            ..Default::default()
        };
        let runs = s.status["runs"].as_array().unwrap();
        // The CLI serializes maps by key. Prefer its event log, then the
        // newest locally saved receipt when older events have rotated out.
        let recent = s.status["recent"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|v| v["event"] == "checked");
        let last = recent.map(|v| &v["ref"]).or_else(|| {
            runs.iter().map(|v| &v["id"]).max_by_key(|v| {
                id(v).ok().and_then(|k| {
                    self.folder()
                        .join(format!("{k}.diff"))
                        .symlink_metadata()
                        .ok()?
                        .modified()
                        .ok()
                })
            })
        });
        if let Some(v) = last {
            let key = id(v)?;
            s.run = self.json(&["inspect", key])?;
            validate_run(&s.run, key)?;
            if !runs.iter().any(|r| {
                r["id"] == key && r["passed"] == s.run["passed"] && r["used"] == s.run["used"]
            }) {
                return Err(STALE.into());
            }
            let path = self.folder().join(format!("{key}.diff"));
            if let Ok(data) = safe_read(&path) {
                s.rows = diff::expand(&data, s.run["code_sha256"].as_str().unwrap_or(""));
            }
        }
        if let Some(pid) = s.status["proposals"]
            .as_object()
            .and_then(|m| m.keys().next())
        {
            s.proposal = self.inspect_proposal(&s.status, pid)?;
        }
        Ok(s)
    }

    fn pin(&self, status: &Value) -> Result<()> {
        let path = self.suite();
        if !path.exists() {
            write_new(&path, diff::SUITE)?
        }
        if safe_read(&path)? != diff::SUITE {
            return Err(
                "The embedded fixture differs from the saved suite. Use a fresh project.".into(),
            );
        }
        let pinned = if status["suites"]["retry-v1"].is_null() {
            self.json(&["task", path.to_str().ok_or(IO_ERROR)?])?
        } else {
            status["suites"]["retry-v1"].clone()
        };
        if pinned["sha256"] != diff::digest(diff::SUITE) {
            return Err("The fixture pin does not match.".into());
        }
        Ok(())
    }

    fn run_once(&self) -> Result<Value> {
        let scratch = tempfile::tempdir_in(self.folder()).map_err(|_| IO_ERROR)?;
        let out = scratch.path().join("candidate.diff");
        let run = self.json(&[
            "run",
            self.suite().to_str().ok_or(IO_ERROR)?,
            "retry",
            "--backend",
            "repair",
            "--out",
            out.to_str().ok_or(IO_ERROR)?,
        ])?;
        let key = id(&run["id"])?;
        let data = safe_read(&out)?;
        validate_run(&run, key)?;
        if diff::expand(&data, run["code_sha256"].as_str().unwrap_or("")).is_none() {
            return Err("The patch or receipt does not match the bundled training task.".into());
        }
        write_new(&self.folder().join(format!("{key}.diff")), &data)?;
        Ok(run)
    }

    pub fn stop(&self) -> Result<()> {
        self.prepare()?;
        self.version()?;
        self.status()?;
        if self.json(&["stop"])?["stopped"] != true {
            return Err("Project stop could not be verified.".into());
        }
        Ok(())
    }

    pub fn execute(
        &self,
        action: Action,
        mut phase: impl FnMut(Phase) -> Result<()>,
    ) -> Result<Snapshot> {
        self.prepare()?;
        let (version, registry) = self.probe()?;
        let approving = matches!(action, Action::Approve(..));
        match action {
            Action::Load => {}
            Action::Resume => {
                self.status()?;
                if self.json(&["resume"])?["stopped"] != false {
                    return Err("Reload to confirm the stop flag.".into());
                }
            }
            Action::Save(route) => {
                self.status()?;
                let args = route.args(&registry)?;
                self.json(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Action::Run => {
                let status = self.status()?;
                if status["stopped"] == true {
                    return Err("Inspect the project and resume before starting a run.".into());
                }
                if status["proposals"]
                    .as_object()
                    .is_some_and(|m| !m.is_empty())
                {
                    return Err(
                        "This project has an existing proposal. Inspect it or start a new project."
                            .into(),
                    );
                }
                phase(Phase::Build)?;
                self.pin(&status)?;
                let run = self.run_once()?;
                if run["passed"] == false {
                    phase(Phase::Critique)?;
                    let p = self.json(&["review", id(&run["id"])?])?;
                    if p["state"] != "proposed" || p["candidate"]["key"] != "retry-bounds" {
                        return Err("Unexpected review response.".into());
                    }
                    phase(Phase::Verify)?;
                    self.json(&[
                        "evolve",
                        self.suite().to_str().ok_or(IO_ERROR)?,
                        id(&p["id"])?,
                        "--backend",
                        "repair",
                    ])?;
                }
            }
            Action::Verify(pid) => {
                let status = self.status()?;
                if status["stopped"] == true {
                    return Err("Inspect the project and resume before verification.".into());
                }
                let proposal = self.inspect_proposal(&status, &pid)?;
                if proposal["state"] != "proposed"
                    || status["suites"]["retry-v1"]["holdout"] != "sealed"
                {
                    return Err("Only an unstarted proposal with a sealed holdout can be verified. Inspect the saved comparison or use a new project.".into());
                }
                self.pin(&status)?;
                phase(Phase::Verify)?;
                self.json(&[
                    "evolve",
                    self.suite().to_str().ok_or(IO_ERROR)?,
                    &pid,
                    "--backend",
                    "repair",
                ])?;
            }
            Action::Approve(pid, reviewed) | Action::Reject(pid, reviewed) => {
                let status = self.status()?;
                let proposal = self.inspect_proposal(&status, &pid)?;
                if diff::digest(&proposal.to_string()) != reviewed || status["stopped"] == true {
                    return Err(STALE.into());
                }
                if approving {
                    if proposal["state"] != "eligible" {
                        return Err("This proposal is not eligible.".into());
                    }
                    self.pin(&status)?;
                    let result = self.json(&["approve", &pid])?;
                    if self.is_native()
                        && (result["state"] != "approved"
                            || result["proposal"] != pid
                            || result["key"] != "retry-bounds"
                            || result["version"] != 1)
                    {
                        return Err(STALE.into());
                    }
                    phase(Phase::Build)?;
                    self.run_once()?;
                } else {
                    self.json(&["reject", &pid])?;
                }
            }
            Action::Rollback(reviewed) => {
                let status = self.status()?;
                if status["active"]["retry-bounds"] != 1 {
                    return Err("No active demo lesson to roll back.".into());
                }
                let pid = status["proposals"]
                    .as_object()
                    .and_then(|m| m.keys().next())
                    .ok_or(STALE)?;
                let current = self.inspect_proposal(&status, pid)?;
                if current["state"] != "approved"
                    || diff::digest(&current.to_string()) != reviewed
                    || status["stopped"] == true
                {
                    return Err(STALE.into());
                }
                let result = self.json(&["rollback", "retry-bounds", "--to", "0"])?;
                if self.is_native()
                    && (result["active"] != 0
                        || result["previous"] != 1
                        || result["key"] != "retry-bounds")
                {
                    return Err(STALE.into());
                }
            }
            Action::Replay => {
                let status = self.status()?;
                phase(Phase::Build)?;
                self.pin(&status)?;
                self.run_once()?;
            }
        }
        self.snapshot(version, registry)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_exit_and_receipt_must_agree_on_the_specific_action() {
        let failed = br#"{"passed":false}"#;
        let passed = br#"{"passed":true}"#;
        let rejected = br#"{"state":"rejected"}"#;
        for cmd in ["inspect", "run"] {
            assert!(native_receipt(cmd, Some(1), failed).is_ok());
            assert!(native_receipt(cmd, Some(0), passed).is_ok());
            assert!(native_receipt(cmd, Some(1), passed).is_err());
            assert!(native_receipt(cmd, Some(0), failed).is_err());
        }
        assert!(native_receipt("evolve", Some(1), rejected).is_ok());
        assert!(native_receipt("evolve", Some(0), rejected).is_err());
        assert!(native_receipt("approve", Some(1), rejected).is_err());
        assert!(native_receipt("status", Some(1), failed).is_err());
        assert!(native_receipt("run", Some(0), b"{}").is_err());
    }

    fn test_harness() -> PathBuf {
        env::var_os("KRYZZ_TEST_HARNESS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .unwrap()
                    .to_owned()
            })
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_pairing_requires_a_complete_release() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let exe = root.join("bin/kryzz-desktop");
        let core = root.join("core");
        assert_eq!(linux_bundle(&exe).unwrap(), None);
        private_dir(&root.join("bin")).unwrap();
        private_dir(&root.join("core/kryzz")).unwrap();
        write_new(
            &root.join("bin/kryzz-desktop.version"),
            env!("CARGO_PKG_VERSION"),
        )
        .unwrap();
        assert!(linux_bundle(&exe).is_err());
        for path in ["core/kryzz/__main__.py", "core/kryzz/cli.py", "LICENSE"] {
            write_new(&root.join(path), "").unwrap();
        }
        assert_eq!(linux_bundle(&exe).unwrap(), Some(core.clone()));
        assert!(executable(Some(&core), &exe).is_err());
    }

    #[cfg(target_os = "linux")]
    fn exercise_linux_package(root: &Path, cli: &Cli) {
        let release = root.join("Kryzz Evolution");
        let modules = release.join("core/kryzz");
        private_dir(&release.join("bin")).unwrap();
        private_dir(&modules).unwrap();
        write_new(
            &release.join("bin/kryzz-desktop.version"),
            env!("CARGO_PKG_VERSION"),
        )
        .unwrap();
        write_new(&release.join("LICENSE"), include_str!("../LICENSE")).unwrap();
        for file in fs::read_dir(test_harness().join("kryzz")).unwrap() {
            let f = file.unwrap();
            if f.file_type().unwrap().is_file() && f.path().extension().is_some_and(|s| s == "py") {
                fs::copy(f.path(), modules.join(f.file_name())).unwrap();
            }
        }
        let installed = Cli {
            root: None,
            ..cli.clone()
        };
        let exe = release.join("bin/kryzz-desktop");
        let mut command = installed.command(&exe, &["providers"], true).unwrap();
        assert_eq!(command.get_program(), "/usr/bin/python3");
        assert_eq!(
            command.get_current_dir(),
            Some(release.join("core").as_path())
        );
        assert!(command.get_envs().all(|(k, _)| k != "PATH"));
        let result = command.output().unwrap();
        assert!(result.status.success());
        assert_eq!(
            decode(result.status.code(), &result.stdout).unwrap()["count"],
            40
        );
    }

    #[test]
    #[ignore = "requires a trusted CLI root (KRYZZ_TEST_HARNESS or desktop/..) and Python 3.11+"]
    fn provider_directory_and_presets_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Cli {
            runtime: Default::default(),
            home: tmp.path().join("demo state"),
            root: Some(test_harness()),
            project: "routing".into(),
        };
        let command = c
            .command(&env::current_exe().unwrap(), &["providers"], true)
            .unwrap();
        let args = command
            .get_args()
            .map(|s| s.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert!(args.ends_with(&[
            "-m".into(),
            "kryzz".into(),
            "--home".into(),
            c.home.to_str().unwrap().into(),
            "-p".into(),
            "routing".into(),
            "--json".into(),
            "providers".into()
        ]));
        assert!(command.get_envs().all(|(k, _)| matches!(
            k.to_str(),
            Some(
                "SystemRoot"
                    | "WINDIR"
                    | "TEMP"
                    | "TMP"
                    | "TMPDIR"
                    | "LANG"
                    | "LOCALAPPDATA"
                    | "USERPROFILE"
            )
        )));
        let s = c.execute(Action::Load, |_| Ok(())).unwrap();
        let catalog = &s.catalog;
        if s.version.starts_with("0.2.") {
            assert_eq!(catalog.model_limit(), 79);
            assert_eq!(catalog.providers.len(), 9);
            assert_eq!(catalog.billing("deepseek", "").1, "Unknown billing");
            return;
        }
        assert!(s.version.starts_with("0.3."));
        #[cfg(target_os = "linux")]
        exercise_linux_package(tmp.path(), &c);
        assert_eq!(catalog.model_limit(), 160);
        assert_eq!(catalog.providers.len(), 40);
        assert_eq!(
            catalog
                .providers
                .iter()
                .filter(|p| p.via.iter().any(|v| v == "opencode"))
                .count(),
            33
        );
        assert!(catalog.providers.iter().all(|p| p.models.is_empty()));
        let additions = c
            .json(&["providers", "--new", "--via", "opencode"])
            .unwrap();
        assert_eq!(additions["count"], 31);
        for row in additions["providers"].as_array().unwrap() {
            let service = row["id"].as_str().unwrap();
            let entry = catalog.providers.iter().find(|p| p.id == service).unwrap();
            assert_eq!(entry.title, row["title"].as_str().unwrap());
            assert_eq!(entry.roles, crate::catalog::ROLES);
            assert_eq!(entry.via, ["opencode", "api"]);
            let direct = catalog.billing(service, "");
            assert_eq!(direct.0, "Direct API");
            assert_eq!(direct.1, format!("{} API", entry.title));
            assert_eq!(
                catalog.billing("opencode", &format!("{service}/demo")).1,
                direct.1
            );
        }
        for (index,provider,model) in [
            (0,"opencode","fireworks/accounts/sample-publisher-team/models/sample-family.demo-chat-0123456789"),
            (1,"deepseek","fixture-chat"),
            (2,"opencode","groq/fixture-chat")
        ] {
            let mut r=Route::from(&s.routes,index);
            r.provider=provider.into();
            r.model=model.into();
            let arguments=r.args(catalog).unwrap();
            assert!(arguments.iter().all(|s|!matches!(s.as_str(),"--allow-live"|"--allow-spend"|"cycle"|"request")));
            let saved=c.execute(Action::Save(r),|_|panic!("route setup must not start a job")).unwrap();
            let value=&saved.routes[crate::catalog::ROLES[index]];
            assert_eq!(value["provider"],provider);
            assert_eq!(value["model"],model);
            assert!(saved.run.is_null());
        }
        let mut invalid = Route::from(&s.routes, 0);
        invalid.provider = "opencode".into();
        invalid.model = "openrouter/not-supported".into();
        assert!(c.execute(Action::Save(invalid), |_| Ok(())).is_err());
    }

    #[test]
    fn bundled_runtime_requires_all_release_markers() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let exe = root.join("bin/kryzz-desktop.exe");
        let runtime = root.join("runtime/python.exe");
        for name in ["bin", "runtime", "core/kryzz"] {
            private_dir(&root.join(name)).unwrap()
        }
        write_new(&runtime, "").unwrap();
        assert!(bundled_python(&exe).is_none());
        write_new(&root.join("core/kryzz/__main__.py"), "").unwrap();
        assert!(bundled_python(&exe).is_none());
        write_new(&root.join("KRYZZ-RELEASE.json"), "{}").unwrap();
        assert!(bundled_python(&exe).is_none());
        write_new(
            &root.join("runtime/python314._pth"),
            "python314.zip\r\n.\r\n..\\core\r\n",
        )
        .unwrap();
        assert_eq!(bundled_python(&exe), Some(runtime));
        assert!(bundled_python(&root.join("other/kryzz-desktop.exe")).is_none());
    }
    #[test]
    fn incomplete_or_inconsistent_evidence_is_not_counted() {
        use serde_json::json;
        let mut s = Snapshot {
            run: json!({"checks":[true],"passed":true}),
            ..Default::default()
        };
        assert!(s.checks().is_empty());
        s.run["checks"] = json!(vec![true; 10]);
        assert_eq!(s.checks(), [true; 10]);
        s.run["passed"] = json!(false);
        assert!(s.checks().is_empty());
        let arm = json!({"checks":[true,true],"passed":true});
        let pair = json!({"new":arm,"old":arm});
        s.proposal = json!({"evidence":{"train":{"pairs":[{"new":s.run,"old":s.run}]},"validation":{"pairs":[pair,pair]}}});
        assert!(s.pairs().is_empty());
        s.proposal["evidence"]["train"]["pairs"][0] = json!({"old":{"checks":vec![true;10],"passed":true},"new":{"checks":vec![true;10],"passed":true}});
        assert!(s.pairs().is_empty());
        s.proposal["evidence"]["holdout"] = json!({"pairs":[pair,pair]});
        assert_eq!(s.pairs(), [true; 5]);
        s.proposal["evidence"]["holdout"]["pairs"][1]["new"]["passed"] = Value::Null;
        assert!(s.pairs().is_empty());
    }
    #[test]
    fn exit_one_is_evidence_only_for_a_verified_failure() {
        assert!(decode(Some(1), br#"{"passed":false}"#).is_ok());
        assert!(decode(Some(1), br#"{"state":"rejected"}"#).is_ok());
        assert!(decode(Some(1), br#"{"passed":true}"#).is_err());
        assert!(decode(Some(2), br#"{"passed":false}"#).is_err());
        assert!(decode(Some(0), b"").is_err());
    }
    #[test]
    fn missing_harness_and_invalid_project_block() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = Cli {
            runtime: Default::default(),
            home: tmp.path().to_owned(),
            root: Some(tmp.path().into()),
            project: "test".into(),
        };
        assert!(c
            .execute(Action::Load, |_| Ok(()))
            .unwrap_err()
            .contains("Kryzz unavailable"));
        c.project = "../bad".into();
        assert!(c.prepare().is_err());
    }
    #[test]
    #[cfg(unix)]
    fn linked_project_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(tmp.path(), tmp.path().join("project-demo")).unwrap();
        let c = Cli {
            runtime: Default::default(),
            home: tmp.path().into(),
            root: None,
            project: "demo".into(),
        };
        assert!(c.prepare().is_err());
    }
    #[test]
    #[cfg(unix)]
    fn linked_ancestor_and_sqlite_sidecar_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let alias = tmp.path().join("alias");
        std::os::unix::fs::symlink(tmp.path(), &alias).unwrap();
        let mut c = Cli {
            runtime: Default::default(),
            home: alias.join("new"),
            root: None,
            project: "demo".into(),
        };
        assert!(c.prepare().is_err());
        assert!(!tmp.path().join("new").exists());
        c.home = tmp.path().into();
        private_dir(&c.folder()).unwrap();
        std::os::unix::fs::symlink(
            tmp.path().join("unrelated"),
            c.folder().join("state.sqlite-wal"),
        )
        .unwrap();
        assert!(c.prepare().is_err());
    }
    #[test]
    #[ignore = "requires a trusted CLI root (KRYZZ_TEST_HARNESS or desktop/..) and Python 3.11+"]
    fn interrupted_before_verify_can_resume_once() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Cli {
            runtime: Default::default(),
            home: tmp.path().join("private space"),
            root: Some(test_harness()),
            project: "interrupted".into(),
        };
        let stopped = c.execute(Action::Run, |p| {
            if p == Phase::Verify {
                c.stop()?;
                Err("Stop requested".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(stopped.unwrap_err(), "Stop requested");
        let s = c.execute(Action::Load, |_| Ok(())).unwrap();
        assert_eq!(s.state(), "proposed");
        assert!(s.stopped());
        assert!(s.pairs().is_empty());
        let pid = id(&s.proposal["id"]).unwrap().to_string();
        assert!(c.execute(Action::Verify(pid.clone()), |_| Ok(())).is_err());
        let resumed = c.execute(Action::Resume, |_| Ok(())).unwrap();
        assert_eq!(resumed.status["suites"]["retry-v1"]["holdout"], "sealed");
        let mut phases = Vec::new();
        let verified = c
            .execute(Action::Verify(pid.clone()), |p| {
                phases.push(p);
                Ok(())
            })
            .unwrap();
        assert_eq!(phases, [Phase::Verify]);
        assert_eq!(verified.state(), "eligible");
        assert_eq!(verified.status["suites"]["retry-v1"]["holdout"], "spent");
        assert!(!verified.active());
        assert!(c.execute(Action::Verify(pid), |_| Ok(())).is_err());
    }
    #[test]
    #[ignore = "requires a trusted CLI root (KRYZZ_TEST_HARNESS or desktop/..) and Python 3.11+"]
    fn similarly_named_suite_is_not_a_desktop_project() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Cli {
            runtime: Default::default(),
            home: tmp.path().to_owned(),
            root: Some(test_harness()),
            project: "other".into(),
        };
        let foreign = tmp.path().join("other.json");
        write_new(&foreign, &format!("{}\n", diff::SUITE)).unwrap();
        c.json(&["task", foreign.to_str().unwrap()]).unwrap();
        assert_eq!(c.execute(Action::Load, |_| Ok(())).unwrap_err(), FOREIGN);
        assert!(c.stop().is_err());
        assert!(!c.folder().join("STOP").exists());
        assert!(!c.suite().exists());
    }
    #[test]
    #[ignore = "requires a trusted CLI root (KRYZZ_TEST_HARNESS or desktop/..) and Python 3.11+"]
    fn offline_end_to_end() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = Cli {
            runtime: Default::default(),
            home: tmp.path().join("private space"),
            root: Some(test_harness()),
            project: "test".into(),
        };
        let mut stages = vec![];
        let s = c
            .execute(Action::Run, |p| {
                stages.push(p);
                Ok(())
            })
            .unwrap();
        assert_eq!(stages, [Phase::Build, Phase::Critique, Phase::Verify]);
        assert_eq!(s.state(), "eligible");
        assert!(!s.active());
        assert_eq!(s.checks().iter().filter(|v| **v).count(), 7);
        assert_eq!(s.pairs(), [true; 5]);
        let pid = id(&s.proposal["id"]).unwrap().to_string();
        let mut route = Route::from(&s.routes, 0);
        route.provider = "opencode".into();
        route.model = "local/demo-model".into();
        let s = c.execute(Action::Save(route), |_| Ok(())).unwrap();
        assert_eq!(s.routes["build"]["model"], "local/demo-model");
        let s = c
            .execute(Action::Approve(pid, s.reviewed()), |_| Ok(()))
            .unwrap();
        assert_eq!(s.state(), "approved");
        assert!(s.active());
        assert_eq!(s.checks(), [true; 10]);
        assert_eq!(s.run["used"][0], "retry-bounds@1");
        assert_eq!(s.run["metrics"]["cost_usd"], 0);
        let rollback_receipt = s.reviewed();
        let rows = s.rows.unwrap();
        assert_eq!(rows.iter().filter(|r| r.sign == '+').count(), 2);
        assert_eq!(rows.iter().filter(|r| r.sign == '-').count(), 2);
        c.stop().unwrap();
        assert!(c.execute(Action::Load, |_| Ok(())).unwrap().stopped());
        assert!(c.execute(Action::Replay, |_| Ok(())).is_err());
        assert!(!c.execute(Action::Resume, |_| Ok(())).unwrap().stopped());
        assert!(!c
            .execute(Action::Rollback(rollback_receipt), |_| Ok(()))
            .unwrap()
            .active());
        assert_eq!(
            c.execute(Action::Replay, |_| Ok(())).unwrap().run["passed"],
            false
        );
        c.project = "second".into();
        let p = c.execute(Action::Run, |_| Ok(())).unwrap();
        let s = c
            .execute(
                Action::Reject(id(&p.proposal["id"]).unwrap().into(), p.reviewed()),
                |_| Ok(()),
            )
            .unwrap();
        assert_eq!(s.state(), "rejected");
        assert!(!s.active());
        assert!(c.execute(Action::Run, |_| Ok(())).is_err());
    }
}
