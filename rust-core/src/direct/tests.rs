//! Connect only to an ephemeral TLS server on localhost. The production
//! provider domains cannot be used with this test transport.
use super::*;
use crate::workspace::Action;
use http::TEST_CREDENTIAL;
use rustls::{
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer},
    ServerConfig, ServerConnection, StreamOwned,
};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
    sync::{Arc, LazyLock},
    thread,
};
use tempfile::TempDir;

const RATE: &str = "export function charge(minutes) {\n  return Math.ceil(minutes / 60) * 4;\n}\n";
const FIX: &str =
    "export function charge(minutes) {\n  return Math.max(0, Math.ceil(minutes / 60)) * 4;\n}\n";
const AI: &str = "gpt-4.1-mini-2025-04-14";
const ROUTER: &str = "openai/gpt-4.1-mini-2025-04-14";

struct Job {
    dir: TempDir,
    p: Project,
    args: SendArgs,
    id: String,
    model: String,
}
impl Job {
    fn new(provider: &str, calls: u8) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path();
        let mut p = Project::open(&at.join("private"), "parking").unwrap();
        let model = match provider {
            "openrouter" => ROUTER,
            "deepseek" => "deepseek-v4-flash",
            _ => AI,
        };
        let route =
            serde_json::from_value(json!({"role":"build","provider":provider,"model":model,
             "tokens":50000,"output":4096,"seconds":20,"endpoint":null,"port":null}))
            .unwrap();
        providers::configure(&mut p, &route).unwrap();
        let source = at.join("ordinary checkout");
        fs::create_dir_all(source.join("src")).unwrap();
        fs::write(source.join("src/rate.mjs"), RATE).unwrap();
        fs::write(source.join("index.html"), "<output>Total</output>\n").unwrap();
        fs::write(source.join(".env"), "UNSELECTED_CONTENT\n").unwrap();
        let owner = at.join("owner.json");
        let spec = include_str!("../../docs/PROJECTS.md")
            .split("```json\n")
            .nth(1)
            .unwrap()
            .split("\n```")
            .next()
            .unwrap();
        fs::write(&owner, spec).unwrap();
        let open = workspace::dispatch(&mut p, &Action::Open { owner, source }).unwrap();
        let plan = at.join("plan");
        let job = at.join("job");
        workspace::dispatch(
            &mut p,
            &Action::Plan {
                expect: open["scope_sha256"].as_str().unwrap().into(),
                out: plan.clone(),
            },
        )
        .unwrap();
        let info = workspace::dispatch(
            &mut p,
            &Action::Prompt {
                plan: plan.clone(),
                message: Some("Floor negative charges at zero and display USD.".into()),
                prompt_file: None,
                max_calls: calls,
                seconds: 120,
                max_changed_bytes: 1024,
                skill: vec!["builtin/plan".into()],
                opencode: false,
                out: job.clone(),
            },
        )
        .unwrap();
        let id = info["id"].as_str().unwrap().to_owned();
        assert_eq!(info["calls"], 0);
        assert_eq!(info["direct"]["max_calls"], calls);
        let args = SendArgs {
            plan,
            job,
            expect: info["direct"]["approval_sha256"].as_str().unwrap().into(),
            allow_share: true,
            allow_live: true,
            allow_spend: true,
            out: at.join("candidate"),
        };
        Self {
            dir,
            p,
            args,
            id,
            model: model.into(),
        }
    }
    fn reply(&self, first: bool) -> Value {
        let mut changes = vec![json!({"path":"src/rate.mjs","content":FIX})];
        if !first {
            changes.push(json!({"path":"index.html","content":"<output>Total</output> USD\n"}));
        }
        json!({"ticket":self.id,"changes":changes})
    }
    fn response(&self, answer: Value) -> Value {
        json!({"object":"chat.completion","model":self.model,"choices":[{"index":0,"finish_reason":"stop",
           "message":{"role":"assistant","content":answer.to_string()}}],
           "usage":{"prompt_tokens":500,"completion_tokens":75,"total_tokens":575}})
    }
    fn reload(&self) -> Project {
        Project::open(&self.dir.path().join("private"), "parking").unwrap()
    }
    fn ticket(&self) -> Value {
        self.reload().data["apps"]["tickets"][&self.id].clone()
    }
    fn send(&mut self, t: &http::Transport) -> Result<Value> {
        send_with(&mut self.p, &self.args, t)
    }
    fn check(&mut self) -> Result<Value> {
        workspace::dispatch(
            &mut self.p,
            &Action::Check {
                plan: self.args.plan.clone(),
                answer: self.args.out.join("answer.json"),
                out: self.dir.path().join("review"),
            },
        )
    }
    fn untouched(&self) {
        let d = self.dir.path().join("ordinary checkout");
        assert_eq!(fs::read_to_string(d.join("src/rate.mjs")).unwrap(), RATE);
        assert_eq!(
            fs::read_to_string(d.join("index.html")).unwrap(),
            "<output>Total</output>\n"
        );
        assert_eq!(
            fs::read_to_string(d.join(".env")).unwrap(),
            "UNSELECTED_CONTENT\n"
        );
        let ledger = fs::read_to_string(self.p.root.join("native-state.json")).unwrap();
        for forbidden in [
            TEST_CREDENTIAL,
            "Floor negative charges",
            "Math.ceil",
            "remote-debug",
        ] {
            assert!(!ledger.contains(forbidden));
        }
    }
}

