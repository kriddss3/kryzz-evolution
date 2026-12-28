//! Exercise the executable exactly as a desktop client would. No inherited credentials.
use serde_json::{Value as V, json};
use std::{
    io::{BufRead, Write},
    process::{Command, Stdio},
};
fn engine() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_kryzz-native-engine"));
    c.env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    for k in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    c
}
fn call(args: &[&str], body: &[u8], expected: i32) -> Vec<V> {
    let mut child = engine().args(args).spawn().unwrap();
    if !body.is_empty() {
        child.stdin.take().unwrap().write_all(body).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.stderr.is_empty());
    let rows = output
        .stdout
        .lines()
        .map(|x| serde_json::from_str::<V>(&x.unwrap()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "last error {:?}",
        rows.last().and_then(|r| r.get("error"))
    );
    assert!(!rows.is_empty());
    rows
}
fn research_cases() -> V {
    serde_json::from_slice(include_bytes!("../contracts/parallel.contract.json")).unwrap()
}
#[test]
fn help_and_version() {
    for arg in ["--version", "--help"] {
        let output = engine().arg(arg).output().unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains(env!("CARGO_PKG_VERSION"))
        );
    }
}
#[test]
fn no_default_action_or_external_program() {
    for opts in [
        &[][..],
        &["unknown"],
        &["run"],
        &["demo", "--image", "latest"],
        &["run", "--command", "other"],
        &["replay", "--allow-live"],
    ] {
        let v = &call(opts, &[], 2)[0];
        assert_eq!(v["schema"], "kryzz.error/v1");
        assert!(v.get("reply").is_none());
    }
    let catalog = &call(&["catalog"], &[], 0)[0];
    assert_eq!(catalog["build"].as_array().unwrap().len(), 3);
    assert_eq!(catalog["automatic_fallback"], false);
}
#[test]
fn dry_runs_match_both_exact_public_request_bodies() {
    for k in ["images", "web"] {
        let q = &research_cases()[k]["request"];
        let r = &call(&["research", k, "--dry-run"], q.to_string().as_bytes(), 0)[0];
        assert_eq!(&r["request"], q);
        assert_eq!(r["calls"], 0);
        assert!(
            r["endpoint"]
                .as_str()
                .unwrap()
                .starts_with("https://api.parallel.ai/")
        );
    }
}
#[test]
fn every_search_opt_in_mandatory_no_key_fallback() {
    let q = research_cases()["web"]["request"].to_string();
    let args = [
        "research",
        "web",
        "--allow-live",
        "--allow-spend",
        "--allow-search",
        "--max-search-calls",
        "1",
    ];
    for i in 2..=4 {
        let mut bad = args.to_vec();
        bad.remove(i);
        assert_eq!(call(&bad, &[], 2)[0]["error"], "search_consent_required");
    }
    let mut bad = args;
    bad[6] = "2";
    assert_eq!(call(&bad, &[], 2)[0]["error"], "search_consent_required");
    let failure = &call(&args, q.as_bytes(), 2)[0];
    assert_eq!(failure["error"], "missing_selected_api_variable");
}
#[test]
fn invalid_frames_and_payloads_never_echo_input() {
    for text in [
        r#"{"objective":"sample-redaction","objective":"next"}"#,
        r#"{"private":"sample-redaction"}"#,
        "sample-redaction",
    ] {
        let r = &call(&["research", "web", "--dry-run"], text.as_bytes(), 2)[0];
        assert!(!r.to_string().contains("sample-redaction"));
    }
}
#[test]
fn jsonl_feed_joins_without_content_or_fabricated_children() {
    let frames = call(&["replay", "--events"], &[], 0);
    let result = frames.last().unwrap();
    assert_eq!(result["status"], "simulated_protocol");
    assert_eq!(result["approved"], false);
    for (i, row) in frames[..frames.len() - 1].iter().enumerate() {
        assert_eq!(row["schema"], "kryzz.events/v1");
        assert_eq!(row["fixture"], true);
        assert_eq!(row["cursor"], i + 1);
        assert_eq!(row["events"][0], result["feed"]["events"][i]);
        assert!(row["events"][0]["parent_id"].is_null());
        assert!(!row.to_string().contains("export const"));
    }
    assert_eq!(result["feed"]["cursor"], frames.len() - 1);
}
fn image_options() -> Vec<String> {
    vec![
        "--image".into(),
        std::env::var("KRYZZ_NATIVE_ID").expect("approved Linux image ID"),
        "--worker-sha256".into(),
        std::env::var("KRYZZ_WORKER_SHA256").expect("approved worker hash"),
    ]
}
fn demo_options() -> Vec<String> {
    let mut params = vec!["demo".into()];
    params.extend(image_options());
    params.extend([
        "--grader".into(),
        std::env::var("KRYZZ_GRADER_ID").expect("approved grading image ID"),
        "--events".into(),
    ]);
    params
}
fn refs(a: &[String]) -> Vec<&str> {
    a.iter().map(String::as_str).collect()
}
#[test]
#[ignore = "requires two trusted local Docker images"]
fn genuine_offline_tool_loop_and_independent_grade() {
    let args = demo_options();
    let rows = call(&refs(&args), &[], 0);
    assert_eq!(rows.len(), 22);
    let r = rows.last().unwrap();
    assert_eq!(r["proof"]["steps"], 6);
    assert_eq!(r["proof"]["tool_errors"], 0);
    assert_eq!(r["proof"]["calls"], 0);
    assert_eq!(r["feed"]["attempts"], 0);
    let tools: Vec<_> = rows
        .iter()
        .filter_map(|v| v["events"][0]["tool"].as_str())
        .collect();
    assert_eq!(tools, ["shell", "read", "edit", "write", "write"]);
    assert_eq!(r["grade"]["passed"], true);
    assert_eq!(r["grade"]["checks"].as_object().unwrap().len(), 8);
    assert_eq!(
        r["diff_sha256"],
        "f420c88f640fc5e8918d5368af9231db696556c5d2871dbc0bcb96c0c610f69f"
    );
    assert_eq!(
        r["proof"]["worker"],
        std::env::var("KRYZZ_WORKER_SHA256").unwrap()
    );
}
#[test]
#[ignore = "requires trusted local worker image"]
fn runtime_pin_is_checked_and_no_unapproved_egress() {
    let mut probe = vec!["probe".into()];
    probe.extend(image_options());
    let info = &call(&refs(&probe), &[], 0)[0];
    let mut bad = probe.clone();
    *bad.last_mut().unwrap() = "a".repeat(64);
    assert_eq!(call(&refs(&bad), &[], 2)[0]["error"], "unverified_runtime");
    if info["live_supported"] == false {
        let mut args = vec!["run".into()];
        args.extend(image_options());
        args.extend("--provider deepseek --model example --steps 2 --max-calls 2 --tokens 5000 --output 1000 --seconds 60 --allow-native --allow-live --allow-spend".split_whitespace().map(str::to_owned));
        let v = json!({"schema":"kryzz.exchange/v2","ticket":format!("job-{:010x}",1),"task":{"goal":"Change the counter","steps":["Change to one"],"tags":["index"],"editable":["view.js"]},"advice":[],"project_notes":[],"source":{"view.js":"export const p=0;\n"}});
        let r = &call(&refs(&args), v.to_string().as_bytes(), 2)[0];
        assert_eq!(r["error"], "live_requires_cgroup_v2");
        assert_eq!(r["feed"]["attempts"], 0);
        assert_eq!(r["feed"]["state"], "blocked");
        assert!(r.get("reply").is_none());
    }
}
#[test]
#[cfg(target_os = "linux")]
#[ignore = "interrupts an actual network-disabled OpenCode workshop"]
fn stop_during_a_real_tool_turn() {
    let mut child = engine().args(demo_options()).spawn().unwrap();
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    for line in lines.by_ref() {
        let r: V = serde_json::from_str(&line.unwrap()).unwrap();
        if r["events"][0]["kind"] == "request" {
            // SAFETY: this is our running, unreaped child.
            assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
            break;
        }
    }
    let out = lines
        .map(|r| serde_json::from_str::<V>(&r.unwrap()).unwrap())
        .collect::<Vec<_>>();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(12);
    loop {
        if let Some(exit) = child.try_wait().unwrap() {
            assert_eq!(exit.code(), Some(130));
            break;
        }
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let error = out.last().unwrap();
    assert_eq!(error["error"], "cancelled");
    assert!(error.get("reply").is_none());
}
