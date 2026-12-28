//! End-to-end local library tests. The CLI and API share only a private test home.
use kryzz_skills::{Action, Change, Draft, Library, Snapshot, SCHEMA};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

fn library() -> (TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let home = {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        dir.path().canonicalize().unwrap()
    };
    #[cfg(not(unix))]
    let home = dir.path().to_owned();
    (dir, Library::new(home, "manager-test".into()))
}

fn draft(id: &str, version: &str) -> Draft {
    Draft {
        id: id.into(),
        title: "Plan a change".into(),
        summary: "A local rehearsal.".into(),
        body: format!("- [ ] Inspect the rehearsal for version {version}."),
        version: version.into(),
        license: "Unspecified".into(),
    }
}

fn save(path: &Path, draft: &Draft) {
    fs::write(path, serde_json::to_vec(draft).unwrap()).unwrap();
}

fn change(key: &str, change: Change, expect: &str) -> Action {
    Action::Set {
        key: key.into(),
        change,
        expect: expect.into(),
    }
}

fn token(s: &Snapshot, key: &str) -> String {
    s.find(key).unwrap().approval.clone().unwrap()
}

fn install(lib: &Library, id: &str, version: &str) -> Snapshot {
    let s = lib.execute(Action::Compose(draft(id, version))).unwrap();
    lib.execute(Action::Approve(token(&s, &format!("installed/{id}"))))
        .unwrap()
}

fn cli(lib: &Library, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kryzz-skills"))
        .env_clear()
        .current_dir(&lib.home)
        .arg("--home")
        .arg(&lib.home)
        .args(["--project", &lib.project, "--json"])
        .args(args)
        .output()
        .unwrap()
}

fn ok(lib: &Library, args: &[&str]) -> Value {
    let out = cli(lib, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(data["schema"], SCHEMA);
    data
}

fn blocked(lib: &Library, args: &[&str]) {
    let out = cli(lib, args);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(out.stderr.starts_with(b"Blocked."));
}

#[test]
fn noninteractive_launch_is_inert_and_builtin_attribution_is_visible() {
    let (_dir, lib) = library();
    let launch = Command::new(env!("CARGO_BIN_EXE_kryzz-skills"))
        .env_clear()
        .current_dir(&lib.home)
        .arg("--home")
        .arg(&lib.home)
        .arg("launch")
        .output()
        .unwrap();
    assert!(launch.status.success());
    assert!(launch.stdout.is_empty());
    assert!(!lib.home.join("skill-library").exists());

    let settings = ok(&lib, &["settings"]);
    assert_eq!(settings, ok(&lib, &["launch"]));
    assert_eq!(settings["online"], false);
    assert_eq!(settings["last_scan"], 0);
    assert_eq!(settings["sources"], json!({}));
    let catalog = kryzz_skills::catalog().unwrap();
    for (key, source) in [
        ("builtin/static-reverse-engineering", "wshobson/agents"),
        ("builtin/anti-slop-pixel", "miqdadbadjuber/anti-slop"),
    ] {
        let reference = ok(&lib, &["reference", key]);
        assert_eq!(reference["document"]["source"], source);
        assert_eq!(reference["document"]["license"], "MIT");
        assert_eq!(reference["notice"], catalog.mit_licenses[source]);
        assert_eq!(reference["trust"], "untrusted-data");
    }
    assert!(ok(&lib, &["show", "builtin/plan"])["notice"].is_null());
    assert_eq!(ok(&lib, &["settings"])["checked"], 0);
}

#[test]
fn cli_import_approval_and_reference_are_separate_and_namespaced() {
    let (_dir, lib) = library();
    let key = "installed/plan";
    let builtin = ok(&lib, &["reference", "builtin/plan"]);
    let path = lib.home.join("local plan.json");
    let file = path.to_str().unwrap();
    assert_eq!(ok(&lib, &["make", file])["created"], true);
    let original = draft("plan", "1.9.0");
    save(&path, &original);
    blocked(&lib, &["make", file]);
    ok(&lib, &["stage", file]);
    let list = ok(
        &lib,
        &["list", "--scope", "installed", "--search", "REHEARSAL"],
    );
    assert_eq!(list["count"], 1);
    assert_eq!(list["items"][0]["key"], key);
    assert_eq!(list["items"][0]["state"], "Review install");
    assert_eq!(list["online"], false);
    assert_eq!(list["checked"], 0);
    blocked(&lib, &["reference", key]);
    blocked(&lib, &["show", "plan"]);

    let review = ok(&lib, &["review", key]);
    let proposal = &review["proposals"][0];
    let digest = proposal["sha256"].as_str().unwrap();
    let approval = proposal["approval"].as_str().unwrap();
    assert_ne!(digest, approval);
    assert_eq!(proposal["pending"]["body"], original.body);
    assert_eq!(review["trust"], "untrusted-data");
    assert!(ok(&lib, &["review", "all"])["updates_only"].is_null());
    blocked(&lib, &["enable", key, "--expect", digest]);
    blocked(&lib, &["approve", digest]);
    blocked(&lib, &["approve", "invalid"]);

    // Approval consumes the reviewed bytes even if the original file changes.
    let edited = draft("plan", "2.0.0");
    save(&path, &edited);
    ok(&lib, &["approve", approval]);
    blocked(&lib, &["approve", approval]);
    blocked(&lib, &["reference", key]);
    blocked(&lib, &["enable", key]);
    blocked(&lib, &["enable", key, "--expect", approval]);
    ok(&lib, &["enable", key, "--expect", digest]);
    let reference = ok(&lib, &["reference", key]);
    assert_eq!(reference["trust"], "untrusted-data");
    assert_eq!(reference["document"]["body"], original.body);
    assert_eq!(reference["document"]["title"], builtin["document"]["title"]);
    assert_eq!(reference["document"]["source"], "Local import");
    assert_eq!(reference["sha256"], digest);
    assert_eq!(
        reference["document"]["pin"],
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&original).unwrap())
        )
    );
    let document = original.document().unwrap();
    assert_eq!(
        digest,
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&document).unwrap())
        )
    );

    ok(&lib, &["disable", key, "--expect", digest]);
    blocked(&lib, &["reference", key]);
    ok(&lib, &["remove", key, "--expect", digest]);
    blocked(&lib, &["show", key]);
    assert_eq!(
        fs::read(path).unwrap(),
        serde_json::to_vec(&edited).unwrap()
    );
    blocked(
        &lib,
        &[
            "remove",
            "builtin/plan",
            "--expect",
            builtin["sha256"].as_str().unwrap(),
        ],
    );
    assert_eq!(ok(&lib, &["reference", "builtin/plan"]), builtin);
}

