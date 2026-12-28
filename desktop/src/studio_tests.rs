//! Drive the same nonblocking worker, egui frame and approval sheet used by
//! the window. Only the external human answer is supplied by this test.
use super::*;
use crate::job::LINUX_PIN;
use serde_json::json;
use std::{env, fs};

fn draw(studio: &mut Studio, ctx: &Context, width: f32) {
    let mut reduce = true;
    let screen_rect = Some(rect(0., 0., width, 766.));
    let output = ctx.run(
        RawInput {
            screen_rect,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                assert!(!studio.ui(ui, &mut reduce));
            });
        },
    );
    assert!(!output.shapes.is_empty());
}
fn finish(studio: &mut Studio, ctx: &Context, a: Action) {
    studio.start(ctx, a);
    let deadline = Instant::now() + Duration::from_secs(200);
    while studio.pending.is_some() {
        assert!(Instant::now() < deadline);
        draw(studio, ctx, 1320.);
        thread::sleep(Duration::from_millis(25));
    }
    assert!(studio.notice.is_empty(), "{}", studio.notice);
    draw(studio, ctx, 980.);
}
#[test]
fn ordinary_draft_file_selection_and_check_editor() {
    let wd = tempfile::tempdir().unwrap();
    let root = wd.path().join("Shelf");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("shelf.js"),
        "export function pages(a) {return a;}\r\n",
    )
    .unwrap();
    fs::write(root.join("custom.json"), "{}\n").unwrap();
    let mut d = Draft::new(&Options {
        folder: Some(root),
        ..Default::default()
    });
    d.open(false).unwrap();
    assert!(d.files.is_empty());
    d.select("shelf.js").unwrap();
    d.select("custom.json").unwrap();
    d.editable.insert("shelf.js".into());
    d.goal = "Handle empty pages gracefully.".into();
    d.module = "shelf.js".into();
    d.function = "pages".into();
    d.inputs = ["[2]".into(), "2".into(), "[-1]".into(), "0".into()];
    d.pair().unwrap();
    assert_eq!(d.document().unwrap()["checks"][0]["protected"], true);
    d.select("shelf.js").unwrap();
    assert!(d.document().is_err());
    let legacy = wd.path().join(".kryzz-evolution");
    fs::create_dir(&legacy).unwrap();
    assert!(owner::directory(&legacy).is_err());
}
#[test]
fn small_and_wide_workspace_and_new_session_confirmation() {
    let ctx = Context::default();
    crate::style(&ctx);
    let mut app = Studio::new(&Options::default());
    assert_eq!(app.page, Page::Project);
    assert!(app.skills.offer);
    for width in [700., 980., 1320., 1560.] {
        for (page, _, _) in NAV {
            if page != Page::Skills {
                app.visit(page);
                draw(&mut app, &ctx, width);
            }
        }
    }
    app.replace_session = true;
    draw(&mut app, &ctx, 1320.);
    assert!(app.replace_session && app.session.is_none());
}
#[test]
#[ignore = "requires the pinned .3 Rust CLI, Linux helper, trusted builder and verifier images"]
fn real_multifile_project_prompt_check_reopen_export_and_rollback() {
    let ctx = Context::default();
    crate::style(&ctx);
    let wd = tempfile::tempdir().unwrap();
    let root = wd.path().join("Local parking");
    let home = wd.path().join(".kryzz-native");
    let legacy = wd
        .path()
        .join(".kryzz-evolution/project-garage/state.sqlite");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(&legacy, b"legacy-sentinel").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    let original = "export function cost(n) {\n  return n;\n}\n";
    fs::write(root.join("src/rate.js"), original).unwrap();
    fs::write(root.join("index.html"), "<output>0</output>\n").unwrap();
    fs::write(root.join("notes.txt"), "excluded-private-sentinel").unwrap();
    let mut app = Studio::new(&Options {
        rust_cli: Some(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap().into()),
        rust_sha256: Some(LINUX_PIN.into()),
        rust_home: Some(home),
        folder: Some(root.clone()),
        project: Some("garage".into()),
        grader: Some(env::var("KRYZZ_TEST_DOCKER_IMAGE").unwrap()),
        engine: Some(env::var_os("KRYZZ_TEST_NATIVE_ENGINE").unwrap().into()),
        ..Default::default()
    });
    assert!(app.draft.startup.as_ref().unwrap().legacy);
    app.skills.offer = false;
    let d = &mut app.draft;
    d.open(false).unwrap();
    d.select("index.html").unwrap();
    d.browse("src".into()).unwrap();
    d.select("src/rate.js").unwrap();
    d.editable.extend(d.files.keys().cloned());
    d.goal =
        "Keep ordinary costs, clamp a negative charge to zero and add a USD label to the page."
            .into();
    d.module = "src/rate.js".into();
    d.function = "cost".into();
    d.inputs = ["[4]".into(), "4".into(), "[-4]".into(), "0".into()];
    d.pair().unwrap();
    let mut checks = owner::parse(&d.checks).unwrap();
    checks.as_array_mut().unwrap().push(json!({"kind":"contains","id":"currency","file":"index.html","text":"USD","signal":"render","protected":false}));
    d.checks = checks.to_string();
    let scope = d.selection().unwrap();
    finish(&mut app, &ctx, Action::Open(scope.clone()));
    assert!(app.session.is_none());
    let confirm = app.sheet.take().unwrap();
    assert!(matches!(confirm, Action::Freeze(_)));
    finish(&mut app, &ctx, confirm);
    let s = app.session.clone().unwrap();
    assert!(!s.packet.contains("excluded-private-sentinel") && !s.packet.contains("currency"));
    let packet = owner::parse(&s.packet).unwrap();
    assert_eq!(
        packet["task"]["steps"].as_array().unwrap().last().unwrap(),
        &scope.prompt
    );
    let mut diagnostic = app.draft.helper.clone();
    finish(
        &mut app,
        &ctx,
        Action::Inspect(s.clone(), diagnostic.clone()),
    );
    assert!(app.native.iter().any(|line| line.contains("7 reconciled")));
    diagnostic.image = env::var("KRYZZ_TEST_ENGINE_IMAGE").unwrap();
    finish(&mut app, &ctx, Action::Inspect(s.clone(), diagnostic));
    assert!(app
        .native
        .iter()
        .any(|line| line.contains("Sandbox live support")));
    let reply=json!({"ticket":s.ticket,"changes":[{"path":"src/rate.js","content":"export function cost(n) {\n  return Math.max(0, n);\n}\n"},{"path":"index.html","content":"<output>0</output> USD\n"}]}).to_string();
    finish(&mut app, &ctx, Action::Validate(s.clone(), reply));
    let check = Action::Check(app.session.clone().unwrap(), app.draft.grader.clone());
    finish(&mut app, &ctx, check);
    assert_eq!(app.page, Page::Review);
    let r = app.review.clone().unwrap();
    assert!(r.passed() && r.report["checks"].as_object().unwrap().len() == 4);
    assert!(r.diff.contains("index.html") && r.diff.contains("src/rate.js"));
    assert_eq!(app.diagram.stages[2].state, State::Waiting);
    assert_eq!(
        fs::read_to_string(root.join("src/rate.js")).unwrap(),
        original
    );
    let session_owner = s.dir.join("owner.json");
    app.reset();
    app.draft.manifest = display(&session_owner);
    app.draft.open(true).unwrap();
    let reopened = app.draft.selection().unwrap();
    finish(&mut app, &ctx, Action::Reopen(reopened, s.dir));
    assert_eq!(r.pin(), app.review.as_ref().unwrap().pin());
    let out = wd.path().join("Approved");
    finish(
        &mut app,
        &ctx,
        Action::Export(r.clone(), out.clone(), r.pin()),
    );
    assert_eq!(app.diagram.stages[2].state, State::Complete);
    assert!(fs::read_to_string(out.join("index.html"))
        .unwrap()
        .contains("USD"));
    assert!(!out.join("notes.txt").exists());
    let restored = wd.path().join("Originals");
    finish(&mut app, &ctx, Action::Restore(r, restored.clone()));
    for name in scope.files.keys() {
        assert_eq!(
            fs::read(root.join(name)).unwrap(),
            fs::read(restored.join(name)).unwrap()
        );
    }
    assert_eq!(fs::read(&legacy).unwrap(), b"legacy-sentinel");
}

