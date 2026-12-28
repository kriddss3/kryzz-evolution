//! A single, consent-bounded work cycle in a fresh private directory.
//! No shell, model-generated commands, project hooks or in-place writes.
use crate::{
    catalog::valid_slug,
    diff::digest,
    native_lessons::digest as json_hash,
    owner::{self, Res},
    routing::Route,
    runtime::Binding,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
#[path = "codex.rs"]
pub mod codex;
#[path = "direct.rs"]
mod direct;
pub use direct::{Dispatch, INTERRUPTED};
pub const RUST_RELEASE: &str = "0.4.0-rust.5";
pub const LINUX_PIN: &str = "849f0597462f03462feb901ed4571d014f5b82ecccb894f3021023e0983f1cb7";
pub const STOPPED: &str =
    "Stop requested. The desktop will not retry or export. Inspect project status before resuming.";
const DRIFT: &str =
    "The approved inputs changed. Return to the project and review a fresh snapshot.";
const MISMATCH: &str =
    "The backend receipt differs from the frozen task or its review files. Export blocked.";
const LIMIT: usize = 2 * 1024 * 1024;
pub type Files = BTreeMap<String, String>;
fn check(ok: bool, why: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn path(p: &Path) -> Res<&str> {
    p.to_str().ok_or_else(|| "Use a Unicode path.".into())
}
fn record(p: &Path) -> Res<Value> {
    owner::parse(&owner::read_text(p, LIMIT)?)
}
fn new_file(p: &Path, bytes: &[u8]) -> Res<()> {
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(p)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .map_err(|_| {
            "Cannot create private artifact. Choose a fresh location with write access.".into()
        })
}
fn separate(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    let (a, b) = (
        PathBuf::from(a.to_string_lossy().to_lowercase()),
        PathBuf::from(b.to_string_lossy().to_lowercase()),
    );
    #[cfg(windows)]
    let (a, b) = (a.as_path(), b.as_path());
    !a.starts_with(b) && !b.starts_with(a)
}
fn id(v: &Value, prefix: &str) -> Res<String> {
    let s = v.as_str().unwrap_or_default();
    check(
        s.strip_prefix(prefix).is_some_and(|v| {
            v.len() == 10
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        }),
        MISMATCH,
    )?;
    Ok(s.to_owned())
}
fn tag(val: &str) -> bool {
    (1..=141).contains(&val.len())
        && val.as_bytes()[0].is_ascii_alphanumeric()
        && val
            .bytes()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"./:_@-".contains(&x))
}
#[derive(Clone, Debug)]
pub struct Engine {
    pub binding: Binding,
    pub provider: String,
    pub opencode: bool,
    pub model: String,
    pub client: Option<codex::Client>,
}
impl Engine {
    pub fn destination(&self) -> Res<&'static str> {
        Route::parse(&self.provider)?.destination()
    }
    pub fn direct(&self) -> bool {
        Route::parse(&self.provider).is_ok_and(Route::direct)
    }
    pub fn codex(&self) -> bool {
        self.provider == "codex"
    }
    pub fn proposal(&self) -> bool {
        self.direct() || self.codex()
    }
    pub fn label(&self) -> String {
        if self.codex() {
            return format!("Codex / ChatGPT / {}", self.model);
        }
        if self.opencode {
            return format!("OpenCode handoff / {}", self.model);
        }
        format!("{} / {}", self.provider, self.model)
    }
}
#[derive(Clone, Debug)]
pub struct Selection {
    pub root: PathBuf,
    pub project: String,
    pub owner: Value,
    pub files: Files,
    pub engine: Engine,
    pub storage: PathBuf,
    pub prompt: String,
}
impl Selection {
    pub fn verify(&self) -> Res<()> {
        check(
            valid_slug(&self.project),
            "Give this project a short lowercase ID.",
        )?;
        check(
            self.owner["split"] == "work" && self.owner["schema"] == "kryzz.app/v2",
            "Use a work manifest. Blind evaluation cases stay private.",
        )?;
        check(owner::freeze(&self.root, &self.owner)? == self.files, DRIFT)?;
        check(
            self.storage.is_absolute() && separate(&self.storage, &self.root),
            "Choose a source folder separate from the workbench data directory.",
        )?;
        let binding = &self.engine.binding;
        check(
            separate(&self.root, &binding.path),
            "Keep the installed CLI outside selected source.",
        )?;
        binding.checked()?;
        let route = Route::parse(&self.engine.provider)?;
        route.validate(&self.engine.model)?;
        check(
            !self.engine.opencode || route == Route::Manual,
            "OpenCode handoff requires an explicit manual route.",
        )?;
        check(
            self.engine.codex() == self.engine.client.is_some(),
            MISMATCH,
        )?;
        if let Some(client) = &self.engine.client {
            client.outside(&self.root)?;
        }
        if route.direct() || route == Route::Codex {
            check(
                binding.sha256 == crate::paired::approved_cli()?,
                "Use the matched Rust release for direct work.",
            )?;
        }
        owner::direction(&self.prompt)?;
        Ok(())
    }
    pub fn source_hash(&self) -> String {
        json_hash(json!(self.files))
    }
    pub fn owner_hash(&self) -> String {
        json_hash(self.owner.clone())
    }
}
#[derive(Clone, Debug)]
pub struct Session {
    pub scope: Selection,
    pub dir: PathBuf,
    pub routes: Value,
    pub packet: String,
    pub authorization: Value,
    pub release: Value,
    pub transport: String,
    pub proposal: Value,
    pub proposed_diff: String,
    pub ticket: String,
    pub candidate: String,
    pub answer: String,
    pub runtime: Value,
    pub opened: Value,
}
#[derive(Clone, Debug)]
pub struct Review {
    pub session: Session,
    pub report: Value,
    pub diff: String,
}
impl Review {
    pub fn passed(&self) -> bool {
        self.report["passed"] == true
    }
    pub fn run(&self) -> &str {
        self.report["id"].as_str().unwrap_or_default()
    }
}
#[derive(Debug)]
pub enum Action {
    CodexStatus(Binding, codex::Native),
    Handoff(Session, [bool; 4]),
    ImportCodex(Session, codex::Reply),
    Send(Box<Dispatch>),
    ImportProposal(Session),
    Open(Selection),
    Freeze(Session),
    Reopen(Selection, PathBuf),
    Validate(Session, String),
    Check(Session, String),
    Withdraw(Session),
    Inspect(Session, crate::companion::Diagnostic),
    Export(Review, PathBuf, String),
    Save(Review, PathBuf),
    Restore(Review, PathBuf),
}
#[derive(Clone, Debug)]
pub enum ResultPage {
    CodexStatus(codex::Status),
    Released(Session),
    Frozen(Session),
    Validated(Session),
    Opened(Session),
    Withdrawn(String),
    Diagnostic(Vec<String>),
    Reviewed(Review),
    Saved(PathBuf),
    Exported(Review, PathBuf),
    Restored(Review, PathBuf),
}
#[derive(Clone, Debug)]
pub enum Progress {
    Step(usize, String),
    Sending,

