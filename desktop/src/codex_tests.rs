//! End-to-end egui and .5 CLI tests with a disposable, instrumented Rust
//! login-status fixture. The actual subscription CLI must never be used here.
use super::*;
use crate::job::codex::{Client, Native, Reply};
use sha2::{Digest, Sha256};

fn scope() -> (tempfile::TempDir, Studio, Context) {
    let wd = tempfile::tempdir().unwrap();
    let root = wd.path().join("Two files and a style");
    let old = wd.path().join(".kryzz-evolution");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("state.sqlite"), b"legacy sentinel").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/rate.js"),
        "export function cost(n) {\n  return n;\n}\n",
    )
    .unwrap();
    fs::write(root.join("index.html"), "<output>0</output>\n").unwrap();
    fs::write(root.join("site.css"), "output { color: black; }\n").unwrap();
    fs::write(root.join("excluded.txt"), "excluded sentinel").unwrap();
    let mut app = Studio::new(&Options {
        rust_cli: Some(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap().into()),
        rust_sha256: Some(LINUX_PIN.into()),
        rust_home: Some(wd.path().join(".kryzz-native")),
        folder: Some(root),
        project: Some("garage".into()),
        grader: Some(env::var("KRYZZ_TEST_DOCKER_IMAGE").unwrap()),
        ..Default::default()
    });
    let d = &mut app.draft;
    assert!(d.startup.as_ref().unwrap().legacy && d.codex_available());
    d.open(false).unwrap();
    d.select("index.html").unwrap();
    d.select("site.css").unwrap();
    d.browse("src".into()).unwrap();
    d.select("src/rate.js").unwrap();
    d.editable = ["index.html".to_string(), "src/rate.js".into()].into();
    d.goal = "Keep ordinary costs, clamp negative charges to zero and add a USD label to the page."
        .into();
    d.module = "src/rate.js".into();
    d.function = "cost".into();
    d.inputs = ["[4]".into(), "4".into(), "[-4]".into(), "0".into()];
    d.pair().unwrap();
    let mut checks = owner::parse(&d.checks).unwrap();
    checks.as_array_mut().unwrap().push(json!({"kind":"contains","id":"currency","file":"index.html","text":"USD","signal":"render","protected":false}));
    d.checks = checks.to_string();
    app.skills.offer = false;
    let ctx = Context::default();
    ctx.enable_accesskit();
    crate::style(&ctx);
    app.visit(Page::Builder);
    click_label(&mut app, &ctx, Route::Codex.title());
    assert_eq!(app.draft.route, Route::Codex);
    app.draft.model = "gpt-5.4".into();
    assert!(app.draft.selection().is_err());
    (wd, app, ctx)
}
fn probe(wd: &Path, app: &mut Studio, ctx: &Context, scenario: &str, expected: &str) {
    let path = wd.join("codex");
    let pin = env::var("KRYZZ_TEST_CODEX_PROBE_SHA256").unwrap();
    if !path.exists() {
        let original = PathBuf::from(env::var_os("KRYZZ_TEST_CODEX_PROBE").unwrap());
        fs::copy(original, &path).unwrap();
        fs::write(wd.join("trace"), "").unwrap();
        fs::create_dir(wd.join("account")).unwrap();
    }
    assert_eq!(
        format!("{:x}", Sha256::digest(fs::read(&path).unwrap())),
        pin
    );
    fs::write(wd.join("scenario"), scenario).unwrap();
    let a = &mut app.draft.account;
    a.checked = true;
    a.executable = display(&path);
    a.pin = pin;
    a.forget();
    let mut native = Native::new(&a.executable, &a.pin).unwrap();
    native.test_home(wd.join("account"));
    let action = Action::CodexStatus(app.draft.cli.clone().unwrap(), native);
    finish(app, ctx, action);
    assert_eq!(app.page, Page::Builder);
    assert_eq!(app.draft.account.observed.as_ref().unwrap().state, expected);
    assert_eq!(app.draft.selection().is_ok(), expected == "chatgpt");
    assert!(!app.steps.iter().any(|s| s.contains("fixture-private")));
}
fn frozen(app: &mut Studio, ctx: &Context) {
    let action = Action::Open(app.draft.selection().unwrap());
    finish(app, ctx, action);
    click_label(app, ctx, "Create snapshot");
    await_operation(app, ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let s = app.session.as_ref().unwrap();
    assert_eq!(s.authorization["schema"], "kryzz.codex-job/v1");
    assert!(!s.packet.contains("excluded sentinel") && !s.packet.contains("protected"));
    assert!(s.release.is_null() && s.released_text().is_err());
    assert!(Dispatch::review(s).is_err());
    let rejected = Action::Validate(s.clone(), reply(s, true));
    app.start(ctx, rejected);
    await_operation(app, ctx);
    assert!(app.notice.contains("operator ticket"));
    app.notice.clear();
}
fn release(app: &mut Studio, ctx: &Context) {
    click_label(app, ctx, "Review Codex handoff");
    assert!(matches!(
        app.sheet,
        Some(Action::Handoff(_, [false, false, false, false]))
    ));
    for (i, label) in super::super::codex_ui::GRANTS.iter().enumerate() {
        click_label(app, ctx, label);
        let Some(Action::Handoff(_, g)) = &app.sheet else {
            panic!("lost handoff")
        };
        assert_eq!(g.iter().filter(|x| **x).count(), i + 1);
    }
    click_label(app, ctx, "Authorize local handoff");
    await_operation(app, ctx);
}
fn reply(s: &Session, pass: bool) -> String {
    json!({"ticket":s.ticket,"changes":[{"path":"src/rate.js","content":if pass{"export function cost(n) {\n  return Math.max(0,n);\n}\n"}else{"export function cost(n) {\n  return n+0;\n}\n"}},{"path":"index.html","content":"<output>0 USD</output>\n"}]}).to_string()
}
fn events(text: &str, kind: &str) -> String {
    [json!({"type":"thread.started","thread_id":"mock"}),
    json!({"type":"turn.started"}),
    json!({"type":"item.completed","item":{"type":kind,"id":"item-0","text":text}}),
    json!({"type":"turn.completed","usage":{"input_tokens":211,"cached_input_tokens":50,"output_tokens":43,"reasoning_output_tokens":0}})]
    .map(|v|v.to_string()).join("\n")
}
fn submit(app: &mut Studio, ctx: &Context, reply: Reply) {
    let a = Action::ImportCodex(app.session.as_ref().unwrap().clone(), reply);
    app.start(ctx, a);
    await_operation(app, ctx);
}

#[test]
fn codex_model_and_untrusted_return_limits() {
    for word in [
        "gpt-auto",
        "gpt-5-latest",
        "gpt-5-router",
        "gpt-5..4",
        "codex",
        "gpt-5;x",
        "gpt-5-search",
    ] {
        assert!(Route::Codex.validate(word).is_err())
    }
    assert!(Route::Codex.validate("gpt-5.4").is_ok());
    assert!(Route::Codex.key_name().is_none() && !Route::Codex.direct());
    let data =
        json!({"ticket":"job-0123456789","changes":[{"path":"a.js","content":"export {};\n"}]})
            .to_string();
    assert!(Reply::inspect(&data, None, false).is_ok());
    for bad in [
        "x".repeat(262145),
        format!("\u{feff}{data}"),
        format!("\u{202e}{data}"),
        format!("```{data}```"),
    ] {
        assert!(Reply::inspect(&bad, None, false).is_err());
    }
    assert!(Reply::inspect("", Some("auth.json".into()), false).is_err());
    assert!(Reply::inspect("", Some(".codex/events.jsonl".into()), true).is_err());
}

#[test]
#[ignore = "Requires the reviewed Rust .5 CLI, test-only codex_probe and Docker fixture"]
fn codex_checked_ui_handoff_paste_grade_export_rollback() {
    let (wd, mut app, ctx) = scope();
    click_label(&mut app, &ctx, "Check native CLI");
    for (scenario, expected) in [
        ("logged-out", "login_required"),
        ("api", "other_login"),
        ("old-cli", "unsupported"),
        ("ambiguous", "unknown"),
        ("chatgpt", "chatgpt"),
    ] {
        probe(wd.path(), &mut app, &ctx, scenario, expected);
    }
    let before = app.draft.account.pin.clone();
    app.draft.account.pin = "0".repeat(64);
    assert!(app.draft.selection().is_err());
    app.draft.account.pin = before;
    frozen(&mut app, &ctx);
    fs::write(wd.path().join("scenario"), "api").unwrap();
    release(&mut app, &ctx);
    assert!(!app.notice.is_empty() && app.session.as_ref().unwrap().release.is_null());
    fs::write(wd.path().join("scenario"), "chatgpt").unwrap();
    release(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let s = app.session.as_ref().unwrap().clone();
    assert_eq!(s.released_text().unwrap(), s.packet);
    assert!(s.remaining() <= 3600 && s.remaining() > 3500);
    let mut drift = s.clone();
    drift.release["interactive_argv"][16] = json!("gpt-5.3");
    assert!(drift.released_text().is_err());
    drift = s.clone();
    drift.release["expires_unix"] = json!(0);
    assert_eq!(drift.remaining(), 0);
    click_label(&mut app, &ctx, "Copy approved request");
    assert!(app.status.contains("copied"));
    click_label(&mut app, &ctx, "02   Return answer");
    app.answer = reply(&s, true);
    click_label(&mut app, &ctx, "Review returned answer");
    assert!(matches!(app.sheet, Some(Action::ImportCodex(..))));
    click_label(&mut app, &ctx, "Import reviewed answer");
    await_operation(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let proposal = app.session.as_ref().unwrap();
    assert_eq!(proposal.proposal["status"], "unverified");
    assert!(
        proposal.proposed_diff.contains("index.html")
            && proposal.proposed_diff.contains("src/rate.js")
    );
    assert!(app.review.is_none() && app.exported.is_none());
    click_label(&mut app, &ctx, "Run independent checks");
    click_label(&mut app, &ctx, "Run verifier");
    await_operation(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let r = app.review.clone().unwrap();
    assert!(r.passed() && r.report["backend"] == "codex" && r.report["calls"] == 0);
    assert_eq!(r.report["checks"].as_object().unwrap().len(), 4);
    assert_eq!(r.diff, r.session.proposed_diff);
    app.reset();
    app.draft.manifest = display(&s.dir.join("owner.json"));
    app.draft.open(true).unwrap();
    let saved = app.draft.for_review(true).unwrap();
    assert!(matches!(saved.engine.client, Some(Client::Archived)));
    assert!(app.draft.selection().is_err());
    finish(&mut app, &ctx, Action::Reopen(saved, s.dir));
    assert_eq!(app.review.as_ref().unwrap().pin(), r.pin());
    let out = wd.path().join("approved");
    finish(
        &mut app,
        &ctx,
        Action::Export(r.clone(), out.clone(), r.pin()),
    );
    assert!(!out.join("excluded.txt").exists());
    assert!(fs::read_to_string(out.join("index.html"))
        .unwrap()
        .contains("USD"));
    let restore = wd.path().join("restore");
    finish(&mut app, &ctx, Action::Restore(r, restore.clone()));
    for (name, source) in s.scope.files {
        for base in [&s.scope.root, &restore] {
            assert_eq!(fs::read_to_string(base.join(&name)).unwrap(), source)
        }
    }
    assert_eq!(
        fs::read(wd.path().join(".kryzz-evolution/state.sqlite")).unwrap(),
        b"legacy sentinel"
    );
    let trace = fs::read_to_string(wd.path().join("trace")).unwrap();
    assert!(trace.lines().all(|line| matches!(
        line,
        "--version" | "--help" | "login --help" | "login status"
    )));
    assert_eq!(trace.lines().filter(|s| *s == "login status").count(), 7);
}

#[test]
#[ignore = "Requires the Rust .5 CLI and Docker. No external CLI"]
fn codex_operator_file_events_tamper_failure_and_cancel() {
    let (wd, mut app, ctx) = scope();
    click_label(&mut app, &ctx, super::super::codex_ui::OPERATOR);
    frozen(&mut app, &ctx);
    let early = app.session.as_ref().unwrap().clone();
    assert_eq!(early.authorization["client"]["mode"], "operator_check");
    for i in 0..4 {
        let mut grants = [true; 4];
        grants[i] = false;
        app.start(&ctx, Action::Handoff(early.clone(), grants));
        await_operation(&mut app, &ctx);
        assert!(app.notice.contains("three"));
        assert!(!early.dir.join("packet").exists());
    }
    release(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let s = app.session.clone().unwrap();
    let answer = reply(&s, false);
    let source = wd.path().join("answer.json");
    fs::write(&source, &answer).unwrap();
    let reviewed = Reply::inspect("", Some(source.clone()), false).unwrap();
    fs::write(&source, reply(&s, true)).unwrap();
    submit(&mut app, &ctx, reviewed);
    assert!(app.notice.contains("changed"));
    let path = wd.path().join("events.jsonl");
    fs::write(&path, events(&answer, "command_execution")).unwrap();
    let raw = Reply::inspect("", Some(path.clone()), true).unwrap();
    submit(&mut app, &ctx, raw);
    assert!(app.notice.contains("import"), "{}", app.notice);
    assert!(!s.dir.join("proposal").exists());
    fs::write(&path, events(&answer, "agent_message")).unwrap();
    app.notice.clear();
    click_label(&mut app, &ctx, "02   Return answer");
    click_label(&mut app, &ctx, "Choose file");
    app.picker.folder = display(wd.path());
    click_label(&mut app, &ctx, "List JSON files");
    click_label(&mut app, &ctx, "events.jsonl");
    assert_eq!(app.import, display(&path));
    let reviewed = Reply::inspect("", Some(path), true).unwrap();
    submit(&mut app, &ctx, reviewed);
    assert!(app.notice.is_empty(), "{}", app.notice);
    let s = app.session.clone().unwrap();
    assert_eq!(s.proposal["reported_usage"]["event_count"], 4);
    assert!(s.proposal["cost_usd"].is_null() && s.proposal["external_calls"].is_null());
    let image = app.draft.grader.clone();
    finish(&mut app, &ctx, Action::Check(s, image));
    let r = app.review.clone().unwrap();
    assert!(!r.passed());
    app.start(
        &ctx,
        Action::Export(r.clone(), wd.path().join("blocked"), r.pin()),
    );
    await_operation(&mut app, &ctx);
    assert!(!wd.path().join("blocked").exists());
    app.reset();
    app.draft.account.operator_confirmed = true;
    frozen(&mut app, &ctx);
    release(&mut app, &ctx);
    let s = app.session.clone().unwrap();
    app.start(&ctx, Action::Withdraw(s.clone()));
    await_operation(&mut app, &ctx);
    assert!(app.notice.contains("Withdrew"));
    assert!(app.session.is_none());
    app.start(
        &ctx,
        Action::ImportCodex(
            s.clone(),
            Reply::inspect(&reply(&s, true), None, false).unwrap(),
        ),
    );
    await_operation(&mut app, &ctx);
    assert!(!app.notice.is_empty() && !s.dir.join("proposal").exists());
}
