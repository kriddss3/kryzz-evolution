//! Drive the same nonblocking worker, egui frame and approval sheet used by
//! the window. Only the external human answer is supplied by this test.
use super::*;
#[cfg(target_os = "linux")]
#[path = "loopback.rs"]
mod loopback;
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
#[ignore = "requires the pinned .5 Rust CLI, Linux helper, trusted builder and verifier images"]
fn real_multifile_project_prompt_check_reopen_export_and_rollback() {
    let ctx = Context::default();
    ctx.enable_accesskit();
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
    assert!(matches!(app.sheet, Some(Action::Freeze(_))));
    click_label(&mut app, &ctx, "Create snapshot");
    await_operation(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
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
    click_label(&mut app, &ctx, "Run independent checks");
    assert!(matches!(app.sheet, Some(Action::Check(..))));
    click_label(&mut app, &ctx, "Run verifier");
    await_operation(&mut app, &ctx);
    assert!(app.notice.is_empty(), "{}", app.notice);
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
#[ignore = "requires the reviewed Rust .5 CLI"]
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

#[test]
fn api_picker_requires_capabilities_and_never_carries_over_a_model() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    crate::style(&ctx);
    let mut app = Studio::new(&Options::default());
    app.skills.offer = false;
    app.visit(Page::Builder);
    let labels = |app: &mut Studio| {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(rect(0., 0., 1320., 826.)),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    assert!(!app.ui(ui, &mut true));
                });
            },
        );
        out.platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
            .collect::<Vec<_>>()
            .join(" ")
    };
    app.draft.startup = Err("No CLI".into());
    assert!(app.draft.choose_route(Route::OpenRouter).is_err());
    let unavailable = labels(&mut app);
    assert!(unavailable.contains("Manual handoff") && !unavailable.contains("OpenRouter"));
    app.draft.startup = Ok(crate::paired::Info {
        companion: false,
        legacy: false,
        direct: true,
        codex: true,
    });
    app.draft.choose_route(Route::OpenRouter).unwrap();
    assert!(app.draft.model.is_empty());
    app.draft.model = "vendor/model-id".into();
    let available = labels(&mut app);
    assert!(available.contains("OPENROUTER_API_KEY") && available.contains("DeepSeek"));
    assert!(available.contains("Billed by provider") && available.contains("vendor/model-id"));
    app.draft.choose_route(Route::DeepSeek).unwrap();
    assert!(app.draft.model.is_empty());
    app.draft.choose_route(Route::Manual).unwrap();
    assert_eq!(app.draft.model, "operator");
    assert!(!labels(&mut app).contains("OPENROUTER_API_KEY"));
    assert!(app.pending.is_none() && app.session.is_none());
}

