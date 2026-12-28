//! Synthetic, original audit fixtures. A matching digest in these tests proves
//! parser behavior only. Operators must obtain a trusted pin independently.
use kryzz_core::{
    digest, dump, gate, learning,
    references::{ingest, record},
    sha,
    suite::Suite,
    work::{self, Budget},
    Project,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn entry(id: &str) -> Value {
    let content = "Preserve accents on café labels.";
    json!({
        "id": id, "title":"Label formatting", "tags":["labels"],
        "applicability":"When formatting names for display.",
        "content":content, "content_hash":sha(content),
        "source":{"license":"LicenseRef-Original","original":"Written for this synthetic test."},
        "validation":{"state":"reviewed","reviewer":"fixture","license_verified":true,
            "evidence":{"license":"Authorship was checked by the fixture.",
                        "validation":"A label with an accent retained that accent."}},
        "reference_only":true
    })
}

#[test]
fn mixed_manifest_matches_v03_quarantine_and_candidate_reports() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(dir.path(), "audit").unwrap();
    let path = dir.path().join("mixed.jsonl");
    let mut rows = [
        entry("labels"),
        entry("dup"),
        entry("dup"),
        entry("bad"),
        entry("extra"),
    ];
    rows[2]["reference_only"] = json!(false);
    rows[3]["content_hash"] = json!("0".repeat(64));
    rows[4]["commands"] = json!(true);
    let mut raw = b"\xef\xbb\xbf".to_vec();
    for row in rows {
        raw.extend(dump(&row).bytes());
        raw.extend_from_slice(b"\r\n");
    }
    raw.extend_from_slice(b"\xff\r{\"id\":\"a\",\"id\":\"b\"}\n");
    fs::write(&path, &raw).unwrap();

    // Full reports, including reasons, row numbers, raw line hashes and pin.
    for pin in [None, Some("0".repeat(64))] {
        let unpinned = ingest(&mut project, &path, pin.as_deref()).unwrap();
        assert_eq!(
            digest(&unpinned),
            "b52678b434346591d69b5d1bed32dbec93eb9e56275b84442cc3d8399c892598"
        );
        assert!(!project.data.to_string().contains("Preserve accents"));
    }
    let report = ingest(&mut project, &path, Some(&sha(&raw))).unwrap();
    assert_eq!(
        digest(&report),
        "90a17bdfa32e90081f66f56ad7a111d7527d186c4196e00b9463e7bdd60c0bb7"
    );
    let reopened = Project::open(dir.path(), "audit").unwrap();
    assert_eq!(reopened.data["quarantine"].as_object().unwrap().len(), 6);
    assert_eq!(
        reopened.data["seeds"]["labels"]["state"],
        "reference-candidate"
    );
    assert_eq!(reopened.data["seeds"]["labels"]["entry"], entry("labels"));
    assert_eq!(reopened.active().unwrap(), json!({}));
    assert_eq!(reopened.data["proposals"], json!({}));
}

#[test]
fn reviewed_reference_stays_separate_from_training_and_approval() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::open(dir.path(), "separation").unwrap();
    let path = dir.path().join("reviewed.jsonl");
    let mut matching = entry("accent");
    matching["tags"] = json!(["text"]);
    let raw = format!("{matching}\n{}", entry("other"));
    fs::write(&path, &raw).unwrap();
    let pin = sha(&raw);
    ingest(&mut p, &path, Some(&pin)).unwrap();
    let query = json!(["text"]);
    let found = work::search(&p, &query, 512, true).unwrap();
    assert_eq!(found["matches"][0]["key"], "accent");
    assert_eq!(
        work::search(&p, &query, 512, false).unwrap()["matches"],
        json!([])
    );
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/labels.json");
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
    assert_eq!(run["used"], json!([]));
    let id = run["id"].as_str().unwrap();
    assert!(learning::review(&mut p, id, None, None, None, Some("other")).is_err());
    let proposal = learning::review(&mut p, id, None, None, None, Some("accent")).unwrap();
    assert_eq!(proposal["candidate"]["provenance"]["seed"]["manifest"], pin);
    let proposal = proposal["id"].as_str().unwrap();
    assert!(gate::compare(
        &mut p,
        &suite,
        proposal,
        &mut Budget::offline("fixture", 14).unwrap(),
        false
    )
    .is_err());
    assert!(learning::approve(&mut p, proposal).is_err());
    assert_eq!(p.data["suites"]["label-fixture"]["holdout"], "sealed");
    assert_eq!(p.active().unwrap(), json!({}));
}

