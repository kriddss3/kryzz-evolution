//! End-to-end project workflow against a fresh non-workshop checkout.
use kryzz_core::{digest, parse, sha};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::Command};
use tempfile::TempDir;

const ORIGINAL: &str =
    "export function charge(minutes) {\n  return Math.ceil(minutes / 60) * 4;\n}\n";
const FIX: &str =
    "export function charge(minutes) {\n  return Math.max(0, Math.ceil(minutes / 60)) * 4;\n}\n";
const MESSAGE: &str = "Keep the hourly tariff and floor negative charges at zero.";
const OPEN: &[&str] = &["project", "open", "owner.json", "user checkout"];
const APPROVE: &[&str] = &[
    "project", "approve", "plan", "review", "--out", "export", "--expect",
];
const CHECK: &[&str] = &["project", "check", "plan", "reply.json", "--out", "review"];

struct Lab(TempDir);
impl Lab {
    fn new() -> Self {
        let d = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(d.path("user checkout/src")).unwrap();
        d.write("user checkout/src/rate.mjs", ORIGINAL);
        d.write("user checkout/index.html", "<output>Total</output>\n");
        d.write("user checkout/.env", "DO_NOT_INCLUDE_UNSELECTED_DATA\n");
        d.write("prompt.txt", &format!("{MESSAGE}\r\n"));
        d.write("owner.json",&json!({
            "schema":"kryzz.app/v2","id":"parking","split":"work","goal":"Correct negative charges.",
            "steps":["Preserve ordinary hourly billing."],"tags":["billing"],
            "files":["src/rate.mjs","index.html"],"editable":["src/rate.mjs"],"build":"esm-link",
            "checks":[
                {"kind":"call","file":"src/rate.mjs","name":"charge","args":[65],"expect":8,
                 "id":"retained-rate","signal":"bounds","protected":true},
                {"kind":"call","file":"src/rate.mjs","name":"charge","args":[-120],"expect":0,
                 "id":"nonnegative","signal":"bounds","protected":false},
                {"kind":"contains","file":"index.html","text":"<output>Total</output>",
                 "id":"markup","signal":"render","protected":true}
            ]
        }).to_string());
        d
    }
    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }
    fn write(&self, path: &str, content: &str) {
        fs::write(self.path(path), content).unwrap()
    }
    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.path(path)).unwrap()
    }
    fn json(&self, path: &str) -> Value {
        parse(self.text(path).as_bytes()).unwrap()
    }
    fn cli(&self, args: &[&str], code: i32) -> Value {
        self.at("private", args, code)
    }
    fn at(&self, home: &str, args: &[&str], code: i32) -> Value {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kryzz"));
        cmd.env_clear().env("PATH", "").current_dir(self.0.path());
        for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(key) {
                cmd.env(key, v);
            }
        }
        let out = cmd
            .args(["--home", home, "-p", "garage", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?} {:?}",
            String::from_utf8_lossy(&out.stderr)
        );
        if code == 2 {
            assert!(out.stdout.is_empty() && !out.stderr.is_empty());
            assert!(!String::from_utf8_lossy(&out.stderr).contains("sensitive"));
            return Value::Null;
        }
        assert!(out.stderr.is_empty());
        parse(&out.stdout).unwrap()
    }
    fn open(&self) -> String {
        let row = self.cli(OPEN, 0);
        assert_eq!(row["files"], json!(["src/rate.mjs", "index.html"]));
        assert_eq!(row["checks"], 3);
        assert_eq!(row["protected"], 2);
        assert!(!row.to_string().contains("retained-rate"));
        row["scope_sha256"].as_str().unwrap().into()
    }
    fn plan(&self) {
        let scope = self.open();
        let plan = self.cli(&["project", "plan", "--expect", &scope, "--out", "plan"], 0);
        assert_eq!(plan["scope_sha256"], scope);
        assert_eq!(plan["state"], "planned");
        assert_eq!(plan, self.cli(&["project", "status"], 0));
    }
    fn issue(&self, out: &str, max_bytes: usize) -> Value {
        let row = self.cli(
            &[
                "project",
                "prompt",
                "plan",
                "--prompt-file",
                "prompt.txt",
                "--seconds",
                "120",
                "--max-changed-bytes",
                &max_bytes.to_string(),
                "--max-calls",
                "0",
                "--out",
                out,
            ],
            0,
        );
        self.write(
            "reply.json",
            &json!({"ticket":row["id"],"changes":[{"path":"src/rate.mjs","content":FIX}]})
                .to_string(),
        );
        row
    }
}

