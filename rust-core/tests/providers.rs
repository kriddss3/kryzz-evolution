//! Reference digests use compact sorted JSON from v0.4 directory() and
//! profile(). The static provider descriptions contain no account data.
use clap::Parser;
use kryzz_core::{
    digest,
    engine::{plan, Engine, EngineAdapter, EngineRequest, Offline, Search, SkillCatalog},
    gate, learning,
    providers::{
        catalog, client_preset, configure, registry, routes, Filter, Role, Route, RouteArgs, Via,
    },
    suite::Suite,
    work::{self, Budget},
    Project,
};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Parser)]
struct Settings {
    #[command(flatten)]
    route: RouteArgs,
}

fn settings(args: &[&str]) -> RouteArgs {
    Settings::parse_from(std::iter::once("route").chain(args.iter().copied())).route
}

fn resolve(args: &[&str]) -> Route {
    Route::resolve(settings(args)).unwrap()
}

#[test]
fn directory_matches_v04_including_display_text_and_service_order() {
    let all = catalog(&Filter::default()).unwrap();
    assert_eq!(all["count"], 41);
    assert_eq!(
        digest(&all),
        "50c5afd3d56d9ba68ea3e3c1f5d66692cf854ab4e5c0d0f1a86dfc6180a7b06d"
    );
    let additions = catalog(&Filter {
        new: true,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        digest(&additions),
        "a6e24f190c0d16dda2c8290a3917bb7bf84543e61ec562e0bc0d9efe7dcf5749"
    );
    for role in Role::ALL {
        for via in [Via::Api, Via::Opencode] {
            let rows = catalog(&Filter {
                new: true,
                via: Some(via),
                role: Some(role),
                query: None,
            })
            .unwrap();
            assert_eq!(rows["count"], 31);
        }
    }
    let open = catalog(&Filter {
        via: Some(Via::Opencode),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(open["count"], 33);
    assert_eq!(
        digest(&open),
        "5fa529cf43b1b882396454a6f75c7864a479c83fd84056a4164dcd1b4c12dd6c"
    );
}

#[test]
fn directory_prefers_exact_ids_and_filters_before_search() {
    for (term, expected) in [
        ("  KIMI ", "moonshot"),
        ("GLM", "zai"),
        ("claude", "claude"),
        ("ſolar", "upstage"),
    ] {
        let rows = catalog(&Filter {
            query: Some(term.into()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(rows["count"], 1);
        assert_eq!(rows["providers"][0]["id"], expected);
    }
    for (term, via, role) in [
        ("openrouter", Some(Via::Opencode), None),
        ("gemini", Some(Via::Cli), None),
        ("rules", None, Some(Role::Build)),
        ("manual", None, Some(Role::Critic)),
        ("alibaba", Some(Via::Api), None),
        ("missing", None, None),
    ] {
        let rows = catalog(&Filter {
            query: Some(term.into()),
            via,
            role,
            new: false,
        })
        .unwrap();
        assert_eq!(rows["count"], 0);
    }
}

#[test]
fn all_documented_role_profiles_match_v04() {
    let mut profiles = Vec::new();
    for p in registry() {
        for role in &p.roles {
            let mut args = vec![role.name(), &p.id];
            match p.id.as_str() {
                "rules" | "manual" => {}
                "native" => args.push("deepseek/demo"),
                "opencode" => args.push("local/demo"),
                _ => args.push("demo"),
            }
            profiles.push(resolve(&args));
            if p.via.contains(&Via::Opencode) {
                profiles.push(resolve(&[
                    role.name(),
                    "opencode",
                    &format!("{}/demo", p.id),
                ]));
            }
        }
    }
    assert_eq!(profiles.len(), 215);
    assert_eq!(
        digest(&profiles),
        "35ff4dc30acc604a741ba26f8f7d1a94d332536e8c7757b351845d8c2cf4fab2"
    );
}

#[test]
fn routes_survive_reopening_without_permission_or_account_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::open(dir.path(), "routing").unwrap();
    let defaults = routes(&p).unwrap();
    assert_eq!(
        digest(&defaults),
        "2ddb183fad51a0d39edeae7a9d2b1a689ada9fb91f926cda3d5bfce2ba2b1669"
    );
    assert_eq!(
        client_preset(&defaults["build"]).unwrap(),
        json!({"mode":"manual","model":"operator"})
    );
    assert!(plan(&defaults, 0).unwrap().invocations.is_empty());
    let model =
        "fireworks/accounts/sample-publisher-team/models/sample-family.demo-chat-0123456789";
    configure(&mut p, &settings(&["build", "opencode", model])).unwrap();
    configure(
        &mut p,
        &settings(&["critic", "local", "dev", "--port", "12345"]),
    )
    .unwrap();
    configure(
        &mut p,
        &settings(&[
            "reviewer", "gemini", "demo", "--tokens", "6000", "--output", "350",
        ]),
    )
    .unwrap();
    let p = Project::open(dir.path(), "routing").unwrap();
    let selected = routes(&p).unwrap();
    assert_eq!(selected["build"]["model"], model);
    assert_eq!(selected["critic"]["port"], 12345);
    assert_eq!(selected["reviewer"]["output"], 350);
    assert!(!selected.to_string().contains("allow"));
    assert!(!selected.to_string().contains("credential"));
    assert!(client_preset(&selected["build"]).is_err());
    assert!(plan(&selected, 2).is_err());
    let planned = plan(&selected, 3).unwrap();
    assert!(planned.requires_spend);
    assert_eq!(planned.invocations[0].route.service(), "fireworks");
    assert_eq!(planned.invocations[0].engine, Engine::StructuredOpenCode);
    assert_eq!(
        routes(&Project::open(dir.path(), "other").unwrap()).unwrap(),
        defaults
    );
    p.set_stop(true).unwrap();
    let mut stopped = Project::open(dir.path(), "routing").unwrap();
    assert!(configure(&mut stopped, &settings(&["build", "manual"])).is_err());
    assert_eq!(routes(&stopped).unwrap(), selected);
}

#[test]
fn unknown_services_implicit_models_and_sensitive_input_are_blocked() {
    for model in [
        "deepseek",
        "deepseek/",
        "deepseek//r",
        "deepseek/auto:x",
        "deepseek/x/../y",
        "deepseek/--flag",
        "deepseek/a/",
        "openrouter/vendor/name",
        "zai/auto",
        "zai/http://server",
        "deepseek/agent?key",
        "custom/model",
        "local/qwen:CLOUD",
        "local/a/b/c/d/e/f/g/h/i",
        "local/auto-router",
        "local/test:AUTO-route",
    ] {
        assert!(Route::resolve(settings(&["critic", "opencode", model])).is_err());
    }
    for prefix in ["nvapi-", "gsk_", "AIza", "xai-", "csk-", "sk-"] {
        let fake = format!("{prefix}{}", "a".repeat(28));
        let error = Route::resolve(settings(&["critic", "deepseek", &fake])).unwrap_err();
        assert!(!error.to_string().contains(&fake));
    }
    for args in [
        &["build", "script", "demo"][..],
        &["critic", "manual", "user"],
        &["reviewer", "alibaba", "demo"],
        &["build", "rules"],
        &["critic", "rules", "other"],
        &["build", "claude", "a"],
        &["build", "codex", "vendor/demo"],
        &["build", "local", "demo", "--port", "22"],
        &["build", "local", "demo", "--seconds", "91"],
        &["build", "local", "demo", "--tokens", "5"],
        &["build", "local", "demo", "--output", "8193"],
        &["build", "local", "demo", "--tokens", "100001"],
        &["build", "local", "demo", "--seconds", "0"],
        &[
            "build",
            "alibaba",
            "demo",
            "--endpoint",
            "https://other.invalid",
        ],
    ] {
        assert!(Route::resolve(settings(args)).is_err());
    }
    for row in registry().iter().filter(|r| r.new) {
        for (flag, value) in [("--port", "12345"), ("--endpoint", "https://other.invalid")] {
            assert!(Route::resolve(settings(&["reviewer", &row.id, "demo", flag, value])).is_err());
        }
    }
}

#[test]
fn malformed_persisted_settings_cannot_fall_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::open(dir.path(), "routes").unwrap();
    let initial = routes(&p).unwrap();
    for (field, bad) in [
        ("role", json!("critic")),
        ("provider", json!("missing")),
        ("allow_spend", json!(true)),
        ("tokens", json!(true)),
        ("model", Value::Null),
    ] {
        p.data["routes"] = initial.clone();
        p.data["routes"]["build"][field] = bad;
        assert!(routes(&p).is_err());
        assert!(plan(&p.data["routes"], 3).is_err());
    }
    p.data["routes"] = initial;
    p.data["routes"]["extra"] = json!({});
    assert!(routes(&p).is_err());
    assert!(plan(&p.data["routes"], 3).is_err());
}

#[test]
fn interactive_preset_uses_only_fixed_endpoints() {
    let legacy = "https://coding-intl.dashscope.aliyuncs.com/v1";
    let route = resolve(&["build", "alibaba", "demo", "--endpoint", legacy]);
    assert_eq!(
        client_preset(&json!(route)).unwrap(),
        json!({"mode":"interactive-only","model":"demo","base_url":legacy})
    );
}

#[test]
fn adapter_only_sees_approved_in_budget_function_lessons() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::open(dir.path(), "bridge").unwrap();
    let suite = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/labels.json");
    Suite::register(&mut p, &suite, true).unwrap();
    let run = work::run(
        &mut p,
        &suite,
        "page",
        &mut Budget::offline("fixture", 1).unwrap(),
        Default::default(),
        None,
    )
    .unwrap();
    let proposal =
        learning::review(&mut p, run["id"].as_str().unwrap(), None, None, None, None).unwrap();
    let id = proposal["id"].as_str().unwrap();
    gate::compare(
        &mut p,
        &suite,
        id,
        &mut Budget::offline("fixture", 14).unwrap(),
        false,
    )
    .unwrap();
    let tags = ["text".to_string()];
    assert!(p.approved_for(&tags, 512).unwrap().is_empty());
    learning::approve(&mut p, id).unwrap();
    let mut p = Project::open(dir.path(), "bridge").unwrap();
    let refs = p.approved_for(&tags, 512).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].key, "word-joins");
    assert_eq!(refs[0].version, 1);
    let selected = work::search(&p, &json!(tags), 512, false).unwrap();
    assert_eq!(refs[0].content_sha256, digest(&selected["matches"][0]));
    assert!(p.approved_for(&tags, 1).unwrap().is_empty());
    assert!(p.approved_for(&["absent".into()], 512).unwrap().is_empty());
    learning::rollback(&mut p, "word-joins", None).unwrap();
    assert!(p.approved_for(&tags, 512).unwrap().is_empty());
}

#[test]
fn budget_counts_local_and_refuses_execution_even_with_search_selected() {
    let dir = tempfile::tempdir().unwrap();
    let mut selected = routes(&Project::open(dir.path(), "safety").unwrap()).unwrap();
    selected["build"] = json!(resolve(&["build", "opencode", "local/demo"]));
    assert!(plan(&selected, 0).is_err());
    assert!(plan(&selected, 4).is_err());
    let planned = plan(&selected, 1).unwrap();
    assert!(!planned.requires_spend);
    let job = &planned.invocations[0];
    assert_eq!(job.engine, Engine::StructuredOpenCode);
    job.route.check_usage(19904, 4096, Duration::ZERO).unwrap();
    assert!(job.route.check_usage(19905, 4096, Duration::ZERO).is_err());
    assert!(job.route.check_usage(1, 4097, Duration::ZERO).is_err());
    assert!(job.route.check_usage(u32::MAX, 1, Duration::ZERO).is_err());
    assert!(job
        .route
        .check_usage(1, 1, Duration::from_secs(60))
        .is_err());
    for search in [
        Search::Disabled,
        Search::ParallelWeb,
        Search::ParallelImages,
    ] {
        let request = EngineRequest {
            invocation: job,
            public_packet: b"{}",
            reply_schema: &json!({}),
            skills: &[],
            search,
        };
        assert!(Offline
            .run(request, &mut |_| panic!("no engine events expected"))
            .is_err());
    }
}
