//! No helper is discovered through PATH. Positive integration is opt-in with
//! the exact reviewed Linux artifact, exercising the real process boundary.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use kryzz_core::parse;
use std::{
    fs,
    process::{Command, Output},
};
use tempfile::TempDir;

fn invoke(root: &TempDir, args: &[&str], success: bool) -> Output {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_kryzz"));
    cli.current_dir(root.path())
        .env_clear()
        .env("PATH", root.path())
        .env("KRYZZ_HOME", root.path().join("must-not-exist"))
        .env("DEEPSEEK_API_KEY", "sensitive-fixture")
        .env("PARALLEL_API_KEY", "sensitive-fixture");
    for key in ["SystemRoot", "WINDIR", "TMP", "TEMP"] {
        if let Some(v) = std::env::var_os(key) {
            cli.env(key, v);
        }
    }
    let result = cli.arg("--json").args(args).output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(if success { 0 } else { 2 }),
        "{args:?} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout.is_empty(), !success);
    assert_eq!(result.stderr.is_empty(), success);
    assert!(!root.path().join("must-not-exist").exists());
    for data in [&result.stdout, &result.stderr] {
        assert!(!String::from_utf8_lossy(data).contains("sensitive-fixture"));
    }
    result
}

#[test]
fn unknown_helper_or_paid_operations_fail_closed() {
    let d = tempfile::tempdir().unwrap();
    let exe = d.path().join("kryzz-native-engine");
    fs::write(&exe, b"\x7fELF intentionally incomplete").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    }
    invoke(
        &d,
        &["native", "catalog", "--executable", exe.to_str().unwrap()],
        false,
    );
    invoke(
        &d,
        &["native", "replay", "--executable", "kryzz-native-engine"],
        false,
    );
    invoke(
        &d,
        &["native", "run", "--allow-live", "--allow-spend"],
        false,
    );
    invoke(
        &d,
        &["research", "web", "--request", "q.json", "--allow-live"],
        false,
    );
    invoke(&d, &["research", "images", "--request", "q.json"], false);
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[ignore = "Requires the reviewed standalone 0.4.0 Linux engine"]
fn catalog_replay_and_parallel_previews_use_the_verified_companion() {
    let d = tempfile::tempdir().unwrap();
    let exe = std::env::var("KRYZZ_TEST_NATIVE").unwrap();
    assert!(std::path::Path::new(&exe).is_absolute());
    let result = invoke(&d, &["native", "catalog", "--executable", &exe], true);
    let row = parse(&result.stdout).unwrap();
    assert_eq!(row["automatic_fallback"], false);
    assert_eq!(row["build"].as_array().unwrap().len(), 3);
    let replay = invoke(
        &d,
        &["native", "replay", "--executable", &exe, "--events"],
        true,
    );
    let rows = String::from_utf8(replay.stdout)
        .unwrap()
        .lines()
        .map(|s| parse(s.as_bytes()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 8);
    let end = &rows[7];
    assert_eq!(end["approved"], false);
    assert_eq!(end["fixture"], true);
    assert!(end.get("reply").is_none() && end.get("diff").is_none());
    for (i, e) in rows[..7].iter().enumerate() {
        assert_eq!(e["schema"], "kryzz.events/v1");
        assert_eq!(e["cycle"], end["feed"]["cycle"]);
        assert_eq!(e["events"][0], end["feed"]["events"][i]);
        assert_eq!(e["cursor"], i + 1);
    }
    fs::write(d.path().join("q.json"),br#"{"objective":"Find accessible navigation examples","search_queries":["keyboard menu patterns"]}"#).unwrap();
    for kind in ["web", "images"] {
        let result = invoke(
            &d,
            &[
                "research",
                kind,
                "--dry-run",
                "--request",
                "q.json",
                "--executable",
                &exe,
            ],
            true,
        );
        let row = parse(&result.stdout).unwrap();
        assert_eq!(row["calls"], 0);
        assert_eq!(row["request"]["mode"], "fast");
        assert_eq!(row["request"]["advanced_settings"]["max_results"], 4);
        assert_eq!(row["request"]["max_chars_total"].is_number(), kind == "web");
    }
    invoke(
        &d,
        &[
            "native",
            "probe",
            "--image",
            "untrusted:latest",
            "--worker-sha256",
            "0000",
            "--executable",
            &exe,
        ],
        false,
    );
}