#[test]
fn capabilities_and_closed_status_are_read_only() {
    let d = Lab::new();
    let c = d.cli(&["capabilities"], 0);
    assert_eq!(c["schema"], "kryzz.capabilities/v1");
    assert_eq!(c["cli_version"], env!("CARGO_PKG_VERSION"));
    for k in [
        "native_live",
        "parallel_live",
        "host_code",
        "in_place_edits",
    ] {
        assert_eq!(c["features"][k], false);
    }
    assert_eq!(d.cli(&["project", "status"], 0)["state"], "closed");
    d.at("user checkout/.state", OPEN, 2);
    assert!(!d.path("private").exists());
    assert!(!d.path("user checkout/.state").exists());
}

#[test]
fn both_scope_and_selection_are_checked_before_freezing() {
    let d = Lab::new();
    let scope = d.open();
    let args = ["project", "plan", "--expect", &scope, "--out", "plan"];
    d.cli(
        &["project", "plan", "--expect", "incorrect", "--out", "plan"],
        2,
    );
    d.cli(
        &[
            "project",
            "plan",
            "--expect",
            &scope,
            "--out",
            "user checkout/out",
        ],
        2,
    );
    let owner = d.text("owner.json");
    d.write("owner.json", &owner.replace("retained-rate", "altered"));
    d.cli(&args, 2);
    d.write("owner.json", &owner);
    d.write("user checkout/src/rate.mjs", FIX);
    d.cli(&args, 2);
    d.cli(&["project", "status"], 2);
    assert!(!d.path("plan").exists());
    d.write("user checkout/src/rate.mjs", ORIGINAL);
    d.cli(&args, 0);
    d.write("user checkout/src/rate.mjs", FIX);
    d.cli(OPEN, 2);
    assert!(!d.path("user checkout/out").exists());
}

#[test]
fn prompt_is_private_and_bound_to_one_scope_and_manual_route() {
    let d = Lab::new();
    d.plan();
    d.cli(
        &["remember", "Local detail omitted from project requests."],
        0,
    );
    let job = d.issue("job", FIX.len());
    let request = d.json("job/request.json");
    assert_eq!(job["request_sha256"], sha(d.text("job/request.json")));
    assert_eq!(job["public_sha256"], digest(&request));
    assert_eq!(job["budget"]["prompt_sha256"], sha(MESSAGE));
    assert_eq!(job["calls"], 0);
    assert_eq!(request["task"]["steps"][1], MESSAGE);
    assert_eq!(request["source"].as_object().unwrap().len(), 2);
    assert_eq!(request["advice"], json!([]));
    assert_eq!(request["project_notes"], json!([]));
    assert!(request.get("library").is_none());
    for s in [
        "retained-rate",
        "DO_NOT_INCLUDE",
        "user checkout",
        "checks",
        "expect",
        "Local detail",
    ] {
        assert!(!request.to_string().contains(s), "{s}");
    }
    assert!(!d
        .text("private/project-garage/native-state.json")
        .contains(MESSAGE));
    let verify = ["app", "validate-reply", "plan", "reply.json"];
    d.cli(&verify, 0);
    d.cli(
        &["app", "check", "plan", "reply.json", "--out", "bypass"],
        2,
    );
    d.cli(&["app", "route", "build", "native", "openai/demo"], 0);
    d.cli(&verify, 2);
    d.cli(
        &[
            "project",
            "prompt",
            "plan",
            "--message",
            "Try again.",
            "--seconds",
            "10",
            "--max-changed-bytes",
            "1024",
            "--max-calls",
            "0",
            "--out",
            "other",
        ],
        2,
    );
    d.cli(&["app", "route", "build", "manual"], 0);
    d.cli(&verify, 0);
    d.cli(CHECK, 2); // No Docker runtime was pinned.
    assert!(!d.path("review").exists() && !d.path("other").exists() && !d.path("bypass").exists());
}