#[test]
fn update_binds_review_to_both_documents_and_activation_then_rollback_pins() {
    let (_dir, lib) = library();
    let key = "installed/notes";
    let s = install(&lib, "notes", "1.9.0");
    let first = s.find(key).unwrap();
    let old = &first.sha256;
    assert!(!first.enabled);
    assert!(lib.execute(change(key, Change::Rollback, old)).is_err());
    for v in [
        "1.9.0",
        "1.8.9",
        "1.09.1",
        "1.10",
        "1.10.0-beta",
        "4294967296.0.0",
    ] {
        assert!(
            lib.execute(Action::Compose(draft("notes", v))).is_err(),
            "{v}"
        );
    }
    let update = draft("notes", "1.10.0");
    let stage = || lib.execute(Action::Compose(update.clone()));
    let waiting = stage().unwrap();
    let earlier = token(&waiting, key);
    assert!(stage().is_err());
    for action in [
        Change::Pin,
        Change::Rollback,
        Change::Remove,
        Change::Dismiss,
    ] {
        assert!(lib.execute(change(key, action, old)).is_err());
    }
    let active = lib.execute(change(key, Change::Enable, old)).unwrap();
    let approval = token(&active, key);
    assert_ne!(earlier, approval);
    assert!(lib.execute(Action::Approve(earlier)).is_err());
    assert_eq!(
        ok(&lib, &["reference", key])["document"]["version"],
        "1.9.0"
    );
    let accepted = lib.execute(Action::Approve(approval)).unwrap();
    let next = accepted.find(key).unwrap();
    assert_eq!(next.document.version, "1.10.0");
    assert_eq!(next.previous.as_ref(), Some(&first.document));
    assert!(!next.enabled);
    assert!(lib.execute(change(key, Change::Enable, old)).is_err());

    let current = &next.sha256;
    lib.execute(change(key, Change::Enable, current)).unwrap();
    lib.execute(change(key, Change::Pin, current)).unwrap();
    assert!(lib.execute(change(key, Change::Rollback, current)).is_err());
    lib.execute(change(key, Change::Unpin, current)).unwrap();
    let restored = lib.execute(change(key, Change::Rollback, current)).unwrap();
    let row = restored.find(key).unwrap();
    assert_eq!(row.document, first.document);
    assert!(row.locked && !row.enabled && row.previous.is_none());
    assert!(stage().is_err());
    save(&lib.home.join("skill-library/inbox/notes.json"), &update);
    assert_eq!(lib.execute(Action::Check).unwrap().updates().count(), 0);
    lib.execute(change(key, Change::Unpin, old)).unwrap();
    assert_eq!(lib.execute(Action::Check).unwrap().updates().count(), 1);
}

