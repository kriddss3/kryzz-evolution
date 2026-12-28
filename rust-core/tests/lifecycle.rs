//! Public workshop CLI contracts. Docker tests are opt-in. They use only an
//! operator-selected local image and the same isolation checks as the CLI.
use kryzz_core::{digest, dump, parse, sha, Project};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

struct Studio(TempDir);

impl Studio {
    fn new() -> Self {
        let s = Self(tempfile::tempdir().unwrap());
        let fixture = Path::new("tests/fixtures/workshop");
        fs::create_dir_all(s.path("workshop/source")).unwrap();
        for name in ["owner.json", "broken.json", "fixed.json"] {
            fs::copy(fixture.join(name), s.path("workshop").join(name)).unwrap();
        }
        for f in fs::read_dir(fixture.join("source")).unwrap() {
            let f = f.unwrap();
            fs::copy(f.path(), s.path("workshop/source").join(f.file_name())).unwrap();
        }
        s
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    fn read(&self, name: &str) -> Value {
        parse(&fs::read(self.path(name)).unwrap()).unwrap()
    }
    fn invoke(&self, args: &[&str], code: i32) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_kryzz"))
            .current_dir(self.0.path())
            .args(["--home", "state", "-p", "studio", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if code == 2 {
            assert!(out.stdout.is_empty());
            Value::Null
        } else {
            parse(&out.stdout).unwrap()
        }
    }
    fn app(&self, args: &[&str]) -> Value {
        self.invoke(&[&["app"][..], args].concat(), 0)
    }
    fn blocked(&self, args: &[&str]) {
        self.invoke(&[&["app"][..], args].concat(), 2);
    }
    fn plan(&self) {
        self.app(&[
            "plan",
            "workshop/owner.json",
            "workshop/source",
            "--out",
            "plan",
        ]);
    }
    fn runtime(&self) {
        let tag = std::env::var("KRYZZ_TEST_IMAGE")
            .expect("Set KRYZZ_TEST_IMAGE to the trusted local Node 24 tag.");
        let pin = self.app(&["runtime", "--image", &tag]);
        assert!(pin["image"].as_str().unwrap().starts_with("sha256:"));
        assert_eq!(pin["proof"]["uid"], 65534);
        assert_eq!(pin["proof"]["seccomp"], true);
    }
    fn answer(&self, which: &str, extra: &[&str]) -> Value {
        let ticket = self.app(&[&["request", "plan", "--out", "request.json"][..], extra].concat());
        let reply =
            json!({"ticket":ticket["id"],"changes":self.read(&format!("workshop/{which}.json"))});
        fs::write(self.path("answer.json"), dump(&reply)).unwrap();
        ticket
    }
}

#[test]
fn library_context_is_explicit_scoped_and_separate_from_approved_lessons() {
    let s = Studio::new();
    s.plan();
    s.app(&["request", "plan", "--out", "plain.json"]);
    assert!(s.read("plain.json").get("library").is_none());
    let ticket = s.answer(
        "fixed",
        &["--skill", "builtin/plan", "--skill", "builtin/skill-maker"],
    );
    let packet = s.read("request.json");
    assert_eq!(packet["library"].as_array().unwrap().len(), 2);
    assert_eq!(
        ticket["library_keys"],
        json!(["builtin/plan", "builtin/skill-maker"])
    );
    assert_eq!(ticket["library_sha256"], digest(&packet["library"]));
    assert_eq!(packet["library"][0]["trust"], "untrusted-data");
    assert_eq!(packet["advice"], json!([]));
    assert_eq!(ticket["public_sha256"], digest(&packet));
    assert_eq!(
        s.app(&["validate-reply", "plan", "answer.json"])["graded"],
        false
    );
    s.app(&[
        "handoff",
        "plan",
        "--out",
        "handoff",
        "--skill",
        "builtin/plan",
    ]);
    assert_eq!(
        s.read("handoff/request.json")["library"][0]["key"],
        "builtin/plan"
    );
    assert!(s.read("handoff/operator.json").get("library").is_none());
    s.blocked(&[
        "request",
        "plan",
        "--out",
        "denied.json",
        "--skill",
        "builtin/unknown",
    ]);
    s.blocked(&[
        "request",
        "plan",
        "--out",
        "denied.json",
        "--skill",
        "builtin/plan",
        "--card",
        "shop-preview",
    ]);
    assert!(!s.path("denied.json").exists());
}

#[test]
fn from_project_reads_only_existing_approved_advice() {
    let s = Studio::new();
    s.plan();
    s.blocked(&[
        "request",
        "plan",
        "--out",
        "none.json",
        "--from-project",
        "missing",
    ]);
    assert!(!s.path("state/project-missing").exists());
    Project::open(&s.path("state"), "library")
        .unwrap()
        .remember("Private note from the other project.")
        .unwrap();
    let receipt = s.app(&[
        "request",
        "plan",
        "--out",
        "job.json",
        "--from-project",
        "library",
    ]);
    assert_eq!(receipt["from_project"], "library");
    assert_eq!(s.read("job.json")["project_notes"], json!([]));
    assert!(!dump(&s.read("job.json")).contains("Private note"));
}

#[test]
fn bound_cycle_blocks_standalone_grading_and_changed_answers() {
    use std::time::{Duration, Instant};
    let s = Studio::new();
    s.plan();
    let job = s.answer("fixed", &[]);
    let ticket = job["id"].as_str().unwrap();
    let mut p = Project::open(&s.path("state"), "studio").unwrap();
    p.data["apps"]["tickets"][ticket]["cycle"] = json!("cycle-test");
    p.data["apps"]["tickets"][ticket]["cycle_answer_sha256"] =
        json!(digest(&s.read("answer.json")));
    p.data["apps"]["cycles"]["cycle-test"] = json!({"state":"checking","ticket":ticket});
    p.save("cycle-checking", "cycle-test").unwrap();
    s.blocked(&["validate-reply", "plan", "answer.json"]);
    let mut wrong = s.read("answer.json");
    wrong["changes"] = s.read("workshop/broken.json");
    fs::write(s.path("answer.json"), dump(&wrong)).unwrap();
    let error = kryzz_core::apps::check_bound(
        &mut p,
        &s.path("plan"),
        &s.path("answer.json"),
        &s.path("review"),
        Instant::now() + Duration::from_secs(5),
        Some(ticket),
    )
    .unwrap_err();
    assert!(error.to_string().contains("answer changed"));
    assert!(!s.path("review").exists());
    assert_eq!(s.app(&["status"])["pending"], json!([ticket]));
}

#[test]
#[ignore = "Requires KRYZZ_TEST_IMAGE and a trusted local Docker runtime"]
fn workshop_demo_matches_reference_verdicts_and_reverses_export() {
    let s = Studio::new();
    s.runtime();
    let demo = s.app(&["demo", "workshop", "--out", "trial"]);
    assert_eq!(demo["model_calls"], 0);
    assert_eq!(
        demo["broken"]["checks"],
        json!({"announce":true,"build":true,"capacity":false,
        "empty":true,"event":true,"existing":true,"fraction":true,"total":false})
    );
    assert_eq!(demo["fixed"]["passed"], true);
    assert_eq!(demo["state"], "proposed");
    assert_eq!(s.app(&["skills"]), json!({}));
    let lesson = s.app(&["inspect", demo["proposal"].as_str().unwrap()]);
    assert_eq!(lesson["basis"], "failed-checks");
    assert_eq!(lesson["signal"], "bounds");
    assert_eq!(lesson["skill"]["key"], "quantity");
    for (name, expected) in [
        (
            "broken",
            "bfa59d99e66110b1321c94533a2dd257e56de0b45048e4a9b47244b49f9274f7",
        ),
        (
            "fixed",
            "f420c88f640fc5e8918d5368af9231db696556c5d2871dbc0bcb96c0c610f69f",
        ),
    ] {
        assert_eq!(
            sha(fs::read(s.path(&format!("trial/{name}/candidate.diff"))).unwrap()),
            expected
        );
    }
    for name in s.read("workshop/owner.json")["files"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        for (a, b) in [
            ("trial/restored", "workshop/source"),
            ("trial/accepted", "trial/fixed/candidate"),
        ] {
            assert_eq!(
                fs::read(s.path(a).join(name)).unwrap(),
                fs::read(s.path(b).join(name)).unwrap()
            );
        }
    }
    let fixed = demo["fixed"]["run"].as_str().unwrap();
    assert_eq!(s.app(&["inspect", fixed])["status"], "rolled-back");
    s.blocked(&["rollback", "trial/plan", fixed, "--out", "twice"]);
    s.blocked(&[
        "approve",
        "trial/plan",
        "trial/broken",
        "--out",
        "failed-copy",
    ]);
    assert!(!s.path("twice").exists() && !s.path("failed-copy").exists());
}

#[test]
#[ignore = "Requires KRYZZ_TEST_IMAGE and a trusted local Docker runtime"]
fn passing_review_cannot_be_tampered_reused_or_exported_over_source() {
    let s = Studio::new();
    s.runtime();
    s.plan();
    let job = s.answer("fixed", &[]);
    let row = s.app(&["check", "plan", "answer.json", "--out", "review"]);
    let id = row["id"].as_str().unwrap();
    assert_eq!(row["passed"], true);
    assert_eq!(row["status"], "checked");
    assert_eq!(row["ticket"], job["id"]);
    assert_eq!(s.read("review/report.json"), row);
    s.blocked(&["check", "plan", "answer.json", "--out", "replay"]);
    assert!(!s.path("replay").exists());
    let approve = ["approve", "plan", "review", "--out", "accepted"];
    for (name, text) in [
        ("review/candidate.diff", "changed"),
        ("review/candidate/view.js", "export function changed(){}\n"),
        ("review/report.json", "{}\n"),
    ] {
        let path = s.path(name);
        let old = fs::read(&path).unwrap();
        fs::write(&path, text).unwrap();
        s.blocked(&approve);
        assert!(!s.path("accepted").exists());
        fs::write(path, old).unwrap();
    }
    for dest in [
        "workshop/source/publish",
        "review/candidate/copy",
        "plan/release",
        "state/project-studio/export",
        "workshop",
    ] {
        s.blocked(&["approve", "plan", "review", "--out", dest]);
    }
    s.invoke(&["stop"], 0);
    s.blocked(&approve);
    s.blocked(&["review", id]);
    assert!(!s.path("accepted").exists());
    s.invoke(&["resume"], 0);
    let accepted = s.app(&approve);
    assert_eq!(accepted["candidate"], row["candidate"]);
    assert_eq!(accepted["exported"], 5);
    s.blocked(&["approve", "plan", "review", "--out", "duplicate"]);
    assert_eq!(s.app(&["review", id])["basis"], "verified-success");
    s.blocked(&["rollback", "plan", id, "--out", "accepted"]);
    assert_eq!(
        s.app(&["rollback", "plan", id, "--out", "prior"])["source"],
        row["source"]
    );
    s.blocked(&["review", id]);
    assert_eq!(
        fs::read(s.path("prior/count.js")).unwrap(),
        fs::read(s.path("workshop/source/count.js")).unwrap()
    );
    assert_ne!(
        fs::read(s.path("accepted/count.js")).unwrap(),
        fs::read(s.path("workshop/source/count.js")).unwrap()
    );
}

#[test]
#[ignore = "Requires KRYZZ_TEST_IMAGE and a trusted local Docker runtime"]
fn failed_library_assisted_work_is_inspectable_but_never_training_evidence() {
    let s = Studio::new();
    s.runtime();
    s.plan();
    s.answer("broken", &["--skill", "builtin/plan"]);
    let row = s.invoke(
        &["app", "check", "plan", "answer.json", "--out", "review"],
        1,
    );
    let id = row["id"].as_str().unwrap();
    assert_eq!(row["status"], "failed");
    assert_eq!(row["library_keys"], json!(["builtin/plan"]));
    // Inspecting a verified failure also returns the v0.3 failure exit code.
    assert_eq!(s.invoke(&["app", "inspect", id], 1), row);
    s.blocked(&["review", id]);
    s.blocked(&["approve", "plan", "review", "--out", "accepted"]);
    assert_eq!(s.app(&["status"])["proposals"], json!({}));
}