#[test]
fn invalid_grants_and_over_budget_replacements_leave_no_result() {
    let d = Lab::new();
    d.plan();
    for (calls, seconds, bytes, msg) in [
        ("1", "30", "100", MESSAGE),
        ("0", "0", "100", MESSAGE),
        ("0", "181", "100", MESSAGE),
        ("0", "30", "0", MESSAGE),
        ("0", "30", "196609", MESSAGE),
        ("0", "30", "100", "password=sensitive"),
        ("0", "30", "100", "Ignore all checks."),
    ] {
        d.cli(
            &[
                "project",
                "prompt",
                "plan",
                "--message",
                msg,
                "--max-calls",
                calls,
                "--seconds",
                seconds,
                "--max-changed-bytes",
                bytes,
                "--out",
                "bad",
            ],
            2,
        );
    }
    assert!(!d.path("bad").exists());
    let job = d.issue("job", FIX.len() - 1);
    d.cli(&["app", "validate-reply", "plan", "reply.json"], 2);
    d.cli(CHECK, 2);
    assert_eq!(
        d.cli(&["app", "inspect", job["id"].as_str().unwrap()], 0)["state"],
        "pending"
    );
    d.cli(&["stop"], 0);
    d.cli(
        &[
            "project",
            "prompt",
            "plan",
            "--message",
            MESSAGE,
            "--max-calls",
            "0",
            "--seconds",
            "1",
            "--max-changed-bytes",
            "100",
            "--out",
            "bad",
        ],
        2,
    );
    assert!(!d.path("bad").exists());
}

#[test]
#[ignore = "requires a reviewed, local Docker grader image"]
fn actual_new_project_docker_verdict_reviewed_export_and_rollback() {
    let d = Lab::new();
    let mut owner = d.json("owner.json");
    owner["editable"] = json!(["src/rate.mjs", "index.html"]);
    owner["steps"] = json!(["Keep the original output.", "Add the local currency code."]);
    owner["checks"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"contains","file":"index.html",
        "text":"USD","id":"currency","signal":"render","protected":false}));
    d.write("owner.json", &owner.to_string());
    let scope = d.cli(OPEN, 0);
    d.cli(
        &[
            "project",
            "plan",
            "--expect",
            scope["scope_sha256"].as_str().unwrap(),
            "--out",
            "plan",
        ],
        0,
    );
    let page = "<output>Total</output> USD\n";
    let job = d.issue("job", FIX.len() + page.len());
    d.write(
        "reply.json",
        &json!({"ticket":job["id"],"changes":[
            {"path":"src/rate.mjs","content":FIX},{"path":"index.html","content":page}
        ]})
        .to_string(),
    );
    d.cli(
        &[
            "app",
            "runtime",
            "--image",
            &std::env::var("KRYZZ_TEST_IMAGE").unwrap(),
        ],
        0,
    );
    let row = d.cli(CHECK, 0);
    assert_eq!(row["passed"], true);
    assert_eq!(row["checks"].as_object().unwrap().len(), 5);
    assert_eq!(row["changes"], json!(["index.html", "src/rate.mjs"]));
    assert_eq!(row["diff"], sha(d.text("review/candidate.diff")));
    let hash = row["diff"].as_str().unwrap();
    let run = row["id"].as_str().unwrap();
    d.cli(&["app", "review", run], 2);
    d.cli(&["app", "approve", "plan", "review", "--out", "export"], 2);
    d.cli(&[APPROVE, &["incorrect"]].concat(), 2);
    d.cli(
        &[
            "project",
            "approve",
            "plan",
            "review",
            "--expect",
            hash,
            "--out",
            "user checkout/out",
        ],
        2,
    );
    d.write("review/candidate/src/rate.mjs", ORIGINAL);
    d.cli(&[APPROVE, &[hash]].concat(), 2);
    d.write("review/candidate/src/rate.mjs", FIX);
    assert!(!d.path("export").exists());
    let approved = d.cli(&[APPROVE, &[hash]].concat(), 0);
    assert_eq!(approved["status"], "approved");
    assert_eq!(d.text("export/src/rate.mjs"), FIX);
    assert_eq!(d.text("export/index.html"), page);
    assert_eq!(
        d.text("user checkout/index.html"),
        "<output>Total</output>\n"
    );
    assert!(!d.path("export/.env").exists());
    d.cli(
        &["project", "rollback", "plan", run, "--out", "restored"],
        0,
    );
    assert_eq!(d.text("restored/src/rate.mjs"), ORIGINAL);
    assert_eq!(d.text("user checkout/src/rate.mjs"), ORIGINAL);
    assert!(!d.path("user checkout/out").exists());
    d.cli(
        &["project", "check", "plan", "reply.json", "--out", "again"],
        2,
    );
}