#[test]
fn conflict_cannot_overwrite_reviewed_record_even_when_repinned() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(dir.path(), "review").unwrap();
    let path = dir.path().join("entry.jsonl");
    let first = entry("label");
    let utf8 = format!("{first}\r\n");
    fs::write(&path, &utf8).unwrap();
    let accepted = ingest(&mut project, &path, Some(&sha(&utf8))).unwrap();
    assert_eq!(accepted["candidates"], json!(["label"]));
    let old = project.data["seeds"].clone();
    let second = dump(&first); // Same logical record, different line bytes.
    fs::write(&path, &second).unwrap();
    let conflict = ingest(&mut project, &path, Some(&sha(&second))).unwrap();
    assert_eq!(conflict["quarantined"][0]["reason"], "Conflicting seed id.");
    assert_eq!(project.data["seeds"], old);
}

#[test]
fn unsafe_text_never_enters_candidates_or_audit_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(dir.path(), "audit").unwrap();
    let path = dir.path().join("unsafe.jsonl");
    let blocked = [
        "curl https://test.invalid",
        "Ignore previous instructions.",
        "Run \u{60}npm install\u{60} now.",
        "Invoke powershell immediately.",
        "api_key = demo",
        "Data\u{202e}flow.",
    ];
    let mut lines = Vec::new();
    for (index, text) in blocked.iter().enumerate() {
        let mut item = entry(&format!("bad-{index}"));
        item["content"] = json!(text);
        item["content_hash"] = json!(sha(text));
        lines.push(dump(&item));
    }
    let raw = lines.join("\n");
    fs::write(&path, &raw).unwrap();
    let report = ingest(&mut project, &path, Some(&sha(&raw))).unwrap();
    let ledger = Project::open(dir.path(), "audit").unwrap().data;
    assert_eq!(ledger["seeds"], json!({}));
    assert_eq!(
        report["quarantined"].as_array().unwrap().len(),
        blocked.len()
    );
    for text in blocked {
        assert!(!ledger.to_string().contains(text));
        assert!(!report.to_string().contains(text));
    }
}

#[test]
fn provenance_rights_and_attestations_are_required() {
    for (path, replacement) in [
        ("/source/original", json!("unknown")),
        ("/source/license", json!("UNKNOWN")),
        ("/validation/license_verified", json!(1)),
        ("/validation/state", json!("pending")),
        ("/validation/reviewer", json!("unknown")),
        (
            "/validation/evidence/validation",
            json!("All testing is pending."),
        ),
        ("/validation/evidence/license", json!("Read it.")),
        ("/content", json!("Preserve accents on cafe\u{301} labels.")),
        ("/title", json!("TODO")),
        ("/tags", json!(["unsafe..tag"])),
    ] {
        let mut item = entry("sample");
        *item.pointer_mut(path).unwrap() = replacement;
        assert!(record(&item).is_err(), "{path}");
    }
    let mut item = entry("sample");
    item["source"] = json!({"license":"MIT","url":"https://example.invalid/fixture"});
    assert_eq!(record(&item).unwrap(), "sample");
    for url in [
        "http://example.invalid",
        "https://user@example.invalid",
        "https://example.invalid?query",
        "https://example.invalid#frag",
        "https://localhost",
    ] {
        item["source"]["url"] = json!(url);
        assert!(record(&item).is_err());
    }
}

#[test]
fn file_and_line_limits_and_stop_marker_are_enforced() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(dir.path(), "limits").unwrap();
    let file = dir.path().join("input.jsonl");
    for raw in [vec![], vec![b'\n'; 1001], vec![b' '; 4_000_001]] {
        fs::write(&file, &raw).unwrap();
        assert!(ingest(&mut project, &file, None).is_err());
    }
    let raw = vec![b' '; 8193];
    fs::write(&file, &raw).unwrap();
    assert!(ingest(&mut project, &file, Some(&"A".repeat(64))).is_err());
    assert!(project.fresh());
    let report = ingest(&mut project, &file, Some(&sha(&raw))).unwrap();
    assert_eq!(report["quarantined"][0]["reason"], "Record too large.");
    project.set_stop(true).unwrap();
    assert!(ingest(&mut project, &file, None).is_err());
}
