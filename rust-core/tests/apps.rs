//! v0.3 workshop contract tests. Each action reopens private project state.
//! Nothing in the source or replacement files is evaluated.
use anyhow::Result;
use kryzz_core::{
    apps::{dispatch, SnapshotCmd as Cmd},
    digest, dump, parse, providers, Project,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const FIXTURE: &str = "tests/fixtures/workshop";
const NOTE: &str = "Present prices in dollars.";

struct Studio(TempDir);

fn read(path: impl AsRef<Path>) -> Value {
    parse(&fs::read(path).unwrap()).unwrap()
}

impl Studio {
    fn new() -> Self {
        let s = Self(tempfile::tempdir().unwrap());
        fs::create_dir(s.path("source")).unwrap();
        let fixture = Path::new(FIXTURE);
        fs::copy(fixture.join("owner.json"), s.path("owner.json")).unwrap();
        for entry in fs::read_dir(fixture.join("source")).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), s.path("source").join(entry.file_name())).unwrap();
        }
        s
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    fn open(&self) -> Project {
        Project::open(self.0.path(), "studio").unwrap()
    }
    fn run(&self, command: Cmd) -> Result<Value> {
        dispatch(&mut self.open(), &command)
    }
    fn plan(&self, out: &str) -> Result<Value> {
        self.run(Cmd::Plan {
            owner: self.path("owner.json"),
            source: self.path("source/"),
            out: self.path(out),
        })
    }
    fn request(&self, out: &str) -> Result<Value> {
        self.run(Cmd::Request {
            plan: self.path("plan"),
            out: self.path(out),
            card: None,
            from_project: None,
            skill: vec![],
            max_tokens: 30000,
        })
    }
    fn validate(&self, reply: Value) -> Result<Value> {
        let answer = self.path("answer.json");
        fs::write(&answer, dump(&reply))?;
        self.run(Cmd::ValidateReply {
            plan: self.path("plan"),
            answer,
        })
    }
    fn route(&self, provider: &str, model: &str) -> Value {
        let args = json!({"role":"build","provider":provider,"model":model,"seconds":60,"tokens":24000,
                          "output":4096,"port":null,"endpoint":null});
        providers::configure(&mut self.open(), &serde_json::from_value(args).unwrap()).unwrap()
    }
}

#[test]
fn v03_manifest_source_packet_and_fixed_candidate_match() {
    let s = Studio::new();
    s.open().remember(NOTE).unwrap();
    let plan = s.plan("plan").unwrap();
    assert_eq!(plan["files"], 5);
    // Canonical SHA-256 from v0.3 freeze(), packet(), and apply() on the
    // public workshop. Only the random packet ticket is replaced for replay.
    assert_eq!(
        plan["owner"],
        "8f8936d9ec037276121624e0942c8e4d42a95262aaced9b2991c844cdaeb0cae"
    );
    assert_eq!(
        plan["source"],
        "c4f2be3665969ff6555d2279e5bfde64fe9e3a50252cd92597dda0232d45b59f"
    );
    let pin = s
        .run(Cmd::Inspect {
            id: "kiln-club".into(),
        })
        .unwrap();
    assert_eq!(pin["owner"], plan["owner"]);
    assert_eq!(pin["source"], plan["source"]);
    let ticket = s.request("request.json").unwrap();
    let mut packet = read(s.path("request.json"));
    assert_eq!(ticket["public_sha256"], digest(&packet));
    assert_eq!(ticket["used"], json!([]));
    assert_eq!(packet["project_notes"], json!([NOTE]));
    assert_eq!(packet["ticket"], ticket["id"]);
    for private in ["checks", "owner.json", "holdout", "protected"] {
        assert!(!dump(&packet).contains(private));
    }
    assert!(!dump(&s.open().data).contains("seats(raw"));
    assert!(!dump(&s.open().data).contains(s.path("source").to_str().unwrap()));
    packet["ticket"] = json!("job-fixture");
    packet["reply_format"]["ticket"] = json!("job-fixture");
    assert_eq!(
        digest(&packet),
        "4f378d3c135041e6f436c31f8279f48c4a425163f960515e719dbdc8f007698b"
    );
    let reply =
        json!({"ticket":ticket["id"],"changes":read(Path::new(FIXTURE).join("fixed.json"))});
    let preview = s.validate(reply).unwrap();
    assert_eq!(
        preview["candidate_sha256"],
        "b7520aa24827bacffb59dab162fc3a3f84d35bdf9e8bafb94b97dddeab562023"
    );
    assert_eq!(
        preview["changes"],
        json!(["count.js", "index.html", "view.js"])
    );
    assert_eq!(preview["graded"], false);
    assert_eq!(preview["ticket_consumed"], false);
    assert!(preview.get("passed").is_none());
    let blocked = s
        .run(Cmd::Check {
            plan: s.path("plan"),
            answer: s.path("answer.json"),
            out: s.path("review"),
        })
        .unwrap_err();
    assert!(blocked.to_string().contains("sandbox"));
    assert!(!s.path("review").exists());
    assert_eq!(
        s.run(Cmd::Status).unwrap(),
        json!({"runtime":null,"plans":["kiln-club"],"cycles":{},
        "pending":[ticket["id"]],"runs":{},"pairs":{},"proposals":{},"active":{}})
    );
    assert_eq!(
        s.run(Cmd::Inspect {
            id: ticket["id"].as_str().unwrap().into()
        })
        .unwrap(),
        ticket
    );
    assert_eq!(s.run(Cmd::Skills).unwrap(), json!({}));
    assert_eq!(
        s.run(Cmd::Search {
            tags: "quantity,browser".into()
        })
        .unwrap(),
        json!([])
    );
    assert!(s
        .run(Cmd::Inspect {
            id: "missing".into()
        })
        .is_err());
}