    Location(PathBuf),
    Grading,
}
pub struct Worker<'a> {
    pub cancel: Arc<AtomicBool>,
    pub emit: &'a mut dyn FnMut(Progress),
}
impl Worker<'_> {
    fn checkpoint(&self) -> Res<()> {
        check(!self.cancel.load(Ordering::Acquire), STOPPED)
    }
    fn note(&mut self, index: usize, s: &str) -> Res<()> {
        self.checkpoint()?;
        (self.emit)(Progress::Step(index, s.into()));
        Ok(())
    }
    pub fn run(&mut self, action: Action) -> Res<ResultPage> {
        self.checkpoint()?;
        match action {
            Action::CodexStatus(binding, native) => {
                self.note(
                    0,
                    "Checking the selected Codex CLI and sign-in method locally",
                )?;
                let status = native.status(&binding)?;
                self.checkpoint()?;
                Ok(ResultPage::CodexStatus(status))
            }
            Action::Handoff(s, grants) => s.handoff(self, grants).map(ResultPage::Released),
            Action::ImportCodex(s, reply) => s.import_codex(self, reply).map(ResultPage::Validated),
            Action::Send(request) => request.run(self),
            Action::ImportProposal(mut s) => {
                self.note(0, "Checking the proposal, one-use ticket and raw diff")?;
                s.unchanged()?;
                s.load_proposal(None)?;
                self.checkpoint()?;
                Ok(ResultPage::Validated(s))
            }
            Action::Reopen(scope, dir) => {
                Session::reopen(scope, dir, self).map(ResultPage::Reviewed)
            }
            Action::Open(scope) => Session::open(scope, self).map(ResultPage::Opened),
            Action::Freeze(s) => s.freeze(self).map(ResultPage::Frozen),
            Action::Validate(mut s, answer) => {
                self.note(0, "Validating the ticket and changed files")?;
                s.validate_answer(&answer)?;
                self.checkpoint()?;
                Ok(ResultPage::Validated(s))
            }
            Action::Check(mut s, tag) => {
                check(!s.candidate.is_empty(), "Validate an answer first.")?;
                s.bind(&tag, self)?;
                s.grade(self).map(ResultPage::Reviewed)
            }
            Action::Inspect(s, diagnostic) => diagnostic.inspect(&s).map(ResultPage::Diagnostic),
            Action::Withdraw(s) => {
                self.note(0, "Withdrawing the pending ticket")?;
                let result = s.project(&["cancel", &s.ticket])?;
                check(
                    result == json!({"id":s.ticket,"state":"cancelled"}),
                    MISMATCH,
                )?;
                Ok(ResultPage::Withdrawn(s.ticket))
            }
            Action::Export(r, out, pin) => {
                self.note(2, "Rechecking review bytes and exporting approved files")?;
                r.export(&out, &pin)?;
                Ok(ResultPage::Exported(r, out))
            }
            Action::Save(r, out) => {
                self.note(2, "Checking the approved run and saving its exact patch")?;
                r.save_patch(&out)?;
                Ok(ResultPage::Saved(out))
            }
            Action::Restore(r, out) => {
                self.note(2, "Restoring original files to a new folder")?;
                r.restore(&out)?;
                Ok(ResultPage::Restored(r, out))
            }
        }
    }
}
fn pipe(reader: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut b = Vec::new();
        reader.take(LIMIT as u64 + 1).read_to_end(&mut b)?;
        Ok(b)
    })
}
fn error(bytes: &[u8], operation: &str) -> String {
    // The CLI sanitizes Blocked messages. Never copy arbitrary stderr, model text or tracebacks.
    let text = String::from_utf8_lossy(bytes);
    let help=match operation{
        "prepare"=>"Review the model, task size, selected sources and ChatGPT sign-in.",
        "handoff"=>"Check the reviewed scope and that the same Codex client is still signed in. Nothing was sent.",
        "import"=>"Use the open ticket and a single UTF-8 JSON answer or a complete tool-free JSONL stream before expiry.",
        "runtime"=>"Check Docker in Linux container mode and the trusted local Node 24 image. No image was pulled.",
        "native-runtime"=>"Check the pinned OpenCode 2.6.7 image and Docker quotas. Manual handoff is available.",
        "validate-reply"=>"Check the current ticket, full replacement text, final newlines and editable paths.",
        "prompt"=>"Use plain words for the task. Leave commands, code, credentials and URLs out of the prompt.",
        "plan"=>"Review selected files, final newlines and the owner checks. No project script is executed.",
        "cycle"=>"Inspect the isolated session before retrying. No automatic replacement run will start.",
        _=>"Check the selected runtime, plan and permissions.",
    };
    let reason = text
        .lines()
        .find(|s| s.starts_with("Blocked. ") && s.len() <= 180 && !s.chars().any(char::is_control))
        .filter(|s| {
            !s.contains("://") && !s.contains("KEY") && !s.contains("sk-") && !s.contains("Bearer")
        })
        .unwrap_or("The CLI blocked this operation.");
    format!("{operation}  /  {reason} {help}")
}