#[test]
fn owner_example_is_preserved_and_separate_from_plain_direction() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Example");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("price.js"),
        "export function total(x) { return x; }\n",
    )
    .unwrap();
    let mut d = Draft::new(&Options {
        folder: Some(root),
        ..Default::default()
    });
    d.open(false).unwrap();
    d.select("price.js").unwrap();
    d.editable.insert("price.js".into());
    d.goal = "Show a price such as $5.00.".into();
    d.module = "price.js".into();
    d.function = "total".into();
    d.inputs = ["[0]".into(), "0".into(), "[-1]".into(), "0".into()];
    d.pair().unwrap();
    let original = d.document().unwrap();
    let plan = dir.path().join("example.json");
    fs::write(&plan, original.to_string()).unwrap();
    d.manifest = display(&plan);
    d.open(true).unwrap();
    assert!(d.goal.is_empty());
    assert!(owner::direction(&d.objective).unwrap_err().contains('$'));
    assert!(owner::direction("Use a short sentence.").is_ok());
    d.goal = "Display the price in dollars.".into();
    assert_eq!(d.document().unwrap()["goal"], original["goal"]);
    d.manifest.clear();
    d.open(false).unwrap();
    assert!(d.goal.is_empty() && d.objective.is_empty() && d.checks == "[]");
}

#[test]
#[ignore = "requires the published Rust .3 CLI"]
fn matched_rust_demo_remains_separate_from_project_work() {
    use crate::bridge::Action as Demo;
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join(".kryzz-native");
    let app = crate::app::Workbench::new(
        Options {
            project: Some("storefront".into()),
            rust_cli: Some(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap().into()),
            rust_sha256: Some(LINUX_PIN.into()),
            rust_home: Some(home.clone()),
            ..Default::default()
        },
        &Context::default(),
    );
    assert!(app.cli.is_native());
    assert_eq!(app.cli.project, "retry-lab");
    let load = app.cli.execute(Demo::Load, |_| Ok(())).unwrap();
    assert_eq!(load.version, crate::job::RUST_RELEASE);
    let first = app.cli.execute(Demo::Run, |_| Ok(())).unwrap();
    assert_eq!(first.state(), "eligible");
    assert!(!first.active());
    assert!(!home.join("project-storefront").exists());
}
