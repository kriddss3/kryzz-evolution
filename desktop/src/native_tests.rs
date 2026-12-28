//! Real-process tests use the independently verified public Linux rust.1 executable.
//! No shell, Python, provider or live engine occurs in the native path.
use crate::{
    app::Workbench,
    bridge::{Action, Cli, Phase, Snapshot},
    catalog::Route,
    runtime::{Binding, Core, Cores, Runtime},
    Options,
};
use eframe::egui::Context;
use std::{env, fs, path::PathBuf};
use tempfile::TempDir;

const RELEASE_SHA: &str = "0403f967c2976c3f515f3c84129b4ff709477319ee33025be7eeac4f78dc9985";
fn fixture() -> (TempDir, Cli) {
    let dir = tempfile::tempdir().unwrap();
    let path = PathBuf::from(
        env::var_os("KRYZZ_TEST_RUST_CLI")
            .expect("set KRYZZ_TEST_RUST_CLI to the verified public Linux binary"),
    );
    let binding = Binding::new(path, RELEASE_SHA.to_owned()).unwrap();
    binding.checked().unwrap();
    let cli = Cli {
        home: dir.path().join("native state"),
        root: None,
        project: "retry-lab".into(),
        runtime: Runtime::Rust(Ok(binding)),
    };
    (dir, cli)
}
fn execute(cli: &Cli, action: Action) -> Snapshot {
    cli.execute(action, |_| Ok(())).unwrap()
}
#[test]
fn selecting_rust_never_falls_back_to_a_legacy_installation() {
    let dir = tempfile::tempdir().unwrap();
    let options = Options {
        core: Some(Core::Rust),
        rust_home: Some(dir.path().join("isolated")),
        root: Some(dir.path().into()),
        ..Default::default()
    };
    let mut app = Workbench::new(options, &Context::default());
    assert!(app.cli.is_native() && app.cli.root.is_none());
    assert!(app
        .cli
        .execute(Action::Run, |_| Ok(()))
        .unwrap_err()
        .contains("Rust preview unavailable"));
    assert!(!app.cli.home.exists());
    app.data.status = serde_json::json!({"project":"retry-lab"});
    app.switch_core(Core::Legacy);
    assert!(!app.cli.is_native() && !app.data.loaded());
    assert_ne!(app.cli.home, dir.path().join("isolated"));
    app.switch_core(Core::Rust);
    assert!(app.cli.is_native());
    assert_eq!(app.cli.home, dir.path().join("isolated"));
}
#[test]
fn require_a_local_native_executable_and_a_matching_pin() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(if cfg!(windows) { "kryzz.exe" } else { "kryzz" });
    let text = "#!/bin/sh\nexit 0\n";
    fs::write(&path, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let digest = crate::diff::digest(text);
    assert!(Binding::new(path.clone(), digest.clone())
        .unwrap()
        .checked()
        .is_err());
    assert!(Binding::new(PathBuf::from("kryzz"), digest.clone()).is_err());
    assert!(Binding::new(path.clone(), digest.to_uppercase()).is_err());
    #[cfg(unix)]
    {
        let alias = dir.path().join("alias");
        std::os::unix::fs::symlink(dir.path(), &alias).unwrap();
        assert!(Binding::new(alias.join("kryzz"), digest).is_err());
    }
}
#[test]
fn foreign_state_is_never_migrated() {
    let dir = tempfile::tempdir().unwrap();
    let options = Options {
        rust_home: Some(dir.path().to_path_buf()),
        rust_cli: Some(
            dir.path()
                .parent()
                .unwrap()
                .join("paired")
                .join(if cfg!(windows) { "kryzz.exe" } else { "kryzz" }),
        ),
        rust_sha256: Some(RELEASE_SHA.into()),
        ..Default::default()
    };
    let cores = Cores::from_options(&options);
    let mut legacy = cores.select(Core::Legacy, "lab".into());
    legacy.home = dir.path().into();
    let native = cores.select(Core::Rust, "lab".into());
    let p = dir.path().join("project-lab");
    fs::create_dir(&p).unwrap();
    fs::write(p.join("state.sqlite"), b"fixture").unwrap();
    assert!(native.check_separation().is_err());
    fs::write(p.join("native-state.json"), b"fixture").unwrap();
    assert!(legacy.check_separation().is_err());
}
#[test]
#[ignore = "requires the published Linux 0.3.0-rust.1 binary"]
fn native_gate_restart_approval_replay_lessons_and_rollback() {
    let (_dir, cli) = fixture();
    let s = execute(&cli, Action::Load);
    assert_eq!(s.version, crate::runtime::RUST_VERSION);
    assert_eq!(s.catalog.providers.len(), 40);
    assert!(s.plan["invocations"].as_array().unwrap().is_empty());
    let mut phases = Vec::new();
    let s = cli
        .execute(Action::Run, |phase| {
            phases.push(phase);
            Ok(())
        })
        .unwrap();
    assert_eq!(phases, vec![Phase::Build, Phase::Critique, Phase::Verify]);
    assert_eq!(s.state(), "eligible");
    assert_eq!(
        (s.checks().len(), s.checks().iter().filter(|c| **c).count()),
        (10, 7)
    );
    assert!(!s.active());
    assert_eq!(s.pairs(), vec![true; 5]);
    assert!(cli.learned_records().unwrap().is_empty());
    let pid = s.proposal["id"].as_str().unwrap().to_owned();
    let reopened = cli.clone();
    let s = execute(&reopened, Action::Load);
    assert_eq!(s.proposal["id"], pid);
    assert!(cli
        .execute(
            Action::Approve("p-fffffffffe".into(), s.reviewed()),
            |_| Ok(())
        )
        .is_err());
    assert!(cli
        .execute(Action::Approve(pid.clone(), "0".repeat(64)), |_| Ok(()))
        .is_err());
    let s = execute(&reopened, Action::Approve(pid, s.reviewed()));
    let rollback_receipt = s.reviewed();
    assert!(s.active());
    assert_eq!(s.checks(), vec![true; 10]);
    assert_eq!(s.run["used"][0], "retry-bounds@1");
    assert_eq!(s.rows.unwrap().iter().filter(|r| r.sign == '+').count(), 2);
    let ledger = cli.home.join("project-retry-lab/native-state.json");
    let before = fs::read(&ledger).unwrap();
    let lessons = reopened.learned_records().unwrap();
    assert_eq!(lessons.len(), 1);
    assert_eq!(lessons[0].key, "learned/retry-bounds");
    assert!(lessons[0].enabled && lessons[0].locked);
    assert_eq!(before, fs::read(&ledger).unwrap());
    let s = execute(&reopened, Action::Rollback(rollback_receipt));
    assert!(!s.active());
    let lessons = cli.learned_records().unwrap();
    assert!(!lessons[0].enabled && lessons[0].locked);
    assert_eq!(lessons[0].state, "Rolled back");
    let s = execute(&cli, Action::Replay);
    assert_eq!(s.checks().iter().filter(|b| **b).count(), 7);
    assert!(!cli.home.join("project-retry-lab/state.sqlite").exists());
}