fn frame_at(app: &mut Studio, ctx: &Context, events: Vec<Event>) -> Vec<(String, Pos2)> {
    let out = ctx.run(
        RawInput {
            screen_rect: Some(rect(0., 0., 1320., 826.)),
            events,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                assert!(!app.ui(ui, &mut true));
            });
        },
    );
    out.platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .filter_map(|(_, n)| {
            let label = n.label()?.to_owned();
            let b = n.bounds()?;
            Some((
                label,
                pos2(((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32),
            ))
        })
        .collect()
}

fn click_label(app: &mut Studio, ctx: &Context, label: &str) {
    for _ in 0..3 {
        frame_at(app, ctx, vec![]);
    }
    let nodes = frame_at(app, ctx, vec![]);
    let pos = nodes
        .iter()
        .rev()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("Missing {label}. Page {:?}. {}", app.page, app.notice))
        .1;
    frame_at(app, ctx, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame_at(
            app,
            ctx,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
}

#[test]
fn provider_buttons_and_manual_selection_work_through_pointer_input() {
    let mut app = Studio::new(&Options::default());
    app.skills.offer = false;
    let ctx = Context::default();
    ctx.enable_accesskit();
    crate::style(&ctx);
    app.visit(Page::Builder);
    app.draft.startup = Ok(crate::paired::Info {
        companion: false,
        legacy: false,
        direct: true,
        codex: true,
    });
    for route in [
        Route::OpenRouter,
        Route::DeepSeek,
        Route::OpenAi,
        Route::Alibaba,
        Route::Manual,
    ] {
        click_label(&mut app, &ctx, route.title());
        assert_eq!(app.draft.route, route);
        assert!(app.pending.is_none() && app.session.is_none());
    }
}

fn await_operation(app: &mut Studio, ctx: &Context) {
    let deadline = Instant::now() + Duration::from_secs(240);
    while app.pending.is_some() {
        assert!(Instant::now() < deadline, "UI timed out in {}", app.status);
        draw(app, ctx, 1320.);
        thread::sleep(Duration::from_millis(22));
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "Private loopback-only TLS companion build required. No provider credentials."]
fn loopback_https_one_approved_project_request_and_independent_grading() {
    use loopback::{Case, Endpoint};
    // A separate local test build substitutes the core test transport. Never send
    // any test request with the production executable, even under --include-ignored.
    let cli = std::path::PathBuf::from(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap());
    assert!(
        fs::read(&cli)
            .unwrap()
            .windows(b"synthetic-bearer-for-loopback-only".len())
            .any(|b| b == b"synthetic-bearer-for-loopback-only"),
        "Requires the test transport binary"
    );
    for (case, route, model) in [
        (
            Case::Good,
            Route::OpenRouter,
            "openai/gpt-4.1-mini-2025-04-14",
        ),
        (Case::Rejected, Route::DeepSeek, "deepseek-v4-flash"),
        (Case::Stall, Route::OpenAi, "gpt-4.1-mini-2025-04-14"),
        (
            Case::BadAnswer,
            Route::OpenRouter,
            "openai/gpt-4.1-mini-2025-04-14",
        ),
        (Case::FailedCheck, Route::DeepSeek, "deepseek-v4-flash"),
        (Case::Good, Route::OpenAi, "gpt-4.1-mini-2025-04-14"),
    ] {
        assert!(
            env::var(route.key_name().unwrap()).is_ok_and(|v| v == "offline-test-variable-only")
        );
        eprintln!("TEST CASE {case:?} {}", route.title());
        let endpoint = Endpoint::start(case);
        let ctx = Context::default();
        ctx.enable_accesskit();
        crate::style(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join(".kryzz-native");
        let legacy = tmp
            .path()
            .join(".kryzz-evolution/project-meter/state.sqlite");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, b"legacy-sentinel").unwrap();
        let root = tmp.path().join("City parking");
        fs::create_dir_all(root.join("src")).unwrap();
        let original = "export function cost(n) {\n  return n;\n}\n";
        fs::write(root.join("src/rate.js"), original).unwrap();
        fs::write(root.join("index.html"), "<output>0</output>\n").unwrap();
        fs::write(root.join("site.css"), "output { font-weight: bold; }\n").unwrap();
        fs::write(root.join("notes.txt"), "excluded-private-sentinel").unwrap();
        let mut app = Studio::new(&Options {
            rust_cli: Some(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap().into()),
            rust_sha256: Some(LINUX_PIN.into()),
            rust_home: Some(home.clone()),
            folder: Some(root.clone()),
            project: Some("meter".into()),
            grader: Some(env::var("KRYZZ_TEST_DOCKER_IMAGE").unwrap()),
            ..Default::default()
        });
        app.skills.offer = false;
        assert!(app.draft.startup.as_ref().unwrap().legacy);
        assert!(app.draft.direct_available());
        let d = &mut app.draft;
        d.open(false).unwrap();
        d.select("index.html").unwrap();
        d.select("site.css").unwrap();
        d.browse("src".into()).unwrap();
        d.select("src/rate.js").unwrap();
        d.editable
            .extend(["index.html".to_string(), "src/rate.js".to_string()]);
        d.goal =
            "Keep ordinary costs, clamp negative charges to zero and add a USD label to the page."
                .into();
        d.module = "src/rate.js".into();
        d.function = "cost".into();
        d.inputs = ["[3]".into(), "3".into(), "[-2]".into(), "0".into()];
        d.pair().unwrap();
        let mut checks = owner::parse(&d.checks).unwrap();
        checks.as_array_mut().unwrap().push(
            json!({"kind":"contains","id":"sealed-money","file":"index.html",
            "text":"USD","signal":"render","protected":false}),
        );
        d.checks = checks.to_string();
        app.visit(Page::Builder);
        click_label(&mut app, &ctx, route.title());
        app.draft.model = model.into();
        let selection = app.draft.selection().unwrap();
        assert_eq!(selection.engine.provider, route.id());
        finish(&mut app, &ctx, Action::Open(selection.clone()));
        assert!(matches!(app.sheet, Some(Action::Freeze(_))));
        click_label(&mut app, &ctx, "Create snapshot");
        await_operation(&mut app, &ctx);
        assert!(app.notice.is_empty(), "{}", app.notice);
        let frozen = app.session.clone().unwrap();
        assert!(endpoint.received.try_recv().is_err());
        click_label(&mut app, &ctx, "Review API charge");
        assert!(matches!(app.sheet, Some(Action::Send(_))));
        click_label(&mut app, &ctx, "Cancel");
        assert!(app.pending.is_none() && app.sheet.is_none());
        assert!(endpoint.received.try_recv().is_err());
        click_label(&mut app, &ctx, "Review API charge");
        click_label(
            &mut app,
            &ctx,
            "I approve sharing these files and paying for one request.",
        );
        assert!(endpoint.received.try_recv().is_err());
        click_label(&mut app, &ctx, "Approve and send once");
        let until = Instant::now() + Duration::from_secs(90);
        let body = loop {
            if let Ok(body) = endpoint.received.try_recv() {
                break body;
            }
            draw(&mut app, &ctx, 1320.);
            assert!(
                Instant::now() < until && app.pending.is_some(),
                "Waiting for local request. {} {}",
                app.status,
                app.notice
            );
            thread::sleep(Duration::from_millis(22));
        };
        assert_eq!(body, owner::parse(&frozen.transport).unwrap());
        let raw = body.to_string();
        for forbidden in [
            "excluded-private-sentinel",
            "sealed-money",
            "project-meter",
            "legacy-sentinel",
            "owner.json",
            "City parking",
            "UNTRUSTED_PROVIDER_ERROR",
        ] {
            assert!(!raw.contains(forbidden));
        }
        assert!(
            raw.contains("site.css") && raw.contains("src/rate.js") && raw.contains("index.html")
        );
        assert!(raw.contains(&selection.prompt));
        assert_eq!(body["model"], selection.engine.model);
        if matches!(case, Case::Stall) {
            assert!(app.pending.as_ref().unwrap().stop_allowed);
            app.pending
                .as_ref()
                .unwrap()
                .cancel
                .store(true, Ordering::Release);
        }
        await_operation(&mut app, &ctx);
        assert!(!app.notice.contains("UNTRUSTED_PROVIDER_ERROR"));
        assert!(app.exported.is_none());
        if matches!(case, Case::Good | Case::FailedCheck) {
            assert!(app.notice.is_empty(), "{}", app.notice);
            // The keyless launch path reads the same result directory from a
            // separate send. Check the receipt and bytes again from a fresh UI
            // state without issuing a second request.
            if matches!(case, Case::Good) && route == Route::OpenAi {
                let proposed = app.session.as_ref().unwrap().proposed_diff.clone();
                app.session = Some(frozen.clone());
                finish(&mut app, &ctx, Action::ImportProposal(frozen.clone()));
                assert_eq!(app.session.as_ref().unwrap().proposed_diff, proposed);
                assert!(endpoint.received.try_recv().is_err());
            }
            if app.review.is_none() {
                click_label(&mut app, &ctx, "Run independent checks");
                click_label(&mut app, &ctx, "Run verifier");
                await_operation(&mut app, &ctx);
            }
            assert!(app.notice.is_empty(), "{}", app.notice);
            let r = app.review.clone().unwrap();
            assert_eq!(r.passed(), matches!(case, Case::Good));
            assert_eq!(r.report["checks"].as_object().unwrap().len(), 4);
            assert!(r.diff.contains("src/rate.js") && r.diff.contains("index.html"));
            assert!(!r.diff.contains("site.css"));
            assert_eq!(app.diagram.stages[2].state, State::Waiting);
            if r.passed() {
                app.reset();
                app.draft.manifest = display(&frozen.dir.join("owner.json"));
                app.draft.open(true).unwrap();
                let reopened = app.draft.selection().unwrap();
                finish(&mut app, &ctx, Action::Reopen(reopened, frozen.dir.clone()));
                assert_eq!(app.review.as_ref().unwrap().pin(), r.pin());
                let approved = tmp.path().join("Approved output");
                finish(
                    &mut app,
                    &ctx,
                    Action::Export(r.clone(), approved.clone(), r.pin()),
                );
                assert!(!approved.join("notes.txt").exists());
                assert!(fs::read_to_string(approved.join("index.html"))
                    .unwrap()
                    .contains("USD"));
                let restored = tmp.path().join("Restored");
                finish(&mut app, &ctx, Action::Restore(r, restored.clone()));
                for name in selection.files.keys() {
                    assert_eq!(
                        fs::read(root.join(name)).unwrap(),
                        fs::read(restored.join(name)).unwrap()
                    );
                }
            } else {
                assert!(matches!(
                    app.diagram.stages[1].state,
                    State::Failed(Failure::Check)
                ));
                let out = tmp.path().join("Blocked");
                app.start(&ctx, Action::Export(r.clone(), out.clone(), r.pin()));
                await_operation(&mut app, &ctx);
                assert!(!app.notice.is_empty() && !out.exists());
            }
        } else {
            assert!(!app.notice.is_empty() && app.review.is_none() && app.exported.is_none());
            assert!(app.consumed);
        }
        assert!(endpoint.received.try_recv().is_err());
        assert_eq!(fs::read(legacy).unwrap(), b"legacy-sentinel");
        assert_eq!(
            fs::read_to_string(root.join("src/rate.js")).unwrap(),
            original
        );
        assert_eq!(
            fs::read_to_string(root.join("index.html")).unwrap(),
            "<output>0</output>\n"
        );
    }
}

#[cfg(target_os = "linux")]
#[path = "codex_tests.rs"]
mod codex_tests;