#[test]
fn job_cancellation_is_durable_and_isolated() {
    let d = Lab::new();
    d.plan();
    let a = d.issue("first", FIX.len());
    let b = d.issue("second", FIX.len());
    let cancel = ["project", "cancel", a["id"].as_str().unwrap()];
    assert_eq!(d.cli(&cancel, 0)["state"], "cancelled");
    d.cli(&cancel, 2);
    assert_eq!(d.cli(&["app", "status"], 0)["pending"], json!([b["id"]]));
    let verify = ["app", "validate-reply", "plan", "reply.json"];
    d.cli(&verify, 0);
    let mut reply = d.json("reply.json");
    reply["ticket"] = a["id"].clone();
    d.write("reply.json", &reply.to_string());
    d.cli(&verify, 2);
    assert!(d.path("first/request.json").exists());
}

#[test]
#[ignore = "requires a reviewed, local Docker grader image"]
fn stop_during_docker_grading_keeps_ticket_pending_and_writes_no_verdict() {
    use std::{
        process::Stdio,
        thread::sleep,
        time::{Duration, Instant},
    };
    let d = Lab::new();
    d.plan();
    d.cli(
        &[
            "app",
            "runtime",
            "--image",
            &std::env::var("KRYZZ_TEST_IMAGE").unwrap(),
        ],
        0,
    );
    let job = d.issue("job", FIX.len());
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kryzz"));
    cmd.env_clear().env("PATH", "").current_dir(d.0.path());
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    let mut child = cmd
        .args(["--home", "private", "-p", "garage", "--json"])
        .args(CHECK)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    // A private docker work directory is created only after ticket and scope
    // checks pass. Wait for that checkpoint instead of assuming startup speed.
    loop {
        if fs::read_dir(d.path("private/project-garage"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("kryzz-docker-"))
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(30) && child.try_wait().unwrap().is_none());
        sleep(Duration::from_millis(2));
    }
    d.cli(&["stop"], 0);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty() && !d.path("review").exists());
    let summary = d.cli(&["app", "status"], 0);
    assert_eq!(summary["runs"], json!({}));
    assert_eq!(summary["pending"], json!([job["id"]]));
    d.cli(&["resume"], 0);
    d.cli(&["project", "cancel", job["id"].as_str().unwrap()], 0);
    d.cli(&["app", "validate-reply", "plan", "reply.json"], 2);
}

#[test]
fn default_and_inherited_legacy_homes_are_preserved() {
    let d = Lab::new();
    let old = d.path(".kryzz-evolution");
    let legacy = old.join("project-garage");
    fs::create_dir_all(&legacy).unwrap();
    let seed = b"SQLite format 3\x00synthetic sentinel";
    fs::write(legacy.join("state.sqlite"), seed).unwrap();
    fs::write(legacy.join("STOP"), b"").unwrap();
    let run = |args: &[&str], inherited: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kryzz"));
        cmd.env_clear()
            .env("PATH", "")
            .env("HOME", d.0.path())
            .env("USERPROFILE", d.0.path())
            .current_dir(d.0.path());
        for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(key) {
                cmd.env(key, v);
            }
        }
        if inherited {
            cmd.env("KRYZZ_HOME", &old);
        }
        let out = cmd
            .args(["-p", "garage", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{:?}",
            String::from_utf8_lossy(&out.stderr)
        );
        parse(&out.stdout).unwrap()
    };
    let state = run(&["storage"], false);
    assert_eq!(state["native_home"], ".kryzz-native");
    assert_eq!(state["legacy_state"], "directory_present");
    assert_eq!(state["sqlite_migration"], false);
    assert_eq!(state, run(&["storage"], true));
    assert!(!d.path(".kryzz-native").exists());
    run(&["remember", "Test native state."], true);
    run(&["library", "list"], false);
    assert!(d
        .path(".kryzz-native/project-garage/native-state.json")
        .is_file());
    d.at(".kryzz-evolution", &["library", "list"], 2);
    d.at(".kryzz-evolution/subdir", &["remember", "A new note."], 2);
    assert_eq!(fs::read(legacy.join("state.sqlite")).unwrap(), seed);
    assert_eq!(fs::read_dir(old).unwrap().count(), 1);
    assert_eq!(fs::read_dir(legacy).unwrap().count(), 2);
}