// Generate a one-use leaf so the repository and archives never carry even
// a test private key. No shell, external URL or production credential.
static TLS: LazyLock<(Vec<u8>, Arc<ServerConfig>)> = LazyLock::new(|| {
    let tmp = tempfile::tempdir().unwrap();
    let status = Command::new("/usr/bin/openssl")
        .env_clear()
        .current_dir(tmp.path())
        .args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "key.pem",
            "-out",
            "cert.pem",
            "-days",
            "1",
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=IP:127.0.0.1",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let cert = tmp.path().join("cert.pem");
    let key = PrivateKeyDer::from_pem_file(tmp.path().join("key.pem")).unwrap();
    // Match ureq’s compiled TLS backend in the private loopback fixture.
    #[allow(deprecated)]
    let config =
        ServerConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from_pem_file(&cert).unwrap()], key)
            .unwrap();
    (fs::read(&cert).unwrap(), Arc::new(config))
});

fn ok(b: Value) -> String {
    let b = b.to_string();
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",b.len())
}
type Captured = thread::JoinHandle<Vec<(String, Vec<u8>)>>;
fn serve(replies: Vec<String>, after: impl Fn() + Send + 'static) -> (http::Transport, Captured) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let transport = http::Transport {
        local: Some((listener.local_addr().unwrap().port(), TLS.0.clone())),
    };
    let server = thread::spawn(move || {
        let mut got = Vec::new();
        for reply in replies {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let server = ServerConnection::new(TLS.1.clone()).unwrap();
            let mut reader = BufReader::new(StreamOwned::new(server, socket));
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                headers.push_str(&line.to_ascii_lowercase());
            }
            assert!(headers.contains(&format!("authorization: bearer {TEST_CREDENTIAL}\r\n")));
            assert!(headers.contains("content-type: application/json\r\n"));
            let n: usize = headers
                .lines()
                .find_map(|s| s.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            assert!(n <= 65536);
            let mut bytes = vec![0; n];
            reader.read_exact(&mut bytes).unwrap();
            got.push((first, bytes));
            after();
            let _ = reader.get_mut().write_all(reply.as_bytes());
        }
        got
    });
    (transport, server)
}

