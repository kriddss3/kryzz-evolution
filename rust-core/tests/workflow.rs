//! Public synthetic workshop variations, adapted from the v0.4 app tests.
//! Docker cases are opt-in and never pull an image or call a model.
use kryzz_core::{digest, dump, parse, Project};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/workshop");

fn read(path: impl AsRef<Path>) -> Value {
    parse(&fs::read(path).unwrap()).unwrap()
}
fn example(name: &str) -> Value {
    read(Path::new(FIXTURE).join(name))
}

struct Lab(TempDir);
impl Lab {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn path(&self, s: &str) -> PathBuf {
        self.0.path().join(s)
    }
    fn project(&self) -> Project {
        Project::open(&self.path("home"), "lab").unwrap()
    }
    fn cli(&self, args: &[&str], expected: i32) -> Value {
        let mut c = Command::new(env!("CARGO_BIN_EXE_kryzz"));
        c.env_clear()
            .env("PATH", self.path("no-programs"))
            .current_dir(self.0.path())
            .args(["--home", "home", "-p", "lab", "--json"])
            .args(args);
        for k in ["SystemRoot", "WINDIR", "TMP", "TEMP"] {
            if let Some(v) = std::env::var_os(k) {
                c.env(k, v);
            }
        }
        let o = c.output().unwrap();
        assert_eq!(
            o.status.code(),
            Some(expected),
            "{args:?} {}",
            String::from_utf8_lossy(&o.stderr)
        );
        if expected == 2 {
            assert!(!o.stderr.is_empty() && o.stdout.is_empty());
            return Value::Null;
        }
        assert!(o.stderr.is_empty());
        parse(&o.stdout).unwrap()
    }
    fn app(&self, args: &[&str], expected: i32) -> Value {
        self.cli(&[&["app"][..], args].concat(), expected)
    }
    fn pin(&self) {
        let tag = std::env::var("KRYZZ_TEST_IMAGE").expect("Supply a trusted local Docker image");
        self.app(&["runtime", "--image", &tag], 0);
    }
    fn freeze(&self) {
        self.app(
            &[
                "plan",
                &format!("{FIXTURE}/owner.json"),
                &format!("{FIXTURE}/source"),
                "--out",
                "work",
            ],
            0,
        );
    }
    fn handoff(&self) {
        self.freeze();
        let ticket = self.app(&["handoff", "work", "--out", "jobs"], 0);
        fs::write(
            self.path("answer.json"),
            dump(&json!({"ticket":ticket["id"],"changes":example("broken.json")})),
        )
        .unwrap();
    }
    fn blind(&self) {
        for (split, n) in [("validation", 13), ("holdout", 17)] {
            let mut m = example("owner.json");
            m["id"] = json!(format!("{split}-demo"));
            m["split"] = json!(split);
            m["goal"] = json!(format!("Correct counts for exercise {n}."));
            m["checks"] = json!([
                {"id":"cap","kind":"call","signal":"bounds","file":"count.js","name":"seats","args":[(n+19).to_string(),n],"expect":n,"protected":false},
                {"id":"existing","kind":"call","signal":"bounds","file":"count.js","name":"seats","args":["2",n],"expect":2,"protected":true}
            ]);
            let src = format!("src-{split}");
            let dir = self.path(&src);
            fs::create_dir(&dir).unwrap();
            for key in m["files"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                let mut text =
                    fs::read_to_string(Path::new(FIXTURE).join("source").join(key)).unwrap();
                if key == "ui.js" {
                    text += &format!("// exercise {n}\n");
                }
                fs::write(dir.join(key), text).unwrap();
            }
            let manifest = format!("{split}.json");
            fs::write(self.path(&manifest), dump(&m)).unwrap();
            self.app(&["plan", &manifest, &src, "--out", split], 0);
        }
    }
    fn packet_set(&self, proposal: &str) -> String {
        self.blind();
        let args = ["pair", proposal, "validation", "holdout", "--out", "blind"];
        let result = self.app(&args, 0);
        self.app(
            &["pair", proposal, "validation", "holdout", "--out", "more"],
            2,
        );
        assert!(!self.path("more").exists());
        fs::create_dir(self.path("answers")).unwrap();
        assert_eq!(result["packets"].as_array().unwrap().len(), 4);
        for item in result["packets"].as_array().unwrap() {
            let filename = format!("{}.json", item.as_str().unwrap());
            let packet = read(self.path("blind").join(&filename));
            assert_eq!(packet["ticket"], *item);
            for private in [
                "holdout",
                "validation",
                "checks",
                "protected",
                "expect",
                "candidate",
                "baseline",
            ] {
                assert!(!dump(&packet).contains(private));
            }
            let changes = if packet["advice"] == json!([]) {
                "broken.json"
            } else {
                "fixed.json"
            };
            fs::write(
                self.path("answers").join(&filename),
                dump(&json!({"ticket":item,"changes":example(changes)})),
            )
            .unwrap();
        }
        result["id"].as_str().unwrap().to_owned()
    }
}
const CYCLE: [&str; 8] = [
    "cycle",
    "work",
    "--out",
    "session",
    "--answer",
    "answer.json",
    "--max-calls",
    "0",
];