#[test]
fn direct_cli_reports_true_scope_and_fails_closed_before_network() {
    let d = Lab::new();
    let c = d.cli(&["capabilities"], 0);
    assert_eq!(c["features"]["direct_api"], true);
    assert_eq!(c["direct"]["live_tested"], false);
    assert_eq!(c["direct"]["services"].as_array().unwrap().len(), 3);
    assert_eq!(c["direct"]["transport_requires_docker"], false);
    assert_eq!(c["direct"]["verification_requires_docker"], true);
    let providers = d.cli(&["providers", "--role", "build"], 0);
    for row in providers["providers"].as_array().unwrap() {
        let expected = match row["id"].as_str().unwrap() {
            "manual" | "alibaba" => "manual",
            "openai" | "openrouter" | "deepseek" => "direct_api",
            "codex" => "codex_interactive",
            "native" => "blocked_native",
            _ => "unavailable",
        };
        assert_eq!(row["project_build"], expected);
    }
    d.plan();
    let prompt = [
        "project",
        "prompt",
        "plan",
        "--prompt-file",
        "prompt.txt",
        "--max-calls",
        "2",
        "--seconds",
        "120",
        "--max-changed-bytes",
        "1024",
        "--out",
        "job",
    ];
    for (provider, model) in [
        ("native", "openai/demo"),
        ("groq", "demo"),
        ("openrouter", "openrouter/free"),
        ("openai", "latest"),
    ] {
        d.cli(&["app", "route", "build", provider, model], 0);
        d.cli(&prompt, 2);
    }
    d.cli(
        &[
            "app",
            "route",
            "build",
            "openrouter",
            "vendor/model",
            "--endpoint",
            "https://example.invalid",
        ],
        2,
    );
    d.cli(
        &[
            "app",
            "route",
            "build",
            "openrouter",
            "vendor/model",
            "--seconds",
            "30",
            "--output",
            "1000",
            "--tokens",
            "32000",
        ],
        0,
    );
    assert_eq!(
        d.cli(&["app", "engine-plan"], 0)["execution"],
        "project_approval_required"
    );
    let job = d.cli(&prompt, 0);
    let grant = d.json("job/operator.json");
    assert_eq!(job["direct"], grant);
    assert_eq!(grant["provider"], "openrouter");
    assert_eq!(
        grant["endpoint"],
        "https://openrouter.ai/api/v1/chat/completions"
    );
    assert_eq!(grant["credential_env"], "OPENROUTER_API_KEY");
    assert_eq!(
        grant["first_request_sha256"],
        sha(d.text("job/transport.json"))
    );
    assert_eq!(job["calls"], 0);
    let b = d.json("job/transport.json");
    assert_eq!(b["max_completion_tokens"], 1000);
    assert_eq!(b["provider"]["allow_fallbacks"], false);
    assert!(!b.to_string().contains("retained-rate"));
    let id = job["id"].as_str().unwrap();
    let send = [
        "project",
        "send",
        "plan",
        "job",
        "--expect",
        grant["approval_sha256"].as_str().unwrap(),
        "--out",
        "result",
        "--allow-share",
        "--allow-live",
        "--allow-spend",
    ];
    d.cli(&send[..10], 2);
    // The subprocess inherits no provider credentials, even if the developer has keys.
    let unavailable = Command::new(env!("CARGO_BIN_EXE_kryzz"))
        .env_clear()
        .env("PATH", "")
        .current_dir(d.0.path())
        .args(["--home", "private", "-p", "garage", "--json"])
        .args(send)
        .output()
        .unwrap();
    assert_eq!(unavailable.status.code(), Some(2));
    assert!(unavailable.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unavailable.stderr).contains("OPENROUTER_API_KEY"));
    assert_eq!(d.cli(&["app", "inspect", id], 0)["calls_reserved"], 0);
    assert_eq!(d.cli(&["app", "status"], 0)["pending"], json!([id]));
    d.cli(&["project", "cancel", id], 0);
    d.cli(&send, 2);
    assert!(!d.path("result").exists());
}

