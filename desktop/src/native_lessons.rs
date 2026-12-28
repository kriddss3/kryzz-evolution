//! Read-only, project-bound view of native v0.3.0-rust.1 task lessons.
//! See NATIVE_LESSONS.md for the callback contract and consistency limits.
use kryzz_skills::{Record, Skill};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const UNAVAILABLE: &str = "Native lessons unavailable. Check the selected project and reload.";
const INVALID: &str = "Native lesson history could not be confirmed. Inspect the project in Kryzz.";
const LIMIT: usize = 128;

fn slug(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && !id.contains("..")
        && !id.ends_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn hex(id: &str, length: usize) -> bool {
    id.len() == length
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// The native engine hashes compact sorted JSON with non-ASCII characters
// escaped as UTF-16. These hashes bind the displayed candidate and evidence.
pub(crate) fn digest(mut value: Value) -> String {
    use std::fmt::Write;
    value.sort_all_objects();
    let mut text = String::new();
    for unit in value.to_string().encode_utf16() {
        if unit < 127 {
            text.push(unit as u8 as char);
        } else {
            write!(text, "\\u{unit:04x}").expect("string write");
        }
    }
    format!("{:x}", Sha256::digest(text))
}

// Cross-check the native approval receipt. The core owns verification and
// promotion. The desktop cannot independently replay the verifier from JSON.
fn confirmed(status: &Value, version: &Value, proposal: &Value) -> bool {
    let candidate = &proposal["candidate"];
    let Some(suite) = proposal["suite"].as_str().filter(|s| slug(s)) else {
        return false;
    };
    let trust = &status["suites"][suite];
    let mut original = version.clone();
    let Some(fields) = original.as_object_mut() else {
        return false;
    };
    fields.remove("promotion");
    fields.remove("approved_at");
    proposal["id"] == version["promotion"]
        && proposal["state"] == "approved"
        && proposal["training_ok"] == true
        && candidate == &original
        && candidate["provenance"]["suite"] == suite
        && proposal["content_hash"] == digest(original)
        && trust["holdout"] == "spent"
        && trust["sha256"].as_str().is_some_and(|s| hex(s, 64))
        && proposal["trusted_sha256"] == trust["sha256"]
        && matches!(
            proposal["config"]["backend"].as_str(),
            Some("repair" | "fixture")
        )
        && ["train", "validation", "holdout"].iter().all(|split| {
            let report = &proposal["evidence"][*split];
            report["pairs"].as_array().is_some_and(|v| !v.is_empty())
                && report["summary"]["safe"] == true
                && (*split == "train" || report["summary"]["improved"] == true)
        })
        && proposal["evidence_hash"]
            == digest(json!([
                proposal["evidence"],
                proposal["config"],
                proposal["trusted_sha256"]
            ]))
}

/// Supply a callback bound to one trusted native CLI, home and project. It
/// receives command suffixes only. Discard *all* learned rows on any error.
pub fn read(
    project: &str,
    mut invoke: impl FnMut(&[&str]) -> Result<Value, String>,
) -> Result<Vec<Record>, String> {
    if !slug(project) {
        return Err("Select a valid native project first.".into());
    }
    let mut query = |args: &[&str]| invoke(args).map_err(|_| UNAVAILABLE);
    let status = query(&["status"])?;
    if status["project"] != project || !status["stopped"].is_boolean() {
        return Err(INVALID.into());
    }
    let pointers = status["active"].as_object().ok_or(INVALID)?;
    let proposals = status["proposals"].as_object().ok_or(INVALID)?;
    let skills = query(&["skills"])?;
    let history = skills["history"].as_object().ok_or(INVALID)?;
    let active = skills["active"].as_object().ok_or(INVALID)?;
    if history.len() > LIMIT {
        return Err("Too many learned keys for this view. Inspect the project in Kryzz.".into());
    }
    if pointers.len() != history.len() || active.keys().any(|k| !history.contains_key(k)) {
        return Err(INVALID.into());
    }

    let mut rows = Vec::new();
    let mut promotions = BTreeSet::new();
    for (key, count) in history {
        let count = count.as_u64().filter(|n| *n > 0).ok_or(INVALID)?;
        let current = pointers
            .get(key)
            .and_then(Value::as_u64)
            .filter(|n| *n <= count)
            .ok_or(INVALID)?;
        if !slug(key) || count > proposals.len() as u64 {
            return Err(INVALID.into());
        }
        let versions = query(&["inspect", key])?;
        let versions = versions
            .as_array()
            .filter(|a| a.len() as u64 == count)
            .ok_or(INVALID)?;
        for (i, version) in versions.iter().enumerate() {
            let pin = version["promotion"]
                .as_str()
                .filter(|s| s.strip_prefix("p-").is_some_and(|id| hex(id, 10)))
                .ok_or(INVALID)?;
            let proposal = proposals.get(pin).ok_or(INVALID)?;
            if version["key"] != key.as_str()
                || version["version"] != i + 1
                || version["approved_at"].as_str().is_none_or(str::is_empty)
                || proposal["key"] != key.as_str()
                || proposal["state"] != "approved"
                || !promotions.insert(pin.to_owned())
            {
                return Err(INVALID.into());
            }
        }

        // Zero means deactivated. Show the last approved version as history
        // only. A rollback to a positive pointer keeps that version active.
        let enabled = current > 0;
        let selected = if enabled { current } else { count };
        let version = &versions[selected as usize - 1];
        if active.get(key) != enabled.then_some(version) {
            return Err(INVALID.into());
        }
        let pin = version["promotion"].as_str().ok_or(INVALID)?;
        let body = version["body"]
            .as_str()
            .filter(|s| {
                !s.trim().is_empty()
                    && s.len() <= 4096
                    && s.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
            })
            .ok_or(INVALID)?;
        if !confirmed(&status, version, &query(&["inspect", pin])?) {
            return Err(INVALID.into());
        }
        let state = if enabled { "Active" } else { "Rolled back" };
        let details = if !enabled {
            format!("inactive · last approved v{count}")
        } else if current < count {
            format!("rolled back to v{current} of {count}")
        } else {
            format!("v{current} of {count} approved")
        };
        let document = Skill {
            id: key.clone(),
            title: key.replace(['-', '_'], " "),
            summary: format!("{project} / task · {details}"),
            body: body.into(),
            version: selected.to_string(),
            license: "Private project".into(),
            source: "Kryzz / native task gate".into(),
            pin: pin.into(),
            path: String::new(),
            upstream_sha256: String::new(),
        };
        rows.push(Record {
            key: format!("learned/{key}"),
            scope: "learned".into(),
            enabled,
            locked: true,
            state: state.into(),
            sha256: document.sha256(),
            document,
            previous: None,
            pending: None,
            approval: None,
        });
    }
    if proposals
        .iter()
        .any(|(id, p)| p["state"] == "approved" && !promotions.contains(id))
    {
        return Err(INVALID.into());
    }
    if query(&["status"])? != status {
        return Err("Native project changed during the read. Reload its lessons.".into());
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "p-0123456789";
    const OTHER: &str = "p-1234567890";
    const PROJECT: &str = "retry-lab";
    const KEY: &str = "retry-bounds";

    type Calls = Vec<(Vec<&'static str>, Value)>;

    // Synthetic callback replies preserve the fields this adapter consumes.
    // Tests never open a project or run the CLI.
    fn script(pointer: u64) -> Calls {
        let suite_hash = "a".repeat(64);
        let candidate = json!({"key":KEY,"version":1,"body":"Include equality.",
            "tactic":"inclusive","tags":[KEY],"provenance":{"suite":"retry-v1"}});
        let mut version = candidate.clone();
        version["promotion"] = json!(ID);
        version["approved_at"] = json!("2026-01-01T00:00:00+00:00");
        let report = json!({"pairs":[{"task":"retry","old":{"checks":[false],"passed":false},
            "new":{"checks":[true],"passed":true}}],"summary":{"safe":true,"improved":true}});
        let evidence = json!({"train":report,"validation":report,"holdout":report});
        let config = json!({"backend":"repair"});
        let proposal = json!({
            "id": ID, "state":"approved", "candidate":candidate, "suite":"retry-v1",
            "content_hash":digest(candidate.clone()),"training_ok":true,
            "evidence":evidence,"config":config,"trusted_sha256":suite_hash,
            "evidence_hash":digest(json!([evidence,config,suite_hash]))
        });
        let status = json!({"project":PROJECT,"stopped":false,
            "active":{(KEY):pointer}, "proposals":{(ID):{"key":KEY,"state":"approved"}},
            "suites":{"retry-v1":{"sha256":suite_hash,"holdout":"spent"}}});
        let mut skills = json!({"history":{(KEY):1},"active":{}});
        if pointer > 0 {
            skills["active"][KEY] = version.clone();
        }
        vec![
            (vec!["status"], status.clone()),
            (vec!["skills"], skills),
            (vec!["inspect", KEY], json!([version])),
            (vec!["inspect", ID], proposal),
            (vec!["status"], status),
        ]
    }

    fn replay(calls: Calls) -> Result<Vec<Record>, String> {
        let mut expected = calls.into_iter();
        let result = read(PROJECT, |args| {
            let (command, response) = expected.next().expect("unexpected callback");
            assert_eq!(args, command);
            Ok(response)
        });
        if result.is_ok() {
            assert!(expected.next().is_none());
        }
        result
    }

    #[test]
    fn activation_and_deactivation_retain_only_inert_approved_records() {
        for pointer in [0, 1] {
            let mut calls = script(pointer);
            calls[0].1["stopped"] = json!(true);
            calls[4].1 = calls[0].1.clone();
            let rows = replay(calls).unwrap();
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!(row.key, "learned/retry-bounds");
            assert_eq!(row.scope, "learned");
            assert_eq!(row.enabled, pointer == 1);
            assert_eq!(
                row.state,
                if pointer == 1 {
                    "Active"
                } else {
                    "Rolled back"
                }
            );
            assert_eq!(row.document.pin, ID);
            assert_eq!(row.document.version, "1");
            assert_eq!(row.document.body, "Include equality.");
            assert_eq!(row.sha256, row.document.sha256());
            assert!(
                row.locked
                    && row.previous.is_none()
                    && row.pending.is_none()
                    && row.approval.is_none()
            );
        }
    }

    #[test]
    fn positive_rollback_selects_the_approved_older_version() {
        let mut calls = script(1);
        calls[0].1["proposals"][OTHER] = json!({"state":"approved","key":KEY});
        calls[4].1 = calls[0].1.clone();
        calls[1].1["history"][KEY] = json!(2);
        let mut newer = calls[2].1[0].clone();
        newer["version"] = json!(2);
        newer["promotion"] = json!(OTHER);
        newer["body"] = json!("A later rule.");
        calls[2].1.as_array_mut().unwrap().push(newer);
        let row = replay(calls).unwrap().remove(0);
        assert!(row.enabled && row.document.summary.contains("rolled back to v1 of 2"));
        assert_eq!(row.document.pin, ID);
        assert_eq!(row.document.body, "Include equality.");
    }

    #[test]
    fn unapproved_and_quarantined_items_are_not_lessons() {
        let status = json!({"project":PROJECT,"stopped":false,"active":{},
            "proposals":{(ID):{"key":KEY,"state":"eligible"}}});
        let skills = json!({"active":{},"history":{},"references":[KEY],"quarantine":{(KEY):{}}});
        let calls = vec![
            (vec!["status"], status.clone()),
            (vec!["skills"], skills),
            (vec!["status"], status),
        ];
        assert!(replay(calls.clone()).unwrap().is_empty());
        let mut missing = calls;
        missing[0].1["proposals"][ID]["state"] = json!("approved");
        missing[2].1 = missing[0].1.clone();
        assert!(replay(missing).is_err());
    }

    #[test]
    fn inconsistent_receipts_or_changes_during_read_discard_the_snapshot() {
        for (index, path, value) in [
            (0, "/project", json!("other")),
            (0, "/active/retry-bounds", json!(2)),
            (0, "/suites/retry-v1/holdout", json!("sealed")),
            (0, "/proposals/p-0123456789/state", json!("eligible")),
            (1, "/active/retry-bounds/body", json!("Changed.")),
            (1, "/history/retry-bounds", Value::Null),
            (2, "/0/version", json!(0)),
            (2, "/0/promotion", json!("--help")),
            (3, "/id", json!(OTHER)),
            (3, "/state", json!("rejected")),
            (3, "/candidate/body", json!("Altered.")),
            (3, "/content_hash", json!("0".repeat(64))),
            (3, "/training_ok", json!(false)),
            (3, "/evidence/holdout", Value::Null),
            (3, "/evidence/train/pairs/0/task", json!("other")),
            (3, "/evidence_hash", json!("1".repeat(64))),
            (4, "/active/retry-bounds", json!(0)),
        ] {
            let mut calls = script(1);
            *calls[index].1.pointer_mut(path).unwrap() = value;
            if index == 0 {
                calls[4].1 = calls[0].1.clone();
            }
            assert!(replay(calls).is_err(), "{path}");
        }
        let mut disabled = script(0);
        disabled[2].1[0]["body"] = json!("Unverified history.");
        assert!(replay(disabled).is_err());
    }

    #[test]
    fn invalid_or_excessive_keys_never_reach_inspect_and_errors_are_redacted() {
        assert!(read("--help", |_| panic!("invalid project")).is_err());
        let err = read(PROJECT, |_| Err("private diagnostic".into())).unwrap_err();
        assert_eq!(err, UNAVAILABLE);
        for keys in [
            vec!["--help".to_owned()],
            (0..=LIMIT).map(|i| format!("key-{i}")).collect(),
        ] {
            let mut calls = script(0);
            calls.truncate(2);
            calls[0].1["active"] = json!({});
            calls[1].1["history"] = json!({});
            for key in keys {
                calls[0].1["active"][&key] = json!(0);
                calls[1].1["history"][&key] = json!(1);
            }
            assert!(replay(calls).is_err());
        }
    }

    #[test]
    fn native_digest_escapes_utf16_and_sorts_object_keys() {
        let canonical = r#"{"a":"\u00e9\ud83d\ude03","z":"\u007f"}"#;
        let expected = format!("{:x}", Sha256::digest(canonical));
        assert_eq!(digest(json!({"z":"\u{7f}","a":"é😃"})), expected);
    }
}