impl Session {
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
    fn build_command(&self, args: &[&str]) -> Res<(Command, fs::File)> {
        owner::directory(&self.dir)?;
        let (mut c, image) = crate::paired::project_command(&self.scope.engine.binding, &self.dir)?;
        // Offline actions never receive a provider key or spend flag.
        check(
            !args.iter().any(|a| {
                matches!(
                    *a,
                    "--allow-live" | "--allow-native" | "--allow-spend" | "--allow-share" | "send"
                )
            }),
            "Offline actions do not have permission to use a provider.",
        )?;
        if args != ["--version"] {
            c.arg("--home")
                .arg(&self.scope.storage)
                .args(["-p", &self.scope.project, "--json"]);
        }
        c.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok((c, image))
    }
    pub(crate) fn invoke(&self, args: &[&str], tick: impl FnMut() -> bool) -> Res<(i32, Vec<u8>)> {
        let name = args.get(1).or(args.first()).copied().unwrap_or("command");
        let (command, _image) = self.build_command(args)?;
        self.execute(command, name, tick)
    }
    fn execute(
        &self,
        mut command: Command,
        name: &str,
        mut tick: impl FnMut() -> bool,
    ) -> Res<(i32, Vec<u8>)> {
        let mut child = command.spawn().map_err(|_| {
            "Could not start the approved CLI. Check its path, architecture and permissions."
        })?;
        let out = pipe(child.stdout.take().ok_or(MISMATCH)?);
        let err = pipe(child.stderr.take().ok_or(MISMATCH)?);
        let timeout = Duration::from_secs(match name {
            "check" => 240,
            "runtime" | "native-runtime" => 100,
            _ => 35,
        });
        let start = Instant::now();
        let mut stopped = false;
        let mut remaining = timeout;
        let code = loop {
            match child.try_wait() {
                Ok(Some(code)) => break code.code().unwrap_or(-1),
                Ok(None) if start.elapsed() < remaining => {
                    if !stopped && tick() {
                        stopped = true;
                        // Request the CLI's persistent stop flag. Never run approval on a cancelled result.
                        let _ = self.simple(&["stop"]);
                        remaining = remaining.min(start.elapsed() + Duration::from_secs(45));
                    }
                    thread::sleep(Duration::from_millis(22));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(if stopped{STOPPED}else{"CLI deadline reached. Inspect the session before retrying. No automatic retry."}.into());
                }
            }
        };
        let read = |h: thread::JoinHandle<std::io::Result<Vec<u8>>>| -> Res<Vec<u8>> {
            let b = h
                .join()
                .ok()
                .and_then(|r| r.ok())
                .ok_or("CLI output unavailable.")?;
            check(b.len() <= LIMIT, "CLI response exceeded 2 MiB.")?;
            Ok(b)
        };
        let bytes = read(out)?;
        let stderr = read(err)?;
        check(!stopped, STOPPED)?;
        if code != 0 && !(code == 1 && matches!(name, "check" | "inspect")) {
            return Err(error(&stderr, name));
        }
        Ok((code, bytes))
    }
    pub(crate) fn simple(&self, args: &[&str]) -> Res<Value> {
        let (code, bytes) = self.invoke(args, || false)?;
        let value = owner::parse(std::str::from_utf8(&bytes).map_err(|_| MISMATCH)?)?;
        check(
            code == 0 || (code == 1 && value["passed"] == false),
            MISMATCH,
        )?;
        Ok(value)
    }
    fn app(&self, args: &[&str]) -> Res<Value> {
        let mut a = vec!["app"];
        a.extend(args);
        self.simple(&a)
    }
    fn version(&self) -> Res<()> {
        let (_, bytes) = self.invoke(&["--version"], || false)?;
        let required = RUST_RELEASE;
        check(
            std::str::from_utf8(&bytes).is_ok_and(|v| v.trim() == required),
            &format!(
                "This workflow requires CLI {required}. Use the matching CLI and desktop build."
            ),
        )
    }
    fn project(&self, args: &[&str]) -> Res<Value> {
        let mut a = vec!["project"];
        a.extend(args);
        self.simple(&a)
    }
    fn selection_matches(&self, status: &Value, phase: &str) -> Res<()> {
        let owner = &self.scope.owner;
        let checks = owner["checks"].as_array().ok_or(MISMATCH)?;
        check(
            status["state"] == phase
                && status["project"] == self.scope.project
                && status["schema"] == "kryzz.project/v1"
                && status["stopped"] == false
                && status["source_sha256"] == self.scope.source_hash()
                && status["owner_sha256"] == self.scope.owner_hash()
                && status["scope_sha256"]
                    .as_str()
                    .is_some_and(crate::runtime::valid_digest)
                && status["scope_sha256"] == self.opened["scope_sha256"]
                && status["source_bytes"]
                    == self.scope.files.values().map(String::len).sum::<usize>()
                && status["checks"] == checks.len()
                && status["protected"] == checks.iter().filter(|v| v["protected"] == true).count()
                && ["id", "goal", "steps", "files", "editable", "tags"]
                    .iter()
                    .all(|field| status[field] == owner[field]),
            DRIFT,
        )
    }
    fn unchanged(&self) -> Res<()> {
        self.scope.verify()?;
        self.version()?;
        self.selection_matches(&self.project(&["status"])?, "planned")?;
        check(
            record(&self.path("plan/owner.json"))? == self.scope.owner
                && record(&self.path("owner.json"))? == self.scope.owner
                && owner::freeze(&self.path("plan/source"), &self.scope.owner)? == self.scope.files
                && owner::read_text(&self.path("direction.txt"), 1600)? == self.scope.prompt,
            DRIFT,
        )?;
        check(
            self.app(&["routes"])? == self.routes,
            "The saved route changed. Review a new session.",
        )
    }
    fn empty(scope: Selection, dir: PathBuf) -> Self {
        Self {
            scope,
            dir,
            routes: Value::Null,
            packet: String::new(),
            authorization: Value::Null,
            release: Value::Null,
            transport: String::new(),
            proposal: Value::Null,
            proposed_diff: String::new(),
            ticket: String::new(),
            candidate: String::new(),
            answer: String::new(),
            runtime: Value::Null,
            opened: Value::Null,
        }
    }
    fn open(scope: Selection, w: &mut Worker<'_>) -> Res<Self> {
        w.note(0, "Confirming Rust capabilities and file hashes")?;
        scope.verify()?;
        let info = crate::paired::discover(&scope.engine.binding, &scope.storage)?;
        check(
            !scope.engine.codex() || info.codex,
            "The reviewed CLI does not advertise an interactive Codex route.",
        )?;
        let storage = &scope.storage;
        owner::directory(storage.parent().ok_or(DRIFT)?)?;
        if !storage.try_exists().map_err(|_| DRIFT)? {
            let d = fs::DirBuilder::new();
            #[cfg(unix)]
            let d = {
                use std::os::unix::fs::DirBuilderExt;
                let mut private = d;
                private.mode(0o700);
                private
            };
            d.create(storage)
                .map_err(|_| "Cannot create private workbench storage.")?;
        }
        owner::directory(storage)?;
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = builder
            .prefix("session-")
            .tempdir_in(storage)
            .map_err(|_| "Cannot allocate a new private session.")?
            .keep();
        (w.emit)(Progress::Location(dir.clone()));
        let mut s = Self::empty(scope, dir);
        s.version()?;
        let prior = s.project(&["status"])?;
        check(
            prior["schema"] == "kryzz.project/v1"
                && prior["project"] == s.scope.project
                && matches!(prior["state"].as_str(), Some("closed" | "open" | "planned"))
                && prior["stopped"] != true,
            "Inspect the existing project and stop state. Use a fresh native project ID if needed.",
        )?;
        new_file(&s.path("project.txt"), s.scope.project.as_bytes())?;
        new_file(&s.path("owner.json"), s.scope.owner.to_string().as_bytes())?;
        new_file(&s.path("direction.txt"), s.scope.prompt.as_bytes())?;
        w.note(0, "Opening the selected scope in the Rust CLI")?;
        s.opened = s.project(&["open", path(&s.path("owner.json"))?, path(&s.scope.root)?])?;
        check(
            matches!(s.opened["state"].as_str(), Some("open" | "planned"))
                && s.project(&["status"])? == s.opened,
            MISMATCH,
        )?;
        s.selection_matches(&s.opened, s.opened["state"].as_str().ok_or(MISMATCH)?)?;
        w.checkpoint()?;
        Ok(s)
    }
    fn freeze(mut self, w: &mut Worker<'_>) -> Res<Self> {
        w.note(0, "Freezing the confirmed scope")?;
        self.scope.verify()?;
        check(
            self.project(&["status"])? == self.opened
                && record(&self.path("owner.json"))? == self.scope.owner
                && owner::read_text(&self.path("direction.txt"), 1600)? == self.scope.prompt,
            DRIFT,
        )?;
        let planned = self.project(&[
            "plan",
            "--expect",
            self.opened["scope_sha256"].as_str().ok_or(MISMATCH)?,
            "--out",
            path(&self.path("plan"))?,
        ])?;
        self.selection_matches(&planned, "planned")?;
        w.note(0, "Checking the selected builder and rule-based reviewers")?;
        let engine = &self.scope.engine;
        if engine.direct() {
            self.check_provider()?;
            self.app(&[
                "route",
                "build",
                &engine.provider,
                &engine.model,
                "--seconds",
                "60",
                "--tokens",
                "50000",
                "--output",
                "4096",
            ])?;
        } else {
            self.app(&["route", "build", &engine.provider, &engine.model])?;
        }
        for role in ["critic", "reviewer"] {
            self.app(&["route", role, "rules"])?;
        }
        self.routes = self.app(&["routes"])?;
        self.validate_routes()?;
        self.unchanged()?;
        w.note(
            0,
            "Issuing the one-use project ticket with zero model calls",
        )?;
        let plan = self.path("plan");
        let direction = self.path("direction.txt");
        let job = self.path("handoff");
        let mut args = vec![
            "prompt",
            path(&plan)?,
            "--prompt-file",
            path(&direction)?,
            "--max-calls",
            if engine.direct() { "1" } else { "0" },
            "--seconds",
            "120",
            "--max-changed-bytes",
            "196608",
            "--out",
            path(&job)?,
        ];
        if engine.opencode {
            args.push("--opencode");
        }
        let receipt = if engine.codex() {
            self.prepare_codex()?
        } else {
            self.project(&args)?
        };
        new_file(&self.path("ticket.json"), receipt.to_string().as_bytes())?;
        self.load_packet(&receipt)?;
        if w.checkpoint().is_err() {
            self.project(&["cancel", &self.ticket])?;
            return Err(STOPPED.into());
        }
        Ok(self)
    }
    fn validate_routes(&self) -> Res<()> {
        check(
            self.routes["build"]["provider"] == self.scope.engine.provider
                && self.routes["build"]["model"] == self.scope.engine.model
                && self.routes["build"]["port"].is_null()
                && self.routes["critic"]["provider"] == "rules"
                && self.routes["reviewer"]["provider"] == "rules",
            MISMATCH,
        )
    }
    fn load_packet(&mut self, receipt: &Value) -> Res<()> {
        self.ticket = id(&receipt["id"], "job-")?;
        self.packet = owner::read_text(&self.path("handoff/request.json"), LIMIT)?;
        let public = owner::parse(&self.packet)?;
        let mut steps = self.scope.owner["steps"].clone();
        steps
            .as_array_mut()
            .ok_or(MISMATCH)?
            .push(json!(self.scope.prompt));
        let task = json!({"goal":self.scope.owner["goal"],"steps":steps,"tags":self.scope.owner["tags"],"editable":self.scope.owner["editable"]});
        check(
            (self.scope.engine.codex()
                || (receipt["schema"] == "kryzz.project-prompt/v1"
                    && receipt["calls"] == 0
                    && (self.scope.engine.direct() || receipt["send_only"] == "request.json")
                    && receipt["public_sha256"] == json_hash(public.clone())
                    && receipt["route"] == self.routes["build"]))
                && receipt["request_sha256"] == digest(&self.packet)
                && receipt["used"] == json!([])
                && receipt["references"] == json!([])
                && receipt["budget"]
                    == json!({"scope_sha256":self.opened["scope_sha256"],"max_calls":u8::from(self.scope.engine.direct()),"seconds":120,"max_changed_bytes":196608,
              "prompt_sha256":digest(&self.scope.prompt),"routes_sha256":json_hash(self.routes.clone())})
                && public["schema"] == "kryzz.exchange/v2"
                && public["ticket"] == self.ticket
                && public["reply_format"]["ticket"] == self.ticket
                && public["source"] == json!(self.scope.files)
                && public["task"] == task
                && public.get("checks").is_none()
                && public.get("library").is_none()
                && public["advice"] == json!([])
                && public["project_notes"] == json!([]),
            MISMATCH,
        )?;
        if self.scope.engine.codex() {
            self.load_codex(receipt, &public)?;
        } else if self.scope.engine.direct() {
            self.load_transport(receipt, &public)?;
        } else {
            check(
                receipt.get("direct").is_none()
                    && self.scope.engine.opencode
                        == (receipt["interactive"]["mode"] == "user_operated")
                    && (!self.scope.engine.opencode
                        || (receipt["interactive"]["automated"] == false
                            && receipt["interactive"]["command"] == "opencode")),
                MISMATCH,
            )?;
        }
        Ok(())
    }
    fn validate_answer(&mut self, text: &str) -> Res<()> {
        check(
            !self.scope.engine.proposal(),
            "Manual imports require an operator ticket.",
        )?;
        check(!self.ticket.is_empty(), "Issue a manual request first.")?;
        self.unchanged()?;
        let reply = owner::reply(text)?;
        check(
            reply["ticket"] == self.ticket && reply.as_object().is_some_and(|m| m.len() == 2),
            "Use only the current ticket and a changes array.",
        )?;
        let text = reply.to_string();
        let p = self.path(&format!("answer-{}.json", &digest(&text)[..18]));
        if !p.try_exists().map_err(|_| DRIFT)? {
            new_file(&p, text.as_bytes())?;
        }
        check(owner::read_text(&p, LIMIT)? == text, DRIFT)?;
        let doc = self.app(&["validate-reply", path(&self.path("plan"))?, path(&p)?])?;
        check(
            doc["state"] == "validated"
                && doc["graded"] == false
                && doc["ticket_consumed"] == false
                && doc["task"] == self.scope.owner["id"]
                && doc["ticket"] == self.ticket
                && doc["source_sha256"] == self.scope.source_hash(),
            MISMATCH,
        )?;
        self.candidate = doc["candidate_sha256"]
            .as_str()
            .filter(|v| crate::runtime::valid_digest(v))
            .ok_or(MISMATCH)?
            .into();
        self.answer = text;
        Ok(())
    }
    fn answer_path(&self) -> PathBuf {
        if self.scope.engine.proposal() {
            return self.path("proposal/answer.json");
        }
        self.path(&format!("answer-{}.json", &digest(&self.answer)[..18]))
    }
    fn bind(&mut self, image: &str, w: &mut Worker<'_>) -> Res<()> {
        check(
            tag(image),
            "Enter an existing local Linux Node 24 image tag or digest.",
        )?;
        self.unchanged()?;
        w.note(1, "Probing local Docker and its isolated Node 24 verifier")?;
        self.runtime = self.app(&["runtime", "--image", image])?;
        check(
            self.runtime["proof"]["seccomp"] == true
                && self.runtime["proof"]["uid"] == 65534
                && self.runtime["proof"]["version"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("v24."))
                && self.runtime["worker"]
                    .as_str()
                    .is_some_and(crate::runtime::valid_digest)
                && self.runtime["image"]
                    .as_str()
                    .and_then(|v| v.strip_prefix("sha256:"))
                    .is_some_and(crate::runtime::valid_digest),
            MISMATCH,
        )?;
        Ok(())
    }
    pub fn consent(&self) -> String {
        json_hash(json!([
            self.scope.source_hash(),
            self.scope.owner_hash(),
            self.routes,
            self.runtime,
            self.scope.project,
            self.scope.engine.binding.sha256,
            self.ticket,
            digest(&self.packet),
            self.opened["scope_sha256"]
        ]))
    }
    fn grade(self, w: &mut Worker<'_>) -> Res<Review> {
        self.unchanged()?;
        let status = self.app(&["status"])?;
        check(
            status["runtime"] == self.runtime
                && status["pending"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v == &self.ticket)),
            DRIFT,
        )?;
        if self.scope.engine.proposal() {
            self.verify_proposal_bytes()?;
        }
        let plan = self.path("plan");
        let answer = self.answer_path();
        let out = self.path("review");
        check(owner::read_text(&answer, LIMIT)? == self.answer, DRIFT)?;
        let doc = self.app(&["validate-reply", path(&plan)?, path(&answer)?])?;
        check(
            doc["candidate_sha256"] == self.candidate
                && doc["ticket"] == self.ticket
                && doc["ticket_consumed"] == false,
            MISMATCH,
        )?;
        w.note(1, "Running project check in the independent Node sandbox")?;
        (w.emit)(Progress::Grading);
        let (code, bytes) = self.invoke(
            &[
                "project",
                "check",
                path(&plan)?,
                path(&answer)?,
                "--out",
                path(&out)?,
            ],
            || w.cancel.load(Ordering::Acquire),
        )?;
        w.checkpoint()?;
        let report = owner::parse(std::str::from_utf8(&bytes).map_err(|_| MISMATCH)?)?;
        check(report["passed"] == (code == 0), MISMATCH)?;
        self.completed(w, report)
    }
    fn reopen(scope: Selection, dir: PathBuf, w: &mut Worker<'_>) -> Res<Review> {
        w.note(1, "Checking the saved CLI verdict, ticket and source")?;
        scope.verify()?;
        let info = crate::paired::discover(&scope.engine.binding, &scope.storage)?;
        check(
            !scope.engine.codex() || info.codex,
            "The reviewed CLI does not advertise an interactive Codex route.",
        )?;
        check(
            dir.parent() == Some(scope.storage.as_path())
                && dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|n| n.strip_prefix("session-"))
                    .is_some_and(|v| v.len() == 6 && v.bytes().all(|b| b.is_ascii_alphanumeric())),
            "Choose an existing session under this native home.",
        )?;
        owner::directory(&dir)?;
        let mut s = Self::empty(scope, dir);
        s.version()?;
        s.opened = s.project(&["status"])?;
        s.routes = s.app(&["routes"])?;
        s.validate_routes()?;
        s.unchanged()?;
        s.load_packet(&owner::metadata(&s.path("ticket.json"), 65536)?)?;
        if s.scope.engine.codex() {
            s.release = owner::metadata(&s.path("release.json"), 65536)?;
            s.validate_release()?;
        }
        if s.scope.engine.proposal() {
            s.load_proposal_files(None)?;
        }
        let report = record(&s.path("review/report.json"))?;
        s.runtime = s.app(&["status"])?["runtime"].clone();
        check(
            s.runtime["proof"]["seccomp"] == true
                && s.runtime["proof"]["uid"] == 65534
                && s.runtime["proof"]["version"]
                    .as_str()
                    .is_some_and(|v| v.starts_with("v24.")),
            MISMATCH,
        )?;
        s.candidate = report["candidate"]
            .as_str()
            .filter(|v| crate::runtime::valid_digest(v))
            .ok_or(MISMATCH)?
            .to_owned();
        (w.emit)(Progress::Location(s.dir.clone()));
        s.completed(w, report)
    }
    pub fn verifier_steps(&self, image: &str) -> Value {
        let prefix = vec![
            self.scope
                .engine
                .binding
                .path
                .to_string_lossy()
                .into_owned(),
            "--home".into(),
            self.scope.storage.to_string_lossy().into_owned(),
            "-p".into(),
            self.scope.project.clone(),
            "--json".into(),
        ];
        let mut probe = prefix.clone();
        let mut grade = prefix;
        probe.extend([
            "app".into(),
            "runtime".into(),
            "--image".into(),
            image.into(),
        ]);
        grade.extend([
            "project".into(),
            "check".into(),
            self.path("plan").to_string_lossy().into_owned(),
            self.answer_path().to_string_lossy().into_owned(),
            "--out".into(),
            self.path("review").to_string_lossy().into_owned(),
        ]);
        json!([probe, grade])
    }
    fn completed(self, w: &mut Worker<'_>, report: Value) -> Res<Review> {
        w.note(1, "Verifying the CLI receipt, diff and full candidate")?;
        id(&report["id"], "app-")?;
        let diff = owner::read_text(&self.path("review/candidate.diff"), 900_000)?;
        let review = Review {
            session: self,
            report,
            diff,
        };
        review.check_files()?;
        w.checkpoint()?;
        Ok(review)
    }
    pub fn learned(&self) -> Res<Vec<kryzz_skills::Record>> {
        self.version()?;
        let d = self.simple(&["library", "list", "--scope", "learned"])?;
        let rows = d["items"].as_array().ok_or(MISMATCH)?;
        check(
            d["schema"] == "kryzz.library/v1" && rows.len() <= 128 && d["count"] == rows.len(),
            MISMATCH,
        )?;
        rows.iter()
            .map(|r| {
                let key = r["key"].as_str().ok_or(MISMATCH)?;
                let doc: kryzz_skills::Skill =
                    serde_json::from_value(r["document"].clone()).map_err(|_| MISMATCH)?;
                let enabled = r["enabled"].as_bool().ok_or(MISMATCH)?;
                check(
                    r["scope"] == "learned"
                        && valid_slug(&doc.id)
                        && [
                            format!("learned/{}", doc.id),
                            format!("learned/app/{}", doc.id),
                        ]
                        .contains(&key.to_owned())
                        && r["locked"] == true
                        && doc.sha256() == r["sha256"]
                        && doc.body.len() <= 4096
                        && r["pending"].is_null()
                        && r["previous"].is_null()
                        && r["approval"].is_null(),
                    MISMATCH,
                )?;
                Ok(kryzz_skills::Record {
                    scope: "learned".into(),
                    key: key.into(),
                    sha256: doc.sha256(),
                    document: doc,
                    enabled,
                    locked: true,
                    approval: None,
                    pending: None,
                    previous: None,
                    state: if enabled { "Active" } else { "Rolled back" }.into(),
                })
            })
            .collect()
    }
}
impl Review {
    pub fn pin(&self) -> String {
        json_hash(json!([
            self.report,
            digest(&self.diff),
            self.session.consent()
        ]))
    }
    fn check_files(&self) -> Res<()> {
        let s = &self.session;
        let r = &self.report;
        let passed = self.passed();
        let hash = digest(&self.diff);
        check(
            r["task"] == s.scope.owner["id"]
                && r.get("cycle").is_some_and(Value::is_null)
                && r["diff"] == hash
                && r["runtime"] == s.runtime["image"]
                && r["worker"] == s.runtime["worker"]
                && r["source"] == s.scope.source_hash()
                && r["manifest"] == s.scope.owner_hash()
                && r["status"] == if passed { "checked" } else { "failed" }
                && r["backend"]
                    == if s.scope.engine.codex() {
                        "codex"
                    } else if s.scope.engine.direct() {
                        "direct"
                    } else {
                        "manual"
                    }
                && r["ticket"] == s.ticket
                && r["candidate"] == s.candidate,
            MISMATCH,
        )?;
        if s.scope.engine.proposal() {
            s.verify_proposal_bytes()?;
            check(
                s.proposed_diff == self.diff
                    && s.proposal["diff_sha256"] == hash
                    && s.proposal["candidate_sha256"] == r["candidate"]
                    && r["provider"] == s.scope.engine.provider
                    && r["model"] == s.scope.engine.model
                    && r["calls"] == u8::from(s.scope.engine.direct()),
                MISMATCH,
            )?;
        }
        let checks = r["checks"].as_object().ok_or(MISMATCH)?;
        let owner_checks = s.scope.owner["checks"].as_array().ok_or(MISMATCH)?;
        check(
            checks.len() == owner_checks.len() + 1
                && checks.contains_key("build")
                && owner_checks
                    .iter()
                    .all(|c| c["id"].as_str().is_some_and(|x| checks.contains_key(x)))
                && checks.values().all(Value::is_boolean)
                && passed == checks.values().all(|c| c == true),
            MISMATCH,
        )?;
        check(
            s.app(&["inspect", self.run()])? == *r
                && record(&s.path("review/report.json"))? == *r
                && owner::read_text(&s.path("review/candidate.diff"), 900_000)? == self.diff,
            MISMATCH,
        )?;
        let candidate = owner::freeze(&s.path("review/candidate"), &s.scope.owner)?;
        let changed: Vec<_> = candidate
            .iter()
            .filter_map(|(k, v)| (s.scope.files.get(k) != Some(v)).then_some(k))
            .collect();
        let editable = s.scope.owner["editable"].as_array().ok_or(MISMATCH)?;
        check(
            !changed.is_empty()
                && changed
                    .iter()
                    .all(|k| editable.iter().any(|v| v == k.as_str()))
                && r["changes"] == json!(changed)
                && r["candidate"] == json_hash(json!(candidate)),
            MISMATCH,
        )
    }
    fn output(&self, target: &Path) -> Res<()> {
        let parent = target
            .parent()
            .ok_or("Choose a new folder with an existing parent.")?;
        owner::directory(parent)?;
        check(
            target
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| {
                    !s.ends_with([' ', '.'])
                        && !s.contains([':', '/', '\\'])
                        && !s.chars().any(char::is_control)
                })
                && !target.try_exists().map_err(|_| DRIFT)?
                && separate(&self.session.scope.root, target)
                && separate(&self.session.dir, target),
            "Export to a new folder outside both the source and the private session.",
        )
    }
    fn export(&self, out: &Path, pin: &str) -> Res<()> {
        check(
            self.passed() && self.pin() == pin,
            "Only a reviewed passing result can be exported.",
        )?;
        let s = &self.session;
        self.output(out)?;
        s.unchanged()?;
        self.check_files()?;
        let v = s.project(&[
            "approve",
            path(&s.path("plan"))?,
            path(&s.path("review"))?,
            "--expect",
            &digest(&self.diff),
            "--out",
            path(out)?,
        ])?;
        check(
            v["status"] == "approved"
                && v["id"] == self.run()
                && v["candidate"] == self.report["candidate"]
                && v["exported"] == s.scope.files.len()
                && json_hash(json!(owner::freeze(out, &s.scope.owner)?)) == v["candidate"],
            "The exported copy could not be confirmed. Inspect it before use.",
        )
    }
    fn restore(&self, out: &Path) -> Res<()> {
        self.output(out)?;
        let s = &self.session;
        s.unchanged()?;
        let v = s.project(&[
            "rollback",
            path(&s.path("plan"))?,
            self.run(),
            "--out",
            path(out)?,
        ])?;
        check(
            v["status"] == "rolled-back"
                && v["id"] == self.run()
                && v["source"] == s.scope.source_hash()
                && owner::freeze(out, &s.scope.owner)? == s.scope.files,
            "Inspect the restored copy before using it.",
        )
    }
    pub fn save_patch(&self, p: &Path) -> Res<()> {
        self.output(p)?;
        check(
            p.extension().is_some_and(|e| e == "diff")
                && self.passed()
                && digest(&self.diff) == self.report["diff"],
            MISMATCH,
        )?;
        let v = self.session.app(&["inspect", self.run()])?;
        check(
            v["status"] == "approved"
                && v["diff"] == self.report["diff"]
                && v["candidate"] == self.report["candidate"],
            "Export the approved copy before saving its patch.",
        )?;
        new_file(p, self.diff.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    const OLD: &str = "export function seats(wanted, available) {\n  return wanted;\n}\n";
    const NEW:&str="export function seats(wanted, available) {\n  return Math.max(0, Math.min(wanted, available));\n}\n";
    fn setup() -> (TempDir, Selection) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Hall source");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("capacity.js"), OLD).unwrap();
        fs::write(root.join("readme.txt"), "not authorized").unwrap();
        let owner = json!({"schema":"kryzz.app/v2","id":"seats","split":"work","goal":"Limit seat requests to available capacity and reject negative counts.","build":"esm-link","steps":["Keep normal counts unchanged."],"tags":["capacity"],"files":["capacity.js"],"editable":["capacity.js"],"checks":[
   {"id":"usual","kind":"call","name":"seats","args":[2,5],"expect":2,"file":"capacity.js","protected":true,"signal":"bounds"},
   {"id":"max","kind":"call","name":"seats","args":[8,4],"expect":4,"file":"capacity.js","protected":false,"signal":"bounds"},
   {"id":"negative","kind":"call","name":"seats","args":[-2,3],"expect":0,"file":"capacity.js","protected":false,"signal":"bounds"}]});
        let files = owner::freeze(&root, &owner).unwrap();
        let binding = Binding::new(
            std::env::var_os("KRYZZ_TEST_PROJECT_CLI")
                .map(PathBuf::from)
                .unwrap_or_else(|| dir.path().join("kryzz")),
            LINUX_PIN.into(),
        )
        .unwrap();
        let selection = Selection {
            root,
            owner,
            files,
            storage: dir.path().join("work"),
            project: "hall".to_owned(),
            engine: Engine {
                binding,
                provider: "manual".into(),
                client: None,
                opencode: false,
                model: "operator".into(),
            },
            prompt: "Fix the seats calculation within the allowed files.".into(),
        };
        (dir, selection)
    }
    #[test]
    fn direct_review_cannot_be_reused_or_armed_after_changed_scope() {
        let (dir, mut scope) = setup();
        scope.engine.provider = "openrouter".into();
        scope.engine.model = "vendor/version".into();
        let mut session = Session::empty(scope, dir.path().to_owned());
        session.ticket = "job-000123abcd".into();
        session.packet = "public test data".into();
        session.routes = json!({"build":{"provider":"openrouter","model":"vendor/version"},
            "critic":{"provider":"rules"},"reviewer":{"provider":"rules"}});
        let dispatch = || Dispatch::review(&session).unwrap();
        let mut a = dispatch();
        assert!(a.confirm().is_err());
        a.understood = true;
        let err = run(Action::Send(Box::new(a))).unwrap_err();
        assert!(err.contains("explicit approval"));
        for edit in 0..11 {
            let mut a = dispatch();
            let s = &mut a.session;
            match edit {
                0 => s.scope.prompt.push('x'),
                1 => s.scope.engine.provider = "deepseek".to_owned(),
                2 => s.scope.engine.model.push('x'),
                3 => s.scope.files.get_mut("capacity.js").unwrap().push(' '),
                4 => s.scope.owner["editable"] = json!([]),
                5 => s.routes["build"]["output"] = json!(300),
                6 => s.ticket.push('x'),
                7 => s.packet.push(' '),
                8 => s.dir.push("other"),
                9 => s.scope.engine.opencode = true,
                _ => s.scope.engine.binding.sha256 = "f".repeat(64),
            }
            a.understood = true;
            assert_eq!(a.confirm().unwrap_err(), DRIFT);
        }
        let mut a = dispatch();
        a.understood = true;
        a.confirm().unwrap();
        assert!(a.confirm().is_err());
        a.session.scope.prompt.push('x');
        assert_eq!(run(Action::Send(Box::new(a))).unwrap_err(), DRIFT);
        let mut manual = session;
        manual.scope.engine.provider = "manual".into();
        assert!(Dispatch::review(&manual).is_err());
    }

    fn run(a: Action) -> Res<ResultPage> {
        Worker {
            cancel: Arc::default(),
            emit: &mut |_| {},
        }
        .run(a)
    }
    fn mock_reply(s: &Session, passing: bool) -> String {
        let public = owner::parse(&s.packet).unwrap();
        assert_eq!(public["source"], json!({"capacity.js":OLD}));
        assert!(public["task"].get("checks").is_none() && !s.packet.contains("not authorized"));
        json!({"ticket":public["ticket"],"changes":[{"path":"capacity.js","content":if passing{NEW}else{"export function seats(wanted, available) {\n  return Math.min(wanted, available);\n}\n"}}]}).to_string()
    }
    fn image() -> String {
        std::env::var("KRYZZ_TEST_DOCKER_IMAGE").unwrap()
    }
    fn frozen(scope: Selection) -> Session {
        let ResultPage::Opened(opened) = run(Action::Open(scope)).unwrap() else {
            panic!()
        };
        let ResultPage::Frozen(s) = run(Action::Freeze(opened)).unwrap() else {
            panic!()
        };
        s
    }
    fn validated(s: Session, pass: bool) -> Session {
        let reply = mock_reply(&s, pass);
        let ResultPage::Validated(s) = run(Action::Validate(s, reply)).unwrap() else {
            panic!()
        };
        s
    }
    #[test]
    #[ignore = "requires reviewed Rust CLI and explicit trusted local grading image"]
    fn passing_real_project_exports_patch_and_restores_copy() {
        let (dir, scope) = setup();
        let s = frozen(scope.clone());
        assert!(s.learned().unwrap().is_empty());
        let s = validated(s, true);
        let mut log = Vec::<Progress>::new();
        let ResultPage::Reviewed(r) = Worker {
            cancel: Arc::default(),
            emit: &mut |p| log.push(p),
        }
        .run(Action::Check(s, image()))
        .unwrap() else {
            panic!()
        };
        assert!(r.passed());
        assert_eq!(r.report["cycle"], Value::Null);
        assert!(log.iter().any(|p| matches!(p, Progress::Grading)));
        assert_eq!(r.report["checks"].as_object().unwrap().len(), 4);
        let ResultPage::Reviewed(reloaded) =
            run(Action::Reopen(scope.clone(), r.session.dir.clone())).unwrap()
        else {
            panic!()
        };
        assert_eq!(r.pin(), reloaded.pin());
        let approved = dir.path().join("approved");
        let restored = dir.path().join("restored");
        let saved = dir.path().join("approved.diff");
        assert!(r.save_patch(&saved).is_err());
        for invalid in [
            scope.root.clone(),
            scope.root.join("new"),
            r.session.dir.join("new"),
        ] {
            assert!(r.export(&invalid, &r.pin()).is_err());
        }
        assert!(r.export(&approved, "other").is_err());
        fs::write(scope.root.join("capacity.js"), NEW).unwrap();
        assert!(r.export(&approved, &r.pin()).is_err());
        fs::write(scope.root.join("capacity.js"), OLD).unwrap();
        let file = r.session.path("review/candidate.diff");
        fs::write(&file, "changed\n").unwrap();
        assert!(r.export(&approved, &r.pin()).is_err());
        fs::write(&file, &r.diff).unwrap();
        assert!(!approved.exists());
        run(Action::Export(r.clone(), approved.clone(), r.pin())).unwrap();
        r.save_patch(&saved).unwrap();
        assert_eq!(fs::read_to_string(&saved).unwrap(), r.diff);
        assert_eq!(
            fs::read_to_string(approved.join("capacity.js")).unwrap(),
            NEW
        );
        assert!(!approved.join("readme.txt").exists());
        run(Action::Restore(r, restored.clone())).unwrap();
        for p in [restored, scope.root] {
            assert_eq!(fs::read_to_string(p.join("capacity.js")).unwrap(), OLD);
        }
    }
    #[test]
    #[ignore = "requires reviewed Rust CLI and explicit trusted local grading image"]
    fn completed_failure_blocks_export() {
        let (dir, scope) = setup();
        let s = validated(frozen(scope), false);
        let ResultPage::Reviewed(r) = run(Action::Check(s, image())).unwrap() else {
            panic!()
        };
        assert!(!r.passed());
        assert_eq!(r.report["status"], "failed");
        assert_eq!(r.report["passed"], false);
        assert!(r.export(&dir.path().join("out"), &r.pin()).is_err());
    }
    #[test]
    #[ignore = "requires reviewed Rust CLI and explicit trusted local grading image"]
    fn cancel_at_first_check_cannot_export() {
        let (_dir, scope) = setup();
        let s = validated(frozen(scope), true);
        let cancel = Arc::new(AtomicBool::new(false));
        let signal = cancel.clone();
        let err = Worker {
            cancel,
            emit: &mut |p| {
                if matches!(p, Progress::Grading) {
                    signal.store(true, Ordering::Release)
                }
            },
        }
        .run(Action::Check(s.clone(), image()))
        .unwrap_err();
        assert!(err.contains("Stop requested"), "{err}");
        assert_eq!(s.simple(&["status"]).unwrap()["stopped"], true);
    }
    #[test]
    #[ignore = "requires official 0.4.0-rust.5 CLI"]
    fn malformed_replies_and_drift_are_blocked_before_grading() {
        let (_dir, scope) = setup();
        let s = frozen(scope.clone());
        for bad in [
            r#"{"ticket":"bad","changes":[]}"#.into(),
            mock_reply(&s, true).replace("capacity.js", "../x.js"),
            mock_reply(&s, true).replace("capacity.js", "index.js"),
        ] {
            assert!(run(Action::Validate(s.clone(), bad)).is_err());
        }
        let s = validated(s, true);
        assert!(s
            .build_command(&["native", "run", "--allow-spend"])
            .is_err());
        assert!(run(Action::Check(s.clone(), "--help".into())).is_err());
        fs::write(scope.root.join("capacity.js"), NEW).unwrap();
        assert!(run(Action::Open(scope)).is_err());
        assert!(run(Action::Check(s.clone(), "missing:node".into())).is_err());
        assert!(!s.path("review").exists());
    }
    #[test]
    #[ignore = "requires official Rust CLI. No model or engine launch"]
    fn manual_cli_cannot_spend_even_with_an_operator_ticket() {
        let (_dir, scope) = setup();
        let s = frozen(scope);
        assert!(s.build_command(&["app", "cycle", "--allow-spend"]).is_err());
        let ResultPage::Withdrawn(ticket) = run(Action::Withdraw(s.clone())).unwrap() else {
            panic!()
        };
        assert_eq!(ticket, s.ticket);
        assert!(run(Action::Validate(s.clone(), mock_reply(&s, true))).is_err());
        assert!(s
            .build_command(&["native", "run", "--allow-spend"])
            .is_err());
        assert!(!s.path("review").exists());
    }

    #[test]
    #[ignore = "Requires reviewed native Linux CLI. No network."]
    fn real_provider_catalog_approved_request_bytes_and_withdrawal() {
        for (provider, model) in [
            ("openrouter", "openai/gpt-4.1-mini-2025-04-14"),
            ("openai", "gpt-4.1-mini-2025-04-14"),
            ("deepseek", "deepseek-v4-flash"),
        ] {
            let (_dir, mut selection) = setup();
            selection.engine.provider = provider.into();
            selection.engine.model = model.into();
            let mut s = frozen(selection);
            assert_eq!(s.authorization["max_calls"], 1);
            assert_eq!(
                s.authorization["first_request_sha256"],
                digest(&s.transport)
            );
            let args = s.send_args().unwrap();
            assert_eq!(args[7], "send");
            assert_eq!(args[11], s.authorization["approval_sha256"]);
            assert!(args.iter().any(|x| x == "--allow-share"));
            assert!(args.iter().any(|x| x == "--allow-spend"));
            assert!(args.iter().any(|x| x == "--allow-live"));
            assert!(s.terminal_preview().unwrap().contains(&args[11]));
            let mut quoted = s.clone();
            quoted.dir.push("O'Connor & Co");
            let preview = quoted.terminal_preview().unwrap();
            assert!(preview.starts_with('['));
            assert_eq!(
                owner::parse(&preview).unwrap(),
                json!(quoted.send_args().unwrap())
            );
            assert!(s.build_command(&["project", "send"]).is_err());
            assert!(s.validate_answer("{}").is_err());
            let mut d = Dispatch::review(&s).unwrap();
            d.understood = true;
            d.confirm().unwrap();
            // Detect an altered body before the sending process can receive a key.
            fs::write(s.path("handoff/transport.json"), "{}").unwrap();
            assert_eq!(run(Action::Send(Box::new(d))).unwrap_err(), MISMATCH);
            assert!(matches!(
                run(Action::Withdraw(s)).unwrap(),
                ResultPage::Withdrawn(_)
            ));
        }
    }

    #[test]
    #[ignore = "Requires reviewed native Linux CLI. Zero-call OpenCode transfer."]
    fn opencode_is_a_user_initiated_transfer() {
        let (_dir, mut selection) = setup();
        selection.engine.opencode = true;
        let s = frozen(selection);
        let ticket = record(&s.path("ticket.json")).unwrap();
        assert_eq!(ticket["interactive"]["automated"], false);
        assert_eq!(ticket["calls"], 0);
        assert!(Dispatch::review(&s).is_err());
        run(Action::Withdraw(s)).unwrap();
    }

    #[test]
    #[ignore = "requires official Rust CLI. No provider calls"]
    fn interactive_route_is_an_operator_handoff() {
        let (_dir, mut scope) = setup();
        scope.engine.provider = "alibaba".into();
        scope.engine.model = "qwen-coder".into();
        let s = frozen(scope);
        assert_eq!(s.routes["build"]["provider"], "alibaba");
        assert_eq!(s.routes["build"]["model"], "qwen-coder");
        let public = owner::parse(&s.packet).unwrap();
        assert!(public["task"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step == &s.scope.prompt));
        assert!(public["task"].get("checks").is_none());
        run(Action::Withdraw(s)).unwrap();
    }
}