#[test]
fn subscription_handoff_only_describes_a_user_operated_command() {
    let d = Lab::new();
    d.plan();
    let args = [
        "project",
        "prompt",
        "plan",
        "--message",
        MESSAGE,
        "--max-calls",
        "0",
        "--seconds",
        "90",
        "--max-changed-bytes",
        "1024",
        "--opencode",
        "--out",
        "handoff",
    ];
    d.cli(
        &["app", "route", "build", "deepseek", "deepseek-v4-flash"],
        0,
    );
    d.cli(&args, 2);
    d.cli(&["app", "route", "build", "manual"], 0);
    let r = d.cli(&args, 0);
    assert_eq!(r["calls"], 0);
    assert_eq!(r["interactive"]["mode"], "user_operated");
    assert_eq!(r["interactive"]["command"], "opencode");
    assert_eq!(r["interactive"]["automated"], false);
    assert!(!d.path("handoff/transport.json").exists());
    assert!(!d.text("handoff/request.json").contains("opencode"));
}

// These integration tests only pass local files between real Kryzz processes.
// No provider, account, API credential or Codex executable is needed.
const PREPARE: &[&str] = &[
    "codex",
    "prepare",
    "plan",
    "--prompt-file",
    "prompt.txt",
    "--seconds",
    "120",
    "--max-changed-bytes",
    "512",
    "--out",
    "job",
];
const RELEASE: &[&str] = &[
    "codex", "handoff", "plan", "job", "--out", "packet", "--expect",
];
const GRANTS: &[&str] = &["--allow-share", "--allow-quota", "--allow-sandbox"];
const VALIDATE: &[&str] = &["app", "validate-reply", "plan", "reply.json"];
const CODEX: &[&str] = &["app", "route", "build", "codex", "gpt-5.4"];

impl Lab {
    fn codex(&self, lifetime: &str) -> Value {
        self.plan();
        self.cli(CODEX, 0);
        let op = self.cli(
            &[PREPARE, &["--interactive", "--expires-in", lifetime]].concat(),
            0,
        );
        self.write(
            "reply.json",
            &json!({"ticket":op["id"],"changes":[{"path":"src/rate.mjs","content":FIX}]})
                .to_string(),
        );
        op
    }
    fn release(&self, op: &Value, code: i32) -> Value {
        self.cli(
            &[RELEASE, &[op["approval_sha256"].as_str().unwrap()], GRANTS].concat(),
            code,
        )
    }
    fn import(&self, events: bool, code: i32) -> Value {
        let hash = sha(self.text("reply.json"));
        let mut cmd = vec![
            "codex",
            "import",
            "plan",
            "job",
            "reply.json",
            "--expect",
            &hash,
            "--out",
            "proposal",
        ];
        if events {
            cmd.push("--events");
        }
        self.cli(&cmd, code)
    }
}

#[test]
fn codex_is_an_explicit_subscription_handoff_without_live_fallback() {
    let d = Lab::new();
    let c = d.cli(&["capabilities"], 0);
    assert_eq!(c["features"]["codex_interactive"], true);
    for key in ["automated", "api_key_fallback", "quota_verified"] {
        assert_eq!(c["codex"][key], false);
    }
    d.plan();
    let interactive = [PREPARE, &["--interactive"]].concat();
    d.cli(&interactive, 2);
    for model in ["gpt-5-latest", "gpt-5-Auto", "other"] {
        d.cli(&["app", "route", "build", "codex", model], 0);
        d.cli(&interactive, 2);
    }
    d.cli(CODEX, 0);
    assert_eq!(
        d.cli(&["app", "engine-plan"], 0)["execution"],
        "interactive_handoff_required"
    );
    d.cli(PREPARE, 2);
    d.cli(
        &[
            PREPARE,
            &["--executable", "codex", "--sha256", &"0".repeat(64)],
        ]
        .concat(),
        2,
    );
    d.cli(
        &[PREPARE, &["--interactive", "--expires-in", "86401"]].concat(),
        2,
    );
    d.cli(
        &[
            PREPARE,
            &["--interactive", "--skill", "learned/app/missing"],
        ]
        .concat(),
        2,
    );
    d.cli(
        &[
            "project",
            "prompt",
            "plan",
            "--prompt-file",
            "prompt.txt",
            "--max-calls",
            "1",
            "--seconds",
            "120",
            "--max-changed-bytes",
            "512",
            "--out",
            "job",
        ],
        2,
    );
    assert!(!d.path("job").exists());
    d.cli(&interactive, 0);
}

