//! One human-operated Codex handoff. Kryzz is the only executable launched
//! here. Even a verified sign-in is neither a model grant nor proof of quota.
use super::*;
use crate::runtime::valid_digest;
use std::{
    env,
    time::{SystemTime, UNIX_EPOCH},
};

pub const NOTICE:&str="Check ChatGPT sign-in, workspace and usage in Codex yourself. Available credits or metered usage may apply after included limits. Stop if you cannot confirm your allowance and controls.";
const SCHEMA_PIN: &str = "34fa14fd77bb40b4bda95150c45b482d02940a07f61f8faa14d038d5f6eca462";
const PACKET: usize = 262144;
const LOGIN:&str="Confirm ChatGPT sign-in in your official Codex CLI. Review the account and exact model before continuing.";
const EXPIRED: &str =
    "Handoff expired or the clock changed. Withdraw this ticket and prepare a new one.";
const RECEIPT: &str = "Codex receipt mismatch. Do not share the packet or use this answer.";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
fn version(v: &str) -> bool {
    let digits = |value: &str, n: usize| {
        (1..=n).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
    };
    let (main, suffix) = v.split_once('-').unwrap_or((v, ""));
    let mut parts = main.split('.');
    [3, 5, 4]
        .iter()
        .all(|&n| parts.next().is_some_and(|p| digits(p, n)))
        && parts.next().is_none()
        && (main == v
            || suffix
                .split_once('.')
                .is_some_and(|(name, n)| matches!(name, "rc" | "alpha" | "beta") && digits(n, 4)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Native {
    pub executable: PathBuf,
    pub pin: String,
    home: PathBuf,
}
impl Native {
    pub fn new(executable: &str, pin: &str) -> Res<Self> {
        let home = env::home_dir().filter(|p| p.is_absolute()).ok_or(LOGIN)?;
        check(
            env::var_os("CODEX_HOME").is_none_or(|v| v == home.join(".codex")),
            "A custom Codex home cannot be probed. Review your active account separately.",
        )?;
        let executable = PathBuf::from(executable.trim());
        let pin = pin.trim().to_ascii_lowercase();
        check(executable.is_absolute()&&executable.file_name().is_some_and(|n|n==if cfg!(windows){"codex.exe"}else{"codex"})
            && valid_digest(&pin),"Use the absolute path and independently reviewed SHA-256 of the official native Codex executable.")?;
        Ok(Self {
            executable,
            pin,
            home,
        })
    }
    #[cfg(all(test, target_os = "linux"))]
    pub fn test_home(&mut self, home: PathBuf) {
        self.home = home;
    }
    fn attach(&self, cmd: &mut Command) {
        cmd.env(
            if cfg!(windows) { "USERPROFILE" } else { "HOME" },
            &self.home,
        )
        .arg("--executable")
        .arg(&self.executable)
        .args(["--sha256", &self.pin]);
    }
    pub(super) fn status(self, binding: &Binding) -> Res<Status> {
        check(crate::paired::approved_cli()? == binding.sha256, MISMATCH)?;
        let temp = tempfile::Builder::new()
            .prefix("kryzz-account-")
            .tempdir()
            .map_err(|_| "Cannot create a private status directory.")?;
        let (mut cmd, _image) = crate::paired::project_command(binding, temp.path())?;
        cmd.args(["--json", "codex", "status"]);
        self.attach(&mut cmd);
        let v = crate::paired::read_json(cmd, 20).map_err(|_| {
            "Status unavailable. Check the reviewed CLI and temporary folder permissions."
        })?;
        Status::parse(self, v)
    }
}

#[derive(Debug, Clone)]
pub struct Status {
    pub native: Native,
    pub state: String,
    pub version: Option<String>,
}
impl Status {
    fn parse(native: Native, v: Value) -> Res<Self> {
        let state = v["state"]
            .as_str()
            .filter(|s| {
                matches!(
                    *s,
                    "chatgpt"
                        | "login_required"
                        | "other_login"
                        | "unknown"
                        | "unavailable"
                        | "untrusted"
                        | "unsupported"
                        | "timeout"
                )
            })
            .ok_or(RECEIPT)?;
        let number = v["cli_version"].as_str().filter(|v| version(v));
        check(
            (state != "chatgpt" || number.is_some())
                && v == json!({"schema":"kryzz.codex-status/v1","state":state,"chatgpt":state=="chatgpt","cli_version":number,"model_calls":0,"automated":false,"quota_verified":false,"login_command":["codex","login"],"status_command":["codex","login","status"]}),
            RECEIPT,
        )?;
        Ok(Self {
            native,
            state: state.into(),
            version: number.map(str::to_owned),
        })
    }
    pub fn label(&self) -> &'static str {
        match self.state.as_str() {
            "chatgpt" => "ChatGPT sign-in detected. Confirm your active workspace in Codex.",
            "login_required" => "Signed out. Run codex login, choose ChatGPT, then recheck.",
            "other_login" => "Another login method is active. A ChatGPT sign-in is required.",
            "untrusted" => "Untrusted executable or changed SHA-256. Verify your installation.",
            "unavailable" => {
                "Codex is unavailable. Check the native executable and its permissions."
            }
            "unsupported" => {
                "Unsupported CLI or platform. Review the official CLI setup and options."
            }
            "timeout" => "Status check timed out. No sign-in confirmed.",
            _ => "Sign-in method unknown. Check the official CLI and default profile.",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Client {
    Checked(Status),
    Operator,
    // Only a read-only review can reconstruct this from a saved job.
    Archived,
}
impl Client {
    pub(super) fn outside(&self, source: &Path) -> Res<()> {
        if let Self::Checked(status) = self {
            check(
                status.state == "chatgpt" && status.version.as_deref().is_some_and(version),
                LOGIN,
            )?;
            check(
                separate(source, &status.native.executable),
                "Use an official CLI installed outside the selected source.",
            )?;
        }
        Ok(())
    }
    fn verify(&self, v: &Value) -> Res<()> {
        let valid = match self {
            Self::Operator => v == &json!({"mode":"operator_check"}),
            Self::Checked(s) => {
                v == &json!({"mode":"checked_cli","version":s.version,"executable_sha256":s.native.pin})
            }
            Self::Archived => {
                v == &json!({"mode":"operator_check"})
                    || (v.as_object().is_some_and(|m| m.len() == 3)
                        && v["mode"] == "checked_cli"
                        && v["version"].as_str().is_some_and(version)
                        && v["executable_sha256"].as_str().is_some_and(valid_digest))
            }
        };
        check(valid, RECEIPT)
    }
}
#[derive(Default)]
pub struct Account {
    pub checked: bool,
    pub operator_confirmed: bool,
    pub executable: String,
    pub pin: String,
    pub observed: Option<Status>,
}
impl Account {
    pub fn client(&self) -> Res<Client> {
        if self.checked {
            let s = self.observed.as_ref().ok_or(LOGIN)?;
            check(
                s.state == "chatgpt"
                    && s.native.executable == Path::new(self.executable.trim())
                    && s.native.pin == self.pin.trim().to_ascii_lowercase(),
                LOGIN,
            )?;
            Ok(Client::Checked(s.clone()))
        } else {
            check(self.operator_confirmed, LOGIN)?;
            Ok(Client::Operator)
        }
    }
    pub fn forget(&mut self) {
        self.observed = None;
        self.operator_confirmed = false;
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub raw: String,
    pub file: Option<PathBuf>,
    pub events: bool,
}
impl Reply {
    pub fn inspect(text: &str, file: Option<PathBuf>, events: bool) -> Res<Self> {
        let limit = if events { 2 * PACKET } else { PACKET };
        let raw = if let Some(path) = &file {
            check(
                path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case(if events { "jsonl" } else { "json" })
                }) && safe_reply(path),
                "Use a private answer.json or .jsonl outside configuration and login folders.",
            )?;
            owner::read_text(path, limit)?
        } else {
            check(
                !events && text.len() <= limit,
                "Paste one JSON object up to 256 KiB. Use a file for events.",
            )?;
            text.to_owned()
        };
        check(
            !raw.starts_with('\u{feff}')
                && !raw.trim().is_empty()
                && !owner::controls(&raw)
                && !raw.replace("\r\n", "\n").contains('\r'),
            "Choose clean UTF-8 without a byte order mark, terminal escapes or hidden controls.",
        )?;
        check(
            raw.lines().take(2049).count() <= 2048,
            "Remove excessive blank lines and review the returned object again.",
        )?;
        if events {
            check(
                (4..=64).contains(&raw.lines().count()),
                "Use a single, complete tool-free turn of at most 64 events.",
            )?;
            for line in raw.lines() {
                let v = owner::parse(line)?;
                check(
                    !owner::sensitive(&v.to_string(), false),
                    "Remove any credentials before loading a reply.",
                )?;
            }
        } else {
            owner::reply(&raw)?;
        }
        Ok(Self { raw, file, events })
    }
    pub fn hash(&self) -> String {
        digest(&self.raw)
    }
}
// The picker never proposes account data, credential folders or linked entries.
pub fn safe_reply(path: &Path) -> bool {
    !path.components().any(|p| {
        let name = p.as_os_str().to_string_lossy().to_ascii_lowercase();
        matches!(
            name.as_str(),
            ".codex"
                | ".kryzz-evolution"
                | ".aws"
                | ".ssh"
                | ".gnupg"
                | ".azure"
                | "auth.json"
                | "credentials.json"
                | "config.json"
                | "token.json"
                | "tokens.json"
                | "secrets.json"
        ) || owner::controls(&name)
    })
}

/// The reviewed .5 runtime emits model and sandbox flags. A model alone does
/// not select a provider. Keep the raw receipt exact, and display only the
/// stricter per-invocation argv. Never pass this array to a shell or child.
fn core_argv(model: &str) -> Value {
    json!([
        "codex",
        "--sandbox",
        "read-only",
        "--ask-for-approval",
        "on-request",
        "--disable",
        "shell_tool",
        "--disable",
        "apps",
        "--disable",
        "hooks",
        "--disable",
        "multi_agent",
        "-c",
        "web_search=\"disabled\"",
        "--model",
        model
    ])
}
pub fn official_argv(model: &str) -> Res<Value> {
    Route::Codex.validate(model)?;
    let mut args = core_argv(model);
    args.as_array_mut().ok_or(RECEIPT)?.splice(
        1..1,
        [
            json!("-c"),
            json!("model_provider=\"openai\""),
            json!("-c"),
            json!("forced_login_method=\"chatgpt\""),
        ],
    );
    Ok(args)
}

impl Session {
    // Fixed subcommands only. The generic offline runner still rejects --allow-share.
    // No terminal, login, API credential, plugin or model invocation occurs here.
    fn codex_request(&self, action: &str, reply: Option<(&Path, &str, bool)>) -> Res<Value> {
        let client = self.scope.engine.client.as_ref().ok_or(LOGIN)?;
        check(
            self.scope.engine.codex()
                && self.scope.engine.binding.sha256 == crate::paired::approved_cli()?
                && !matches!(client, Client::Archived),
            RECEIPT,
        )?;
        owner::directory(&self.dir)?;
        let (mut cmd, _image) =
            crate::paired::project_command(&self.scope.engine.binding, &self.dir)?;
        cmd.arg("--home")
            .arg(&self.scope.storage)
            .args(["-p", &self.scope.project, "--json", "codex", action])
            .arg(self.path("plan"))
            .stderr(Stdio::piped());
        match (action, reply) {
            ("prepare", None) => {
                cmd.arg("--prompt-file")
                    .arg(self.path("direction.txt"))
                    .args([
                        "--seconds",
                        "120",
                        "--max-changed-bytes",
                        "196608",
                        "--expires-in",
                        "3600",
                        "--out",
                    ])
                    .arg(self.path("handoff"));
                if matches!(client, Client::Operator) {
                    cmd.arg("--interactive");
                }
            }
            ("handoff", None) => {
                cmd.arg(self.path("handoff"))
                    .args([
                        "--expect",
                        self.authorization["approval_sha256"]
                            .as_str()
                            .ok_or(RECEIPT)?,
                        "--allow-share",
                        "--allow-quota",
                        "--allow-sandbox",
                        "--out",
                    ])
                    .arg(self.path("packet"));
            }
            ("import", Some((file, pin, events))) => {
                cmd.arg(self.path("handoff"))
                    .arg(file)
                    .args(["--expect", pin, "--out"])
                    .arg(self.path("proposal"));
                if events {
                    cmd.arg("--events");
                }
            }
            _ => return Err(RECEIPT.into()),
        }
        if action != "import" {
            if let Client::Checked(s) = client {
                s.native.attach(&mut cmd);
            }
        }
        let (code, b) = self.execute(cmd, action, || false)?;
        check(code == 0 && b.len() <= 65536, RECEIPT)?;
        owner::parse(std::str::from_utf8(&b).map_err(|_| RECEIPT)?)
    }
    pub(super) fn prepare_codex(&self) -> Res<Value> {
        self.codex_request("prepare", None)
    }
    pub(super) fn load_codex(&mut self, r: &Value, packet: &Value) -> Res<()> {
        let client = self.scope.engine.client.as_ref().ok_or(LOGIN)?;
        client.verify(&r["client"])?;
        let model = &self.scope.engine.model;
        let editable = self.scope.owner["editable"]
            .as_array()
            .ok_or(RECEIPT)?
            .len();
        let expected = json!({"schema":"kryzz.codex-job/v1","id":self.ticket,"client":r["client"],"model":model,"state":"prepared",
            "request_sha256":digest(&self.packet),"approval_sha256":r["approval_sha256"],"budget":r["budget"],
            "expires_in":3600,"used":[],"references":[],"model_calls":0,"automated":false,"quota_verified":false,"notice":NOTICE});
        check(
            r["approval_sha256"].as_str().is_some_and(valid_digest)
                && expected == *r
                && self.packet.len() <= PACKET
                && packet.as_object().is_some_and(|m| m.len() == 9)
                && packet["instructions"].is_string()
                && packet["profile"]
                    == json!({"backend":"codex","model":model,"max_invocations":1,"max_files":editable,"max_changed_bytes":196608})
                && packet["reply_format"]
                    == json!({"changes":[{"content":"<full file with final newline>","path":"<editable path>"}],"ticket":self.ticket})
                && owner::metadata(&self.path("handoff/operator.json"), 65536)? == *r,
            RECEIPT,
        )?;
        self.authorization = r.clone();
        Ok(())
    }
    fn codex_files(&self) -> Res<()> {
        check(
            self.scope.engine.codex()
                && self.authorization["request_sha256"] == digest(&self.packet)
                && owner::read_text(&self.path("handoff/request.json"), PACKET)? == self.packet
                && owner::metadata(&self.path("handoff/operator.json"), 65536)?
                    == self.authorization
                && owner::metadata(&self.path("ticket.json"), 65536)? == self.authorization,
            DRIFT,
        )
    }
    pub(super) fn handoff(mut self, w: &mut Worker<'_>, grants: [bool; 4]) -> Res<Self> {
        check(
            grants == [true; 4] && self.release.is_null() && self.candidate.is_empty(),
            "Confirm the official provider and all three handoff permissions.",
        )?;
        w.note(
            0,
            "Checking the reviewed project, sign-in choice and quota acknowledgment",
        )?;
        self.unchanged()?;
        self.codex_files()?;
        w.checkpoint()?;
        self.release = self.codex_request("handoff", None)?;
        self.validate_release()?;
        new_file(
            &self.path("release.json"),
            self.release.to_string().as_bytes(),
        )?;
        Ok(self)
    }
    pub(super) fn validate_release(&self) -> Res<()> {
        self.codex_files()?;
        let start = self.release["issued_unix"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(RECEIPT)?;
        let end = start.checked_add(3600).ok_or(RECEIPT)?;
        let model = &self.scope.engine.model;
        let expected = json!({"schema":"kryzz.codex-handoff/v1","id":self.ticket,"state":"awaiting_reply","model":model,
            "client":self.authorization["client"],"request_sha256":digest(&self.packet),"approval_sha256":self.authorization["approval_sha256"],
            "issued_unix":start,"expires_unix":end,"model_calls":0,"automated":false,"quota_verified":false,"notice":NOTICE,
            "share_only":"request.json","sandbox":"read-only",
            "interactive_argv":core_argv(model)});
        check(
            official_argv(model)?.as_array().and_then(|a| a.last()) == self.release.get("model"),
            RECEIPT,
        )?;
        check(
            self.release == expected
                && owner::read_text(&self.path("packet/request.json"), PACKET)? == self.packet
                && digest(&owner::bounded(
                    &self.path("packet/reply.schema.json"),
                    65536,
                )?) == SCHEMA_PIN,
            RECEIPT,
        )
    }
    pub fn remaining(&self) -> u64 {
        let clock = now();
        if self.release["issued_unix"]
            .as_u64()
            .is_none_or(|n| clock < n)
        {
            return 0;
        }
        self.release["expires_unix"]
            .as_u64()
            .unwrap_or(0)
            .saturating_sub(clock)
    }
    pub fn released_text(&self) -> Res<&str> {
        self.validate_release()?;
        check(
            owner::metadata(&self.path("release.json"), 65536)? == self.release,
            DRIFT,
        )?;
        check(self.remaining() > 0 && self.candidate.is_empty(), EXPIRED)?;
        Ok(&self.packet)
    }
    pub(super) fn import_codex(mut self, w: &mut Worker<'_>, answer: Reply) -> Res<Self> {
        w.note(
            0,
            "Comparing the reviewed raw bytes, open ticket and released packet",
        )?;
        self.unchanged()?;
        self.released_text()?;
        let pin = answer.hash();
        let checked = Reply::inspect(&answer.raw, answer.file.clone(), answer.events)?;
        check(checked.raw == answer.raw, DRIFT)?;
        let temp;
        let file = if let Some(path) = &answer.file {
            path.as_path()
        } else {
            let mut staged = tempfile::Builder::new()
                .prefix("returned-")
                .suffix(".json")
                .tempfile_in(&self.dir)
                .map_err(|_| "Cannot stage the reviewed reply in this private session.")?;
            staged
                .write_all(answer.raw.as_bytes())
                .map_err(|_| "Could not stage the reviewed answer.")?;
            temp = staged.into_temp_path();
            temp.as_ref()
        };
        w.note(
            0,
            "Importing one untrusted answer without running its contents",
        )?;
        let result = self.codex_request("import", Some((file, &pin, answer.events)))?;
        check(
            result["file_sha256"] == pin
                && result["format"] == if answer.events { "jsonl" } else { "reply" },
            RECEIPT,
        )?;
        self.load_proposal(Some(&result))?;
        Ok(self)
    }
    pub(super) fn check_codex_proposal(
        &self,
        reply: &Value,
        changes: Vec<&str>,
        files: Files,
    ) -> Res<()> {
        self.validate_release()?;
        let r = &self.proposal;
        let usage = &r["reported_usage"];
        let usage_ok = match r["format"].as_str() {
            Some("reply") => usage.is_null(),
            Some("jsonl") => {
                let input = usage["input_tokens"].as_u64().unwrap_or(0);
                let output = usage["output_tokens"].as_u64().unwrap_or(0);
                usage.as_object().is_some_and(|m| m.len() == 5)
                    && (1..=8192).contains(&output)
                    && (1..=100000 - output).contains(&input)
                    && usage["cached_input_tokens"]
                        .as_u64()
                        .is_some_and(|v| v <= input)
                    && usage["reasoning_output_tokens"]
                        .as_u64()
                        .is_some_and(|v| v <= output)
                    && usage["event_count"]
                        .as_u64()
                        .is_some_and(|v| (4..=64).contains(&v))
            }
            _ => false,
        };
        let expected = json!({"schema":"kryzz.codex-proposal/v1","ticket":self.ticket,"status":"unverified","verified":false,
            "approved":false,"provider":"codex","model":self.scope.engine.model,"provenance":"operator_supplied","format":r["format"],
            "model_calls":0,"external_calls":null,"cost_usd":null,"reported_usage":usage,"approval_sha256":self.release["approval_sha256"],
            "file_sha256":r["file_sha256"],"answer_sha256":json_hash(reply.clone()),"candidate_sha256":json_hash(json!(files)),
            "diff_sha256":digest(&self.proposed_diff),"changes":changes});
        check(
            usage_ok
                && r == &expected
                && r["file_sha256"].as_str().is_some_and(valid_digest)
                && !self.proposed_diff.is_empty()
                && self.candidate == r["candidate_sha256"]
                && reply["ticket"] == self.ticket
                && !r["changes"].as_array().is_none_or(Vec::is_empty)
                && owner::metadata(&self.path("release.json"), 65536)? == self.release,
            RECEIPT,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Deliberately small, offline client double for two string keys in a
    // controlled TOML fixture. Never read a user's Codex configuration.
    fn simulated_route(config: &Path, args: &Value) -> Option<(String, String)> {
        let cfg = fs::read_to_string(config).ok()?;
        let mut values = BTreeMap::new();
        let mut set = |pair: &str| -> Option<()> {
            let (k, v) = pair.split_once('=')?;
            values.insert(
                k.trim().to_owned(),
                serde_json::from_str::<String>(v.trim()).ok()?,
            );
            Some(())
        };
        for line in cfg.lines().take_while(|l| !l.starts_with('[')) {
            set(line)?;
        }
        for pair in args.as_array()?.get(1..)?.chunks_exact(2) {
            if pair[0] == "-c" {
                set(pair[1].as_str()?)?;
            }
        }
        if values.contains_key("openai_base_url") || values.contains_key("chatgpt_base_url") {
            return None;
        }
        Some((
            values.get("model_provider")?.clone(),
            values.get("forced_login_method")?.clone(),
        ))
    }
    #[test]
    fn codex_per_session_provider_and_login_overrides_with_mock_custom_default() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let original="model_provider = \"alibaba\"\nforced_login_method = \"api\"\n[model_providers.alibaba]\nbase_url = \"https://gateway.invalid/v1\"\n";
        fs::write(&path, original).unwrap();
        let model = "gpt-5.4";
        let args = official_argv(model).unwrap();
        assert_eq!(
            args,
            json!([
                "codex",
                "-c",
                "model_provider=\"openai\"",
                "-c",
                "forced_login_method=\"chatgpt\"",
                "--sandbox",
                "read-only",
                "--ask-for-approval",
                "on-request",
                "--disable",
                "shell_tool",
                "--disable",
                "apps",
                "--disable",
                "hooks",
                "--disable",
                "multi_agent",
                "-c",
                "web_search=\"disabled\"",
                "--model",
                "gpt-5.4"
            ])
        );
        assert_eq!(
            simulated_route(&path, &core_argv(model)),
            Some(("alibaba".into(), "api".into()))
        );
        assert_eq!(
            simulated_route(&path, &args),
            Some(("openai".into(), "chatgpt".into()))
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        for key in ["openai_base_url", "chatgpt_base_url"] {
            let redirected = format!("{key} = \"https://proxy.invalid\"\n{original}");
            fs::write(&path, &redirected).unwrap();
            assert_eq!(simulated_route(&path, &args), None);
            assert_eq!(fs::read_to_string(&path).unwrap(), redirected);
        }
        assert!(official_argv("gpt-5 --profile alibaba").is_err());
    }
    #[test]
    fn codex_account_receipts_do_not_establish_eligibility_or_change_login() {
        let mut probe = Native {
            executable: "codex".into(),
            pin: "0".repeat(64),
            home: PathBuf::new(),
        };
        for state in [
            "login_required",
            "other_login",
            "unknown",
            "timeout",
            "untrusted",
            "unsupported",
            "unavailable",
            "chatgpt",
        ] {
            let raw = json!({"schema":"kryzz.codex-status/v1","state":state,"chatgpt":state=="chatgpt","cli_version":"1.0.1","model_calls":0,
                "automated":false,"quota_verified":false,"login_command":["codex","login"],"status_command":["codex","login","status"]});
            let status = Status::parse(probe.clone(), raw.clone()).unwrap();
            assert!(!status.label().is_empty());
            for (key, v) in [
                ("chatgpt", json!(state != "chatgpt")),
                ("quota_verified", json!(true)),
                ("automated", json!(true)),
                ("model_calls", json!(1)),
                ("cli_version", json!("bad\nvalue")),
                ("extra", json!("data")),
            ] {
                let mut changed = raw.clone();
                changed[key] = v;
                assert!(Status::parse(probe.clone(), changed).is_err());
            }
        }
        probe.pin.clear();
        assert!(Status::parse(probe, Value::Null).is_err());
    }
}