#[test]
fn native_budget_is_typed_and_no_engine_is_authorized() {
    let d = Lab::new();
    d.cli(
        &[
            "research",
            "images",
            "--objective",
            "public",
            "--query",
            "maps",
            "--dry-run",
        ],
        2,
    );
    d.app(&["native-runtime", "--image", "some-image"], 2);
    d.app(&["native-demo", "missing", "--out", "prohibited"], 2);
    assert!(!d.path("home").exists());
    d.app(&["route", "critic", "native", "groq/demo"], 2);
    d.app(&["route", "build", "native", "unknown/demo"], 2);
    d.app(&["route", "build", "native", "deepseek/demo"], 0);
    d.app(&["route", "reviewer", "local", "demo"], 0);
    d.app(&["engine-plan", "--max-calls", "8"], 2);
    d.app(&["engine-plan", "--steps", "1"], 2);
    d.app(&["engine-plan", "--steps", "8", "--max-calls", "8"], 2);
    let plan = d.app(&["engine-plan", "--steps", "8", "--max-calls", "9"], 0);
    assert_eq!(plan["execution"], "blocked");
    assert_eq!(plan["reserved_calls"], 9);
    assert_eq!(plan["invocations"][0]["engine"], "native_opencode");
    assert_eq!(d.cli(&["providers", "--via", "native"], 0)["count"], 3);
    assert_eq!(
        d.cli(&["providers", "--via", "native", "--role", "critic"], 0)["count"],
        0
    );
    d.app(
        &[
            "cycle",
            "nowhere",
            "--out",
            "prohibited",
            "--allow-native",
            "--steps",
            "8",
            "--max-calls",
            "10",
            "--allow-live",
            "--allow-spend",
        ],
        2,
    );
    assert!(!d.path("prohibited").exists());
    d.app(&["events"], 2);
}