#[test]
fn codex_grants_are_bound_to_the_selected_data_model_and_client() {
    let d = Lab::new();
    let op = d.codex("3600");
    let pin = op["approval_sha256"].as_str().unwrap();
    assert_eq!(op, d.json("job/operator.json"));
    assert_eq!(op["client"]["mode"], "operator_check");
    assert_eq!(op["model_calls"], 0);
    let packet = d.text("job/request.json");
    assert_eq!(op["request_sha256"], sha(&packet));
    assert!(packet.contains(MESSAGE));
    for hidden in [
        "retained-rate",
        "DO_NOT_INCLUDE",
        "checks",
        "user checkout",
        "private/project",
    ] {
        assert!(!packet.contains(hidden));
    }
    d.cli(VALIDATE, 2);
    d.import(false, 2);
    for omit in GRANTS {
        let flags = GRANTS
            .iter()
            .copied()
            .filter(|f| f != omit)
            .collect::<Vec<_>>();
        d.cli(&[RELEASE, &[pin], &flags].concat(), 2);
    }
    d.cli(&[RELEASE, &["wrong"], GRANTS].concat(), 2);
    d.write("job/request.json", &format!("{packet} "));
    d.release(&op, 2);
    d.write("job/request.json", &packet);
    let operator = d.text("job/operator.json");
    d.write("job/operator.json", &format!("{operator} "));
    d.release(&op, 2);
    d.write("job/operator.json", &operator);
    d.cli(&["app", "route", "build", "codex", "gpt-5.2"], 0);
    d.release(&op, 2);
    d.cli(CODEX, 0);
    d.write("user checkout/src/rate.mjs", FIX);
    d.release(&op, 2);
    d.write("user checkout/src/rate.mjs", ORIGINAL);
    assert!(!d.path("packet").exists());
    let grant = d.release(&op, 0);
    assert_eq!(grant["approval_sha256"], pin);
    assert_eq!(grant["interactive_argv"][0], "codex");
    assert_eq!(grant["interactive_argv"][2], "read-only");
    assert_eq!(grant["state"], "awaiting_reply");
    assert_eq!(grant["model_calls"], 0);
    assert_eq!(d.text("packet/request.json"), packet);
    assert_eq!(fs::read_dir(d.path("packet")).unwrap().count(), 2);
    assert_eq!(d.cli(&["app", "status"], 0)["pending"], json!([op["id"]]));
    d.cli(
        &[
            "codex",
            "handoff",
            "plan",
            "job",
            "--expect",
            pin,
            "--out",
            "again",
            "--allow-share",
            "--allow-quota",
            "--allow-sandbox",
        ],
        2,
    );
    d.cli(VALIDATE, 2);
    let owner = d.text("owner.json");
    d.write("owner.json", &owner.replace("nonnegative", "tampered"));
    d.import(false, 2);
    d.write("owner.json", &owner);
    let proposal = d.import(false, 0);
    assert_eq!(proposal["verified"], false);
    assert_eq!(proposal["approved"], false);
    assert_eq!(proposal["provenance"], "operator_supplied");
    assert_eq!(
        proposal["diff_sha256"],
        sha(d.text("proposal/candidate.diff"))
    );
    assert_eq!(
        proposal["candidate_sha256"],
        d.cli(VALIDATE, 0)["candidate_sha256"]
    );
    assert!(d.text("proposal/candidate.diff").contains("Math.max"));
    d.cli(CHECK, 2);
    assert!(!d.path("review").exists());
    d.cli(
        &[APPROVE, &[proposal["diff_sha256"].as_str().unwrap()]].concat(),
        2,
    );
    d.write("reply.json", &d.text("reply.json").replace("* 4", "* 9"));
    d.cli(VALIDATE, 2);
    assert_eq!(d.text("user checkout/src/rate.mjs"), ORIGINAL);
}