#[test]
fn request_uses_frozen_copy_excludes_unselected_files_and_never_overwrites() {
    let s = Studio::new();
    fs::write(s.path("source/unselected.js"), "not public\n").unwrap();
    let original = fs::read_to_string(s.path("source/ui.js")).unwrap();
    fs::write(s.path("source/ui.js"), original.replace('\n', "\r\n")).unwrap();
    assert!(s.plan("source/plan").is_err());
    assert!(!s.path("source/plan").exists());
    s.plan("plan").unwrap();
    assert!(!s.path("plan/source/unselected.js").exists());
    assert!(s.plan("plan").is_err());
    fs::write(s.path("source/ui.js"), "changed after freezing\n").unwrap();
    assert!(s.plan("other").is_err());
    assert!(!s.path("other").exists());
    for out in [
        "source/bad.json",
        "plan/bad.json",
        "project-studio/bad.json",
        "bad.txt",
        "missing/bad.json",
    ] {
        assert!(s.request(out).is_err());
        assert!(!s.path(out).exists());
    }
    s.request("request.json").unwrap();
    assert_eq!(read(s.path("request.json"))["source"]["ui.js"], original);
    let bytes = fs::read(s.path("request.json")).unwrap();
    assert!(s.request("request.json").is_err());
    assert_eq!(fs::read(s.path("request.json")).unwrap(), bytes);
    assert_eq!(
        fs::read_to_string(s.path("source/ui.js")).unwrap(),
        "changed after freezing\n"
    );
}

#[test]
fn tampered_owner_source_or_extra_frozen_entries_invalidate_plan() {
    let s = Studio::new();
    s.plan("plan").unwrap();
    let path = s.path("plan/owner.json");
    let raw = fs::read(&path).unwrap();
    let mut m = read(&path);
    m["checks"][0]["expect"] = json!(50);
    fs::write(&path, dump(&m)).unwrap();
    assert!(s.request("a.json").is_err());
    fs::write(&path, raw).unwrap();
    let extra = s.path("plan/source/added.js");
    fs::write(&extra, "// hidden\n").unwrap();
    assert!(s.request("b.json").is_err());
    fs::remove_file(extra).unwrap();
    let dir = s.path("plan/source/extra");
    fs::create_dir(&dir).unwrap();
    assert!(s.request("c.json").is_err());
    fs::remove_dir(dir).unwrap();
    fs::write(s.path("plan/source/ui.js"), "// changed\n").unwrap();
    assert!(s.request("d.json").is_err());
    assert_eq!(s.run(Cmd::Status).unwrap()["pending"], json!([]));
}

#[test]
fn rejects_malformed_or_executable_owner_contracts() {
    let s = Studio::new();
    let path = s.path("owner.json");
    let m = read(&path);
    for (pointer, value) in [
        ("/build", json!("npm run")),
        ("/checks/0/kind", json!("shell")),
        ("/checks/1/id", json!("existing")),
        ("/checks/0/protected", json!(1)),
        ("/checks/0/args", json!([{}])),
        ("/checks/0/expect", json!(1e13)),
        ("/checks/0/name", json!("unsafe()")),
        ("/checks/0/file", json!("style.css")),
        ("/checks/0/signal", json!("bad")),
        ("/checks/0/args", json!([[[[[1]]]]])),
        ("/editable", json!(["unknown.js"])),
        ("/steps", json!([])),
        ("/tags", json!([])),
    ] {
        let mut malformed = m.clone();
        *malformed.pointer_mut(pointer).unwrap() = value;
        fs::write(&path, dump(&malformed)).unwrap();
        assert!(s.plan("plan").is_err(), "{pointer}");
        assert!(!s.path("plan").exists());
    }
    let mut malformed = m.clone();
    malformed["checks"][0]["shell"] = json!("example");
    fs::write(&path, dump(&malformed)).unwrap();
    assert!(s.plan("plan").is_err());
    fs::write(
        &path,
        dump(&m).replacen('{', "{\"command\":\"example\",", 1),
    )
    .unwrap();
    assert!(s.plan("plan").is_err());
    fs::write(&path, dump(&m).replacen('{', "{\"id\":\"kiln-club\",", 1)).unwrap();
    assert!(s.plan("plan").is_err());
}