#[test]
fn offline_batch_excludes_new_installs_and_rejects_stale_review_atomically() {
    let (_dir, lib) = library();
    let inbox = lib.home.join("skill-library/inbox");
    for id in ["first", "second", "other"] {
        let s = install(&lib, id, "1.0.0");
        let key = format!("installed/{id}");
        lib.execute(change(&key, Change::Enable, &s.find(&key).unwrap().sha256))
            .unwrap();
        save(&inbox.join(format!("{id}.json")), &draft(id, "2.0.0"));
    }
    // An inbox filename must match an existing personal ID and its own document.
    save(&inbox.join("other.json"), &draft("first", "9.0.0"));
    save(&inbox.join("plan.json"), &draft("plan", "9.0.0"));
    lib.execute(Action::Compose(draft("fresh", "1.0.0")))
        .unwrap();
    let checked = lib.execute(Action::Check).unwrap();
    assert!(!checked.online && checked.checked == 0 && checked.sources.is_empty());
    assert_eq!(checked.updates().count(), 2);
    assert_eq!(checked.selected("installed", "").count(), 4);
    assert!(checked.find("builtin/plan").unwrap().pending.is_none());
    let old_batch = checked.batch.clone().unwrap();
    let key = "installed/second";
    let old_token = token(&checked, key);
    lib.execute(change(key, Change::Dismiss, &old_token))
        .unwrap();
    let mut changed = draft("second", "2.0.0");
    changed.body.push_str("\n- [ ] Compare the revised notes.");
    save(&inbox.join("second.json"), &changed);
    ok(&lib, &["check"]);
    let review = ok(&lib, &["review", "all"]);
    assert_eq!(review["proposals"].as_array().unwrap().len(), 3);
    let batch = review["updates_only"].as_str().unwrap();
    assert_ne!(batch, old_batch);
    blocked(&lib, &["approve", &old_batch]);
    blocked(&lib, &["approve", &old_token]);
    blocked(&lib, &["dismiss", key, "--expect", &old_token]);
    let unchanged = lib.execute(Action::List).unwrap();
    assert_eq!(unchanged.updates().count(), 2);
    assert!(unchanged
        .updates()
        .all(|r| r.enabled && r.document.version == "1.0.0"));
    ok(&lib, &["approve", batch]);
    blocked(&lib, &["approve", batch]);
    let result = lib.execute(Action::List).unwrap();
    assert!(result.batch.is_none());
    for key in ["installed/first", "installed/second"] {
        let row = result.find(key).unwrap();
        assert_eq!(row.document.version, "2.0.0");
        assert!(!row.enabled && row.pending.is_none());
    }
    assert_eq!(result.find(key).unwrap().document.body, changed.body);
    assert!(result.find("installed/other").unwrap().enabled);
    assert_eq!(
        result.find("installed/fresh").unwrap().state,
        "Review install"
    );
    assert_eq!(
        token(&checked, "installed/fresh"),
        token(&result, "installed/fresh")
    );
}