#[test]
fn real_tls_proposal_and_revision_are_scoped_and_unverified() {
    for (provider, path) in [
        ("openrouter", "/api/v1/chat/completions"),
        ("deepseek", "/chat/completions"),
        ("openai", "/v1/chat/completions"),
    ] {
        let mut j = Job::new(provider, 2);
        let first = j.reply(true);
        let last = j.reply(false);
        let (transport, server) = serve(
            vec![ok(j.response(first.clone())), ok(j.response(last.clone()))],
            || {},
        );
        let receipt = j.send(&transport).unwrap();
        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            seen[0].1,
            fs::read(j.args.job.join("transport.json")).unwrap()
        );
        for (i, (line, bytes)) in seen.iter().enumerate() {
            assert_eq!(line, &format!("POST {path} HTTP/1.1\r\n"));
            let body = parse(bytes).unwrap();
            assert_eq!(body["model"], j.model);
            assert_eq!(body["messages"].as_array().unwrap().len(), 2 + 2 * i);
            assert!(body.get("tools").is_none());
            let packet =
                parse(body["messages"][1]["content"].as_str().unwrap().as_bytes()).unwrap();
            assert_eq!(packet["source"].as_object().unwrap().len(), 2);
            assert_eq!(packet["library"].as_array().unwrap().len(), 1);
            assert_eq!(packet["project_notes"], json!([]));
            for f in [
                "retained-rate",
                "UNSELECTED_CONTENT",
                "ordinary checkout",
                TEST_CREDENTIAL,
            ] {
                assert!(!body.to_string().contains(f));
            }
            if i == 1 {
                assert_eq!(body["messages"][2]["content"], first.to_string());
            }
            assert_eq!(receipt["turns"][i]["request_sha256"], sha(bytes));
        }
        assert_eq!(receipt["tokens"], 1150);
        assert_eq!(receipt["calls"], 2);
        assert_eq!(receipt["approved"], false);
        assert_eq!(receipt["verified"], false);
        assert_eq!(receipt["status"], "unverified");
        assert_eq!(
            receipt["diff_sha256"],
            sha(fs::read(j.args.out.join("candidate.diff")).unwrap())
        );
        assert_eq!(
            parse(&fs::read(j.args.out.join("answer.json")).unwrap()).unwrap(),
            last
        );
        assert!(j.send(&transport).is_err());
        assert!(j.check().is_err());
        assert!(!j.dir.path().join("review").exists());
        assert_eq!(j.ticket()["state"], "pending");
        j.untouched();
    }
}

#[test]
fn consent_scope_routes_and_reviewed_bytes_are_bound_before_dispatch() {
    let mut j = Job::new("openrouter", 1);
    let transport = http::Transport {
        local: Some((0, vec![])),
    };
    for n in 0..3 {
        j.args.allow_share = n != 0;
        j.args.allow_live = n != 1;
        j.args.allow_spend = n != 2;
        assert!(j.send(&transport).is_err());
    }
    j.args.allow_spend = true;
    let original = std::mem::take(&mut j.args.expect);
    assert!(j.send(&transport).is_err());
    j.args.expect = original;
    for name in ["transport.json", "operator.json", "request.json"] {
        let f = j.args.job.join(name);
        let bytes = fs::read(&f).unwrap();
        fs::write(&f, [&bytes[..], b"\n"].concat()).unwrap();
        assert!(j.send(&transport).is_err());
        fs::write(f, bytes).unwrap();
    }
    let src = j.dir.path().join("ordinary checkout/src/rate.mjs");
    fs::write(&src, FIX).unwrap();
    assert!(j.send(&transport).is_err());
    fs::write(src, RATE).unwrap();
    let mut alt = providers::routes(&j.p).unwrap()["build"].clone();
    alt["model"] = json!("newvendor/new-model");
    providers::configure(&mut j.p, &serde_json::from_value(alt).unwrap()).unwrap();
    assert!(j.send(&transport).is_err());
    assert_eq!(j.ticket()["calls_reserved"], 0);
    assert_eq!(j.ticket()["state"], "prepared");
    j.untouched();
}

