use super::*;
use rusqlite::Connection;
use serde_json::json;
use std::fs;

fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::new(dir.path().to_owned(), "lab".into());
    (dir, lib)
}
fn no_network(_: Duration) -> BTreeMap<String, sources::SourceStatus> {
    panic!("unexpected network check")
}
fn response(ok: bool) -> BTreeMap<String, sources::SourceStatus> {
    sources::PINS
        .iter()
        .map(|(name, pin)| {
            (
                name.to_string(),
                sources::SourceStatus {
                    state: if ok { "checked" } else { "offline" }.into(),
                    pin: if ok { pin.to_string() } else { String::new() },
                },
            )
        })
        .collect()
}

#[test]
fn metadata_is_opt_in_bounded_cached_and_advisory() {
    let (_dir, lib) = library();
    assert!(
        !lib.execute_with(Action::Check, 30, no_network)
            .unwrap()
            .online
    );
    lib.execute_with(Action::Network(true), 40, no_network)
        .unwrap();
    let offline = lib
        .execute_with(Action::Check, 50, |budget| {
            assert_eq!(budget, Duration::from_secs(5));
            response(false)
        })
        .unwrap();
    assert_eq!(offline.checked, 50);
    assert_eq!(
        lib.execute_with(Action::Check, 949, no_network)
            .unwrap()
            .checked,
        50
    );
    let s = lib
        .execute_with(Action::Check, 950, |_| {
            let mut changed = response(true);
            changed.values_mut().next().unwrap().pin = "a".repeat(40);
            changed
        })
        .unwrap();
    assert_eq!(s.checked, 950);
    assert_eq!(s.updates().count(), 0);
    assert_eq!(
        lib.execute_with(Action::Check, 22549, no_network)
            .unwrap()
            .checked,
        950
    );
    assert_eq!(
        lib.execute_with(Action::Check, 22550, |_| response(true))
            .unwrap()
            .checked,
        22550
    );
    lib.execute_with(Action::Network(false), 22551, no_network)
        .unwrap();
    assert!(
        !lib.execute_with(Action::Check, 99999, no_network)
            .unwrap()
            .online
    );
}

#[test]
fn check_revalidates_settings_while_network_runs_outside_lock() {
    let (_dir, lib) = library();
    lib.execute(Action::Network(true)).unwrap();
    assert!(lib
        .execute_with(Action::Check, 130, |_| {
            lib.execute(Action::Network(false)).unwrap();
            response(true)
        })
        .is_err());
    let s = lib.execute(Action::List).unwrap();
    assert!(!s.online);
    assert_eq!(s.checked, 0);
}

#[test]
fn release_catalog_upgrade_is_proposed_then_explicitly_accepted() {
    let (_dir, lib) = library();
    let key = "builtin/plan";
    let mut j = initial(&catalog().unwrap());
    j.records
        .get_mut(key)
        .unwrap()
        .current
        .as_mut()
        .unwrap()
        .version = "0.9.0".into();
    Store::open(&lib.home).unwrap().save(&j).unwrap();
    let original = lib.execute(Action::List).unwrap();
    assert!(original.find(key).unwrap().pending.is_none());
    let s = lib.execute(Action::Check).unwrap();
    let pending = s.find(key).unwrap();
    assert_eq!(pending.document.version, "0.9.0");
    assert_eq!(pending.pending.as_ref().unwrap().version, "1.0.0");
    let s = lib.execute(Action::Approve(s.batch.unwrap())).unwrap();
    let current = s.find(key).unwrap();
    assert!(!current.enabled);
    assert_eq!(current.document.version, "1.0.0");
    let s = lib
        .execute(Action::Set {
            key: key.into(),
            change: Change::Rollback,
            expect: current.sha256.clone(),
        })
        .unwrap();
    let restored = s.find(key).unwrap();
    assert!(restored.locked && !restored.enabled);
    assert_eq!(restored.document.version, "0.9.0");
    assert!(lib.execute(Action::Check).unwrap().batch.is_none());
}

#[test]
fn damaged_or_busy_storage_never_overwrites_current_data() {
    let (_dir, lib) = library();
    lib.execute(Action::List).unwrap();
    let guard = Store::open(&lib.home).unwrap();
    assert!(lib.execute(Action::Network(true)).is_err());
    drop(guard);
    let file = lib.home.join("skill-library/catalog-v1.json");
    let original = fs::read_to_string(&file).unwrap();
    let damaged = original.replace("\"online\":false", "\"online\":true");
    assert_ne!(original, damaged);
    fs::write(&file, &damaged).unwrap();
    assert!(lib.execute_with(Action::Check, 100, no_network).is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), damaged);
}

#[test]
fn project_lessons_require_matching_approved_snapshot_and_are_read_only() {
    let (_dir, lib) = library();
    let dir = lib.home.join("project-lab");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("state.sqlite");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE snapshot(id INTEGER PRIMARY KEY,data TEXT)")
        .unwrap();
    let mut root = json!({"schema":1, "active":{"bounded":1},
        "versions":{"bounded":[{"key":"bounded","body":"Static example","version":1,"promotion":"p1"}]},
        "proposals":{"p1":{"state":"pending","candidate":{"key":"bounded","body":"Static example","version":1}}},
        "apps":{"active":{"sample":0},"versions":{"sample":[{"key":"sample","body":"App example","version":1,"proposal":"p2"}]},
        "proposals":{"p2":{"state":"promoted","skill":{"key":"sample","body":"App example","version":1}}}}
    });
    for state in ["pending", "approved"] {
        root["proposals"]["p1"]["state"] = json!(state);
        db.execute(
            "INSERT OR REPLACE INTO snapshot VALUES (1, ?)",
            [root.to_string()],
        )
        .unwrap();
        let bytes = fs::read(&path).unwrap();
        let s = lib.execute(Action::List).unwrap();
        if state == "pending" {
            assert!(s.find("learned/bounded").is_err() && !s.learned_note.is_empty());
        } else {
            let item = s.find("learned/bounded").unwrap();
            assert!(item.enabled);
            assert!(!s.find("learned/app/sample").unwrap().enabled);
            assert!(lib
                .execute(Action::Set {
                    key: item.key.clone(),
                    change: Change::Disable,
                    expect: item.sha256.clone()
                })
                .is_err());
        }
        assert_eq!(bytes, fs::read(&path).unwrap());
    }
    root["versions"]["bounded"][0]["body"] = json!("Mismatched example");
    db.execute("UPDATE snapshot SET data=?", [root.to_string()])
        .unwrap();
    let s = lib.execute(Action::List).unwrap();
    assert!(s.find("learned/bounded").is_err() && !s.learned_note.is_empty());
}