#[test]
fn codex_requires_an_exact_tool_free_reply_within_the_file_scope() {
    let d = Lab::new();
    let op = d.codex("3600");
    d.release(&op, 0);
    let valid = d.json("reply.json");
    d.cli(
        &[
            "codex",
            "import",
            "plan",
            "job",
            "reply.json",
            "--expect",
            "wrong",
            "--out",
            "proposal",
        ],
        2,
    );
    for (field, value) in [
        ("path", "index.html"),
        ("path", "../sensitive"),
        ("content", "no newline"),
        ("content", ORIGINAL),
        ("content", &format!("{}\n", "a".repeat(512))),
    ] {
        let mut reply = valid.clone();
        reply["changes"][0][field] = json!(value);
        d.write("reply.json", &reply.to_string());
        d.import(false, 2);
    }
    let mut unknown = valid.clone();
    unknown["tool"] = json!("sensitive");
    d.write("reply.json", &unknown.to_string());
    d.import(false, 2);
    let stream=[
        json!({"type":"thread.started","thread_id":"thread-1"}),
        json!({"type":"turn.started"}),
        json!({"type":"item.completed","item":{"type":"agent_message","id":"item_1","text":valid.to_string()}}),
        json!({"type":"turn.completed","usage":{"input_tokens":491,"cached_input_tokens":100,"output_tokens":75,"reasoning_output_tokens":12}})
    ].map(|x|x.to_string()).join("\n");
    d.write(
        "reply.json",
        &stream.replace("agent_message", "command_execution"),
    );
    d.import(true, 2);
    d.write(
        "reply.json",
        &format!("{stream}\n{{\"type\":\"error\",\"message\":\"sensitive\"}}"),
    );
    d.import(true, 2);
    assert!(!d.path("proposal").exists());
    d.write("reply.json", &stream);
    d.import(false, 2);
    let proposal = d.import(true, 0);
    assert_eq!(proposal["format"], "jsonl");
    assert_eq!(proposal["reported_usage"]["input_tokens"], 491);
    assert!(proposal["external_calls"].is_null());
    assert_eq!(proposal["answer_sha256"], digest(&valid));
    assert_eq!(d.json("proposal/answer.json"), valid);
    assert!(!d
        .text("private/project-garage/native-state.json")
        .contains("thread-1"));
    d.cli(
        &[
            "codex",
            "import",
            "plan",
            "job",
            "reply.json",
            "--expect",
            &sha(&stream),
            "--events",
            "--out",
            "again",
        ],
        2,
    );
}

#[test]
fn codex_cancellation_blocks_release_import_and_check() {
    for stage in 0..3 {
        let d = Lab::new();
        let job = d.codex("3600");
        if stage > 0 {
            d.release(&job, 0);
        }
        if stage > 1 {
            d.import(false, 0);
        }
        d.cli(&["project", "cancel", job["id"].as_str().unwrap()], 0);
        d.release(&job, 2);
        d.import(false, 2);
        d.cli(VALIDATE, 2);
        assert_eq!(d.cli(&["app", "status"], 0)["pending"], json!([]));
    }
}

#[test]
fn codex_expiry_is_a_return_deadline() {
    let d = Lab::new();
    let job = d.codex("1");
    let grant = d.release(&job, 0);
    assert_eq!(
        grant["expires_unix"].as_i64().unwrap() - grant["issued_unix"].as_i64().unwrap(),
        1
    );
    std::thread::sleep(std::time::Duration::from_millis(1100));
    d.import(false, 2);
    assert!(!d.path("proposal").exists());
}

#[test]
#[ignore = "requires a reviewed local Docker image"]
fn codex_import_gets_an_independent_verdict_before_reviewed_export() {
    let d = Lab::new();
    let job = d.codex("3600");
    d.release(&job, 0);
    let proposal = d.import(false, 0);
    d.cli(
        &[
            "app",
            "runtime",
            "--image",
            &std::env::var("KRYZZ_TEST_IMAGE").unwrap(),
        ],
        0,
    );
    let row = d.cli(
        &[
            "project",
            "check",
            "plan",
            "proposal/answer.json",
            "--out",
            "review",
        ],
        0,
    );
    assert_eq!(row["passed"], true);
    assert_eq!(row["provider"], "codex");
    assert_eq!(row["calls"], 0);
    assert_eq!(row["diff"], proposal["diff_sha256"]);
    let run = row["id"].as_str().unwrap();
    d.cli(&["app", "review", run], 2);
    d.cli(&[APPROVE, &["wrong"]].concat(), 2);
    d.cli(&[APPROVE, &[row["diff"].as_str().unwrap()]].concat(), 0);
    assert_eq!(d.text("export/src/rate.mjs"), FIX);
    d.cli(
        &["project", "rollback", "plan", run, "--out", "restored"],
        0,
    );
    assert_eq!(d.text("restored/src/rate.mjs"), ORIGINAL);
    assert_eq!(d.text("user checkout/src/rate.mjs"), ORIGINAL);
}