#[test]
fn tls_bad_replies_are_redacted_consumed_and_never_retried() {
    for issue in [
        "scope", "model", "tool", "echo", "usage", "budget", "redirect", "rate", "length", "type",
        "json",
    ] {
        let mut j = Job::new("deepseek", 2);
        let mut answer = j.reply(false);
        match issue {
            "scope" => answer["changes"][0]["path"] = json!("../escape.mjs"),
            "budget" => answer["changes"][0]["content"] = json!("a".repeat(1200) + "\n"),
            "echo" => answer["changes"][0]["content"] = json!(format!("{TEST_CREDENTIAL}\n")),
            _ => {}
        }
        let mut b = j.response(answer);
        match issue {
            "model" => b["model"] = json!("different"),
            "tool" => b["choices"][0]["message"]["tool_calls"] = json!([{"name":"shell"}]),
            "usage" => b["usage"] = json!({"prompt_tokens":50000,"completion_tokens":1}),
            _ => {}
        }
        let response=match issue{
            "redirect"=>"HTTP/1.1 307 Redirect\r\nLocation: https://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n".into(),
            "rate"=>"HTTP/1.1 429 Rate limited\r\nContent-Length: 12\r\n\r\nremote-debug".into(),
            "length"=>"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 524289\r\n\r\n".into(),
            "type"=>ok(b).replace("application/json","text/plain"),
            "json"=>ok(json!("remote-debug")),
            _=>ok(b),
        };
        let (transport, server) = serve(vec![response], || {});
        let err = j.send(&transport).unwrap_err().to_string();
        assert!(!err.contains(TEST_CREDENTIAL) && !err.contains("remote-debug"));
        assert_eq!(server.join().unwrap().len(), 1);
        assert_eq!(j.ticket()["state"], "blocked", "{issue}");
        assert_eq!(j.ticket()["calls_reserved"], 1);
        j.p = j.reload();
        assert!(j.send(&transport).is_err());
        assert!(!j.args.out.exists());
        j.untouched();
    }
}

#[test]
fn in_flight_withdrawal_prevents_revision_and_persistence() {
    let mut j = Job::new("openai", 2);
    let home = j.dir.path().join("private");
    let ticket = j.id.clone();
    let (transport, server) = serve(vec![ok(j.response(j.reply(true)))], move || {
        let mut p = Project::open(&home, "parking").unwrap();
        workspace::dispatch(
            &mut p,
            &Action::Cancel {
                ticket: ticket.clone(),
            },
        )
        .unwrap();
        thread::sleep(Duration::from_millis(180));
    });
    assert!(j.send(&transport).is_err());
    assert_eq!(server.join().unwrap().len(), 1);
    assert_eq!(j.ticket()["state"], "cancelled");
    assert_eq!(j.ticket()["calls_reserved"], 1);
    assert!(!j.args.out.exists());
    j.untouched();
}

#[test]
fn expired_budget_cannot_dispatch_and_timeout_discards_answer() {
    let mut j = Job::new("openai", 1);
    let mut alt = providers::routes(&j.p).unwrap()["build"].clone();
    alt["tokens"] = json!(4096);
    providers::configure(&mut j.p, &serde_json::from_value(alt.clone()).unwrap()).unwrap();
    let action = Action::Prompt {
        plan: j.args.plan.clone(),
        message: Some("Fix the billing.".into()),
        prompt_file: None,
        max_calls: 1,
        seconds: 120,
        max_changed_bytes: 1024,
        skill: vec![],
        opencode: false,
        out: j.dir.path().join("short"),
    };
    assert!(workspace::dispatch(&mut j.p, &action).is_err());
    alt["tokens"] = json!(50000);
    alt["seconds"] = json!(1);
    providers::configure(&mut j.p, &serde_json::from_value(alt).unwrap()).unwrap();
    let info = workspace::dispatch(&mut j.p, &action).unwrap();
    j.id = info["id"].as_str().unwrap().into();
    j.args.job = j.dir.path().join("short");
    j.args.expect = info["direct"]["approval_sha256"].as_str().unwrap().into();
    let (transport, server) = serve(vec![ok(j.response(j.reply(false)))], || {
        thread::sleep(Duration::from_millis(1200))
    });
    assert!(j.send(&transport).is_err());
    assert_eq!(server.join().unwrap().len(), 1);
    assert_eq!(j.ticket()["state"], "blocked");
    assert!(!j.args.out.exists());
    j.untouched();
}