#[test]
fn repeated_goal_or_call_cannot_cross_splits_and_blind_plans_cannot_request() {
    let s = Studio::new();
    let path = s.path("owner.json");
    let mut m = read(&path);
    m["goal"] = json!("Straße");
    fs::write(&path, dump(&m)).unwrap();
    s.plan("first").unwrap();
    m["id"] = json!("validation-case");
    m["split"] = json!("validation");
    m["goal"] = json!("Unique goal");
    fs::write(&path, dump(&m)).unwrap();
    assert!(s.plan("plan").is_err());
    fs::write(s.path("source/ui.js"), "// independent\n").unwrap();
    assert!(s.plan("plan").is_err());
    for c in m["checks"].as_array_mut().unwrap() {
        if c["kind"] == "call" {
            c["name"] = json!("independent");
        }
    }
    m["goal"] = json!(" STRASSE ");
    fs::write(&path, dump(&m)).unwrap();
    assert!(s.plan("plan").is_err());
    m["goal"] = json!("Unique goal");
    fs::write(&path, dump(&m)).unwrap();
    s.plan("plan").unwrap();
    assert!(s.request("no-export.json").is_err());
    assert!(!s.path("no-export.json").exists());
}

#[test]
fn reply_envelope_scope_secret_screen_and_context_are_mandatory() {
    let s = Studio::new();
    s.plan("plan").unwrap();
    let t = s.request("job.json").unwrap()["id"].clone();
    let valid = json!({"path":"count.js","content":"export const x=1;\n"});
    let secret = format!("sk-proj-{}", "X".repeat(28));
    let reply = json!({"ticket":t,"changes":[valid]});
    for invalid in [
        json!({"ticket":t,"changes":[valid],"score":1}),
        json!({"ticket":t,"changes":[valid,valid]}),
        json!({"ticket":"wrong","changes":[valid]}),
        json!({"ticket":t,"changes":[]}),
        json!({"ticket":t,"changes":[["count.js","// x\n"]]}),
        json!({"ticket":t,"changes":[{"path":"ui.js","content":"// new\n"}]}),
        json!({"ticket":t,"changes":[{"path":"../a.js","content":"// new\n"}]}),
        json!({"ticket":t,"changes":[{"path":"count.js","content":fs::read_to_string(s.path("source/count.js")).unwrap()}]}),
        json!({"ticket":t,"changes":[{"path":"count.js","content":format!("// {secret}\n")}]}),
        json!({"ticket":t,"changes":[{"path":"count.js","content":format!("{}\n","x ".repeat(40_000))}]}),
    ] {
        let err = s.validate(invalid).unwrap_err();
        assert!(!format!("{err:?}").contains(&secret));
    }
    assert!(s.validate(reply.clone()).is_ok());
    s.open().remember(NOTE).unwrap();
    assert!(s.validate(reply).is_err());
    assert!(!dump(&s.open().data).contains(&secret));
    assert!(s.run(Cmd::Status).unwrap()["runs"] == json!({}));
}

#[test]
fn operator_presets_are_separate_and_cannot_launch_live_routes() {
    let s = Studio::new();
    s.plan("plan").unwrap();
    let manual = s
        .run(Cmd::Handoff {
            skill: vec![],
            plan: s.path("plan"),
            out: s.path("manual"),
        })
        .unwrap();
    assert_eq!(manual["send_only"], "request.json");
    assert_eq!(
        read(s.path("manual/operator.json")),
        json!({"mode":"manual","model":"operator"})
    );
    let route = s.route("alibaba", "example");
    let interactive = s
        .run(Cmd::Handoff {
            skill: vec![],
            plan: s.path("plan"),
            out: s.path("external"),
        })
        .unwrap();
    let preset = read(s.path("external/operator.json"));
    assert_eq!(interactive["route"], route);
    assert_eq!(preset["mode"], "interactive-only");
    assert_eq!(preset["base_url"], route["endpoint"]);
    let public = read(s.path("external/request.json"));
    assert!(!dump(&public).contains("endpoint"));
    assert!(!dump(&public).contains("example"));
    assert_eq!(public["profile"]["backend"], "manual");
    assert_eq!(
        s.run(Cmd::Panel {
            watch: 0,
            width: 100,
            ascii: false
        })
        .unwrap()["pending"],
        2
    );
    s.route("opencode", "local/demo");
    assert!(s
        .run(Cmd::Handoff {
            skill: vec![],
            plan: s.path("plan"),
            out: s.path("live")
        })
        .is_err());
    assert!(!s.path("live").exists());
    s.open().set_stop(true).unwrap();
    assert!(s.request("held.json").is_err());
    assert_eq!(
        s.run(Cmd::Panel {
            watch: 0,
            width: 100,
            ascii: false
        })
        .unwrap()["stopped"],
        true
    );
}