#[test]
fn partial_swapped_and_extra_answers_fail_before_scoring() {
    let d = Lab::new();
    let pair = d.packet_set("sample");
    let score = ["score", &pair, "validation", "holdout", "answers"];
    let file = fs::read_dir(d.path("answers"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let old = read(&file);
    fs::remove_file(&file).unwrap();
    d.app(&score, 2);
    fs::write(
        &file,
        dump(&json!({"ticket":"other","changes":old["changes"]})),
    )
    .unwrap();
    d.app(&score, 2);
    fs::write(&file, dump(&old)).unwrap();
    fs::write(d.path("answers/extra.json"), "{}").unwrap();
    d.app(&score, 2);
    fs::remove_file(d.path("answers/extra.json")).unwrap();
    d.app(&score, 2); // no bound runtime
    assert_eq!(d.app(&["inspect", &pair], 0)["state"], "awaiting");
    d.app(&["promote", "sample"], 2);
    d.app(&["revert", "quantity"], 2);
}

#[test]
fn absent_runtime_leaves_manual_handoff_pending() {
    let d = Lab::new();
    d.handoff();
    d.app(&CYCLE, 2);
    assert!(!d.path("session").exists());
    assert_eq!(
        d.app(&["status"], 0)["pending"].as_array().unwrap().len(),
        1
    );
    d.app(&["events", "--after", "-1"], 2);
}

#[test]
fn event_feed_refuses_extra_data_even_in_a_checksummed_ledger() {
    let d = Lab::new();
    let mut p = d.project();
    let routes = kryzz_core::providers::routes(&p).unwrap();
    p.data["apps"]["cycles"]["cycle-test"] = json!({"id":"cycle-test","routes":routes,
        "call_cap":0,"state":"checking","attempts":0,"fixture":false,
        "events":[{"seq":1,"at":kryzz_core::now(),"kind":"stage","stage":"checking",
        "agent":"checking","parent_id":null,"raw_prompt":"private"}]});
    p.save("cycle-checking", "cycle-test").unwrap();
    d.app(&["events"], 2);
    d.app(&["events", "cycle-test", "--after", "64"], 2);
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted, local Docker daemon"]
fn docker_cycle_events_paired_gate_explicit_promotion_and_revert() {
    let d = Lab::new();
    d.pin();
    d.handoff();
    let cycle = d.app(&CYCLE, 1);
    assert_eq!(cycle["state"], "complete");
    assert_eq!(cycle["attempts"], 0);
    assert_eq!(cycle["passed"], false);
    let cycle_id = cycle["id"].as_str().unwrap();
    let pid = cycle["proposal"].as_str().unwrap();
    let events = d.app(&["events"], 0);
    assert_eq!(events["schema"], "kryzz.events/v1");
    assert_eq!(events["cursor"], 3);
    assert_eq!(events["cycle"], cycle_id);
    assert_eq!(events["events"][1]["kind"], "verdict");
    assert_eq!(events["events"][1]["checks"]["capacity"], false);
    for secret in [
        "seats",
        "capacity must",
        "expect",
        "ui.js",
        "changes",
        "body",
        "observation",
        "source",
    ] {
        assert!(!dump(&events).contains(secret));
    }
    let tail = d.app(&["events", cycle_id, "--after", "2"], 0);
    assert_eq!(tail["events"], json!([events["events"][2]]));
    assert_eq!(
        d.app(&["events", cycle_id, "--after", "3"], 0)["events"],
        json!([])
    );
    d.app(&["promote", pid], 2);
    let pair = d.packet_set(pid);
    let args = [
        "score",
        &pair,
        "validation",
        "holdout",
        "answers",
        "--attest-matched",
        "--model",
        "synthetic",
    ];
    let scored = d.app(&args, 0);
    assert_eq!(scored["state"], "eligible");
    for split in ["validation", "holdout"] {
        let s = &scored["results"][split];
        assert_eq!(s["improved"], true);
        assert_eq!(s["gained"], json!(["cap"]));
        assert_eq!(s["lost"], json!([]));
    }
    d.app(&args, 2);
    assert_eq!(d.app(&["skills"], 0), json!({}));
    let mut p = d.project();
    let row = &p.data["apps"]["pairs"][&pair];
    let mut evidence = row.clone();
    let hash = evidence
        .as_object_mut()
        .unwrap()
        .remove("evidence_sha256")
        .unwrap();
    assert_eq!(digest(&evidence), hash);
    // A forged positive label must not override a rejected check.
    let saved = row.clone();
    evidence["results"]["holdout"]["arms"]["candidate"]["checks"]["existing"] = json!(false);
    evidence["evidence_sha256"] = json!(digest(&evidence));
    p.data["apps"]["pairs"][&pair] = evidence;
    p.save("test-change", &pair).unwrap();
    d.app(&["promote", pid], 2);
    p.data["apps"]["pairs"][&pair] = saved;
    p.save("test-restore", &pair).unwrap();
    let active = d.app(&["promote", pid], 0);
    assert_eq!(active["key"], "quantity");
    assert_eq!(d.app(&["search", "quantity"], 0)[0]["version"], 1);
    let key = "learned/app/quantity";
    assert_eq!(d.cli(&["library", "show", key], 0)["enabled"], true);
    d.app(&["promote", pid], 2);
    d.app(&["revert", "quantity"], 0);
    assert_eq!(d.cli(&["library", "show", key], 0)["enabled"], false);
    d.app(&["revert", "quantity"], 2);
    assert_eq!(d.app(&["skills"], 0), json!({}));
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted, local Docker daemon"]
fn docker_blocked_cycle_and_measurement_only_sample() {
    let d = Lab::new();
    d.pin();
    d.handoff();
    let mut wrong = read(d.path("answer.json"));
    wrong["ticket"] = json!("unknown");
    fs::write(d.path("answer.json"), dump(&wrong)).unwrap();
    d.app(&CYCLE, 2);
    let blocked = d.app(&["events"], 0);
    assert_eq!(blocked["state"], "blocked");
    assert_eq!(blocked["cursor"], 1);
    assert!(blocked["run"].is_null() && blocked["proposal"].is_null());
    let pair = d.packet_set("sample");
    let scored = d.app(
        &[
            "score",
            &pair,
            "validation",
            "holdout",
            "answers",
            "--attest-matched",
            "--model",
            "synthetic",
        ],
        0,
    );
    assert_eq!(scored["state"], "measured-only");
    d.app(&["promote", "sample"], 2);
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted, local Docker daemon"]
fn docker_stop_after_sealing_cannot_reopen_a_blind_trial() {
    use std::{
        process::Stdio,
        time::{Duration, Instant},
    };
    let d = Lab::new();
    d.pin();
    let pair = d.packet_set("sample");
    let args = ["score", &pair, "validation", "holdout", "answers"];
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kryzz"));
    cmd.env_clear()
        .current_dir(d.0.path())
        .args(["--home", "home", "-p", "lab", "--json", "app"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for k in ["SystemRoot", "WINDIR", "TMP", "TEMP"] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    let mut child = cmd.spawn().unwrap();
    let limit = Instant::now() + Duration::from_secs(45);
    while d.project().data["apps"]["pairs"][&pair]["state"] != "incomplete" {
        if child.try_wait().unwrap().is_some() || Instant::now() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("no durable answer seal");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    d.cli(&["stop"], 0);
    assert_eq!(child.wait().unwrap().code(), Some(2));
    d.cli(&["resume"], 0);
    let receipt = d.app(&["inspect", &pair], 0);
    assert_eq!(receipt["state"], "incomplete");
    assert_eq!(receipt["answers"].as_object().unwrap().len(), 4);
    assert!(receipt.get("results").is_none());
    d.app(&args, 2);
}