#[test]
#[ignore = "requires the local pinned Node Docker grader"]
fn tls_to_real_independent_verdict_and_reviewed_export() {
    let mut j = Job::new("openrouter", 2);
    let (transport, server) = serve(
        vec![
            ok(j.response(j.reply(true))),
            ok(j.response(j.reply(false))),
        ],
        || {},
    );
    let proposed = j.send(&transport).unwrap();
    assert_eq!(server.join().unwrap().len(), 2);
    let f = j.args.out.join("answer.json");
    let pristine = fs::read(&f).unwrap();
    fs::write(&f, j.reply(true).to_string()).unwrap();
    assert!(j.check().is_err());
    fs::write(&f, pristine).unwrap();
    crate::container::bind(&mut j.p, &std::env::var("KRYZZ_TEST_IMAGE").unwrap()).unwrap();
    let checked = j.check().unwrap();
    assert_eq!(checked["checks"].as_object().unwrap().len(), 5);
    assert_eq!(checked["passed"], true);
    assert_eq!(checked["diff"], proposed["diff_sha256"]);
    assert_eq!(checked["backend"], "direct");
    assert_eq!(checked["calls"], 2);
    let op = |hash: String| Action::Approve {
        plan: j.args.plan.clone(),
        review: j.dir.path().join("review"),
        out: j.dir.path().join("approved"),
        expect: hash,
    };
    assert!(workspace::dispatch(&mut j.p, &op("0".repeat(64))).is_err());
    let approved =
        workspace::dispatch(&mut j.p, &op(checked["diff"].as_str().unwrap().into())).unwrap();
    assert_eq!(approved["status"], "approved");
    assert_eq!(
        fs::read_to_string(j.dir.path().join("approved/src/rate.mjs")).unwrap(),
        FIX
    );
    assert_eq!(
        fs::read_to_string(j.dir.path().join("approved/index.html")).unwrap(),
        "<output>Total</output> USD\n"
    );
    assert!(!j.dir.path().join("approved/.env").exists());
    assert!(apps::propose(&mut j.p, checked["id"].as_str().unwrap(), None).is_err());
    j.untouched();
    println!(
        "{}",
        json!({"proposal":proposed,"review":checked,"approved":approved})
    );
}

#[test]
#[ignore = "requires the local pinned Node Docker grader"]
fn one_turn_partial_repair_is_graded_and_denied_export() {
    let mut j = Job::new("deepseek", 1);
    let (transport, server) = serve(vec![ok(j.response(j.reply(true)))], || {});
    let proposed = j.send(&transport).unwrap();
    assert_eq!(server.join().unwrap().len(), 1);
    assert_eq!(proposed["calls"], 1);
    crate::container::bind(&mut j.p, &std::env::var("KRYZZ_TEST_IMAGE").unwrap()).unwrap();
    let reviewed = j.check().unwrap();
    assert_eq!(reviewed["passed"], false);
    assert_eq!(reviewed["checks"]["currency"], false);
    assert_eq!(reviewed["diff"], proposed["diff_sha256"]);
    let approve = Action::Approve {
        plan: j.args.plan.clone(),
        review: j.dir.path().join("review"),
        out: j.dir.path().join("approved"),
        expect: reviewed["diff"].as_str().unwrap().into(),
    };
    assert!(workspace::dispatch(&mut j.p, &approve).is_err());
    assert!(!j.dir.path().join("approved").exists());
    j.untouched();
    println!(
        "{}",
        json!({"proposal":proposed,"review":reviewed,"export_blocked":true})
    );
}