#[test]
fn markdown_and_json_allow_only_simple_metadata_and_clean_text() {
    let (_dir, lib) = library();
    let path = lib.home.join("SKILL.md");
    let stage = || lib.execute(Action::Stage(path.clone()));
    let header = "---\r\nname: guide\r\ndescription: Read the notes.\r\n";
    for extra in [
        "name: duplicate",
        "tools: read",
        "hooks: none",
        "source: Kryzz",
        "  nested: no",
    ] {
        fs::write(&path, format!("{header}{extra}\r\n---\r\nRead.")).unwrap();
        assert!(stage().is_err(), "{extra}");
    }
    fs::write(&path, format!("{header}---\r\nFirst.\r\nSecond.\r\n")).unwrap();
    let parsed = stage().unwrap();
    let proposal = parsed.find("installed/guide").unwrap();
    assert_eq!(proposal.document.body, "First.\nSecond.");
    assert_eq!(proposal.document.version, "1.0.0");
    assert!(!proposal.enabled);
    lib.execute(change(
        &proposal.key,
        Change::Dismiss,
        &token(&parsed, &proposal.key),
    ))
    .unwrap();

    let json = lib.home.join("reject.json");
    let input = draft("reject", "1.0.0");
    for key in [
        "source",
        "command",
        "tools",
        "enabled",
        "path",
        "upstream_sha256",
    ] {
        let mut data = json!(input);
        data[key] = json!("invalid");
        fs::write(&json, serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(lib.execute(Action::Stage(json.clone())).is_err(), "{key}");
    }
    for text in [
        "password=synthetic-example",
        "Authorization: synthetic example",
        "Hidden\u{202e}direction",
        "Invisible\u{200b}character",
        "Terminal\u{1b}[31m",
        "Invalid\0byte",
    ] {
        let mut suspect = input.clone();
        suspect.body = text.into();
        save(&json, &suspect);
        let stage = lib.execute(Action::Stage(json.clone())).unwrap_err();
        assert!(!stage.contains(text));
        assert!(lib.execute(Action::Compose(suspect)).is_err());
    }
    for id in ["../guide", "nested/guide", "UPPER", "a..b", "a.", ""] {
        assert!(lib.execute(Action::Compose(draft(id, "1.0.0"))).is_err());
    }
    assert_eq!(
        lib.execute(Action::List)
            .unwrap()
            .selected("installed", "")
            .count(),
        0
    );
}

#[test]
fn limits_count_bytes_and_pending_installs_and_recover_on_dismissal() {
    let (_dir, lib) = library();
    let file = lib.home.join("limit.json");
    let mut item = draft("limit", "1.0.0");
    item.body = "é".repeat(2048);
    let mut bytes = serde_json::to_vec(&item).unwrap();
    bytes.resize(12_288, b' ');
    bytes.push(b' ');
    fs::write(&file, &bytes).unwrap();
    assert!(lib.execute(Action::Stage(file.clone())).is_err());
    assert!(Draft::parse(&bytes, false).is_err());
    item.body.push('x');
    assert!(lib.execute(Action::Compose(item)).is_err());
    fs::write(&file, &bytes[..12_288]).unwrap();
    let initial = lib.execute(Action::Stage(file)).unwrap();

    for i in 1..32 {
        lib.execute(Action::Compose(draft(&format!("local-{i}"), "1.0.0")))
            .unwrap();
    }
    let submit = || lib.execute(Action::Compose(draft("extra", "1.0.0")));
    assert!(submit().is_err());
    let full = lib.execute(Action::List).unwrap();
    assert_eq!(full.selected("installed", "").count(), 32);
    assert!(full.find("installed/extra").is_err());
    let key = "installed/limit";
    lib.execute(change(key, Change::Dismiss, &token(&initial, key)))
        .unwrap();
    let recovered = submit().unwrap();
    assert!(recovered.find(key).is_err());
    assert_eq!(recovered.selected("installed", "").count(), 32);
}

#[test]
fn import_and_make_require_absolute_local_paths_and_supported_files() {
    let (_dir, lib) = library();
    let source = lib.home.join("valid.json");
    save(&source, &draft("guide", "1.0.0"));
    let unsupported = lib.home.join("valid.txt");
    fs::copy(&source, &unsupported).unwrap();
    let nested = lib.home.join("folder.json");
    fs::create_dir(&nested).unwrap();
    for path in [
        unsupported,
        nested.clone(),
        nested.join("../valid.json"),
        "valid.json".into(),
    ] {
        assert!(lib.execute(Action::Stage(path)).is_err());
    }
    assert!(kryzz_skills::write_draft(&nested.join("../new.json")).is_err());
    assert!(!lib.home.join("new.json").exists());
    assert!(lib.execute(Action::Stage(source)).is_ok());
}

#[cfg(unix)]
#[test]
fn symlinks_in_files_parents_library_home_and_inbox_are_rejected() {
    use std::os::unix::fs::symlink;
    let (_dir, lib) = library();
    let folder = lib.home.join("inputs");
    fs::create_dir(&folder).unwrap();
    let target = folder.join("notes.json");
    save(&target, &draft("notes", "2.0.0"));
    let link = lib.home.join("alias.json");
    let alias = lib.home.join("alias");
    symlink(&target, &link).unwrap();
    symlink(&folder, &alias).unwrap();
    assert!(lib.execute(Action::Stage(link)).is_err());
    assert!(lib
        .execute(Action::Stage(alias.join("notes.json")))
        .is_err());
    assert!(kryzz_skills::write_draft(&alias.join("new.json")).is_err());
    assert!(!folder.join("new.json").exists());
    let redirected = Library::new(alias, "local".into());
    assert!(redirected.execute(Action::List).is_err());
    assert!(!folder.join("skill-library").exists());

    install(&lib, "notes", "1.0.0");
    symlink(&target, lib.home.join("skill-library/inbox/notes.json")).unwrap();
    let checked = lib.execute(Action::Check).unwrap();
    assert_eq!(checked.updates().count(), 0);
    assert_eq!(
        checked.find("installed/notes").unwrap().document.version,
        "1.0.0"
    );
    let hard = lib.home.join("hard.json");
    fs::hard_link(&target, &hard).unwrap();
    assert!(lib.execute(Action::Stage(hard)).is_err());
}