#[test]
#[ignore = "requires the published Linux 0.3.0-rust.1 binary"]
fn native_stop_resume_reject_and_preset() {
    let (_dir, cli) = fixture();
    let s = execute(&cli, Action::Load);
    let mut route = Route::from(&s.routes, 0);
    route.provider = "opencode".into();
    route.model = "local/fixture".into();
    let s = execute(&cli, Action::Save(route));
    assert_eq!(s.plan["invocations"][0]["engine"], "native_opencode");
    assert_eq!(s.plan["requires_spend"], false);
    cli.stop().unwrap();
    assert!(execute(&cli, Action::Load).stopped());
    assert!(cli.execute(Action::Run, |_| Ok(())).is_err());
    assert!(!execute(&cli, Action::Resume).stopped());
    let s = execute(&cli, Action::Run);
    let s = execute(
        &cli,
        Action::Reject(s.proposal["id"].as_str().unwrap().to_owned(), s.reviewed()),
    );
    assert_eq!(s.state(), "rejected");
    assert!(!s.active());
    assert!(cli.learned_records().unwrap().is_empty());
}

#[test]
#[ignore = "requires the published Linux 0.3.0-rust.1 binary"]
fn native_refuses_pin_mismatch_and_stale_suite() {
    let (_dir, mut cli) = fixture();
    let good = cli.runtime.clone();
    if let Runtime::Rust(Ok(binding)) = &mut cli.runtime {
        binding.sha256 = "0".repeat(64)
    }
    assert!(cli
        .execute(Action::Run, |_| Ok(()))
        .unwrap_err()
        .contains("verification"));
    assert!(!cli.home.join("project-retry-lab").exists());
    cli.runtime = good;
    execute(&cli, Action::Load);
    let suite = cli.home.join("project-retry-lab/retry-v1.json");
    fs::write(suite, "other").unwrap();
    assert!(cli
        .execute(Action::Run, |_| Ok(()))
        .unwrap_err()
        .contains("differs"));
}