#[test]
fn hardlinks_and_secret_bearing_inputs_are_rejected_before_export() {
    let s = Studio::new();
    let file = s.path("source/count.js");
    fs::hard_link(&file, s.path("linked.js")).unwrap();
    assert!(s.plan("plan").is_err());
    fs::remove_file(s.path("linked.js")).unwrap();
    let secret = format!("sk-proj-{}", "X".repeat(28));
    fs::write(&file, format!("// {secret}\n")).unwrap();
    assert!(!format!("{:?}", s.plan("plan").unwrap_err()).contains(&secret));
    assert!(!s.path("plan").exists());
}

#[cfg(unix)]
#[test]
fn linked_sources_or_output_ancestors_are_rejected() {
    use std::os::unix::fs::symlink;
    let s = Studio::new();
    symlink(s.path("source"), s.path("alias")).unwrap();
    assert!(s
        .run(Cmd::Plan {
            owner: s.path("owner.json"),
            source: s.path("alias"),
            out: s.path("plan")
        })
        .is_err());
    s.plan("plan").unwrap();
    assert!(s.request("alias/new.json").is_err());
    let name = s.path("plan/source/ui.js");
    fs::remove_file(&name).unwrap();
    symlink(s.path("source/ui.js"), &name).unwrap();
    assert!(s.request("request.json").is_err());
    assert!(!s.path("source/new.json").exists());
}

#[test]
fn binary_freezes_exports_preflights_and_blocks_execution_across_processes() {
    use std::process::Command;
    let s = Studio::new();
    let cli = |home: &str, args: &[&str], expected: i32| {
        let result = Command::new(env!("CARGO_BIN_EXE_kryzz"))
            .current_dir(s.0.path())
            .args(["--home", home, "-p", "studio", "--json", "app"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(expected),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        if expected == 0 {
            parse(&result.stdout).unwrap()
        } else {
            assert!(result.stdout.is_empty());
            assert!(!String::from_utf8_lossy(&result.stderr).contains("private-model"));
            Value::Null
        }
    };
    let plan = ["plan", "owner.json", "source/", "--out", "plan"];
    cli("source", &plan, 2);
    assert!(!s.path("source/project-studio").exists());
    assert_eq!(cli(".", &plan, 0)["id"], "kiln-club");
    cli(
        ".",
        &["request", "plan", "--out", "no.json", "--max-tokens", "0"],
        2,
    );
    cli(
        ".",
        &[
            "request",
            "plan",
            "--out",
            "no.json",
            "--allow-live",
            "--model",
            "private-model",
        ],
        2,
    );
    assert!(!s.path("no.json").exists());
    let ticket = cli(".", &["request", "plan", "--out", "ask.json"], 0)["id"].clone();
    assert_eq!(ticket, read(s.path("ask.json"))["ticket"]);
    let answer = json!({"ticket":ticket,"changes":read(Path::new(FIXTURE).join("fixed.json"))});
    fs::write(s.path("reply.json"), dump(&answer)).unwrap();
    let preview = cli(".", &["validate-reply", "plan", "reply.json"], 0);
    assert_eq!(preview["graded"], false);
    cli(".", &["check", "plan", "reply.json", "--out", "review"], 2);
    assert!(!s.path("review").exists());
    assert_eq!(cli(".", &["status"], 0)["pending"], json!([ticket]));
    assert_eq!(cli(".", &["panel"], 0)["pending"], 1);
    assert_eq!(
        cli(".", &["inspect", ticket.as_str().unwrap()], 0)["state"],
        "pending"
    );
    assert_eq!(
        cli(".", &["handoff", "plan", "--out", "manual"], 0)["send_only"],
        "request.json"
    );
    assert_eq!(cli(".", &["skills"], 0), json!({}));
    assert_eq!(cli(".", &["search", "quantity,browser"], 0), json!([]));
}
