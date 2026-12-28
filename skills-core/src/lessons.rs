//! Read only the existing v1 project snapshot. Never create a project or
//! copy a reference into its active map. Promotion and rollback belong to
//! the original project's verifier and operator decision flow.
use crate::{
    model::{safe_text, slug},
    storage::verify_path,
    Record, Result, Skill,
};
use rusqlite::{limits::Limit, Connection, OpenFlags, OptionalExtension};
use serde_json::Value;
use std::{path::Path, time::Duration};

const BLOCKED: &str = "Project lessons unavailable. Inspect the original ledger with Kryzz.";
pub(crate) fn load(home: &Path, project: &str) -> Result<Vec<Record>> {
    if !slug(project) {
        return Err("Invalid project ID.".into());
    }
    let dir = home.join(format!("project-{project}"));
    let path = dir.join("state.sqlite");
    for name in [
        "state.sqlite",
        "state.sqlite-wal",
        "state.sqlite-shm",
        "state.sqlite-journal",
    ] {
        verify_path(&dir.join(name))?
    }
    if !path.try_exists().map_err(|_| BLOCKED)? {
        return Ok(vec![]);
    }
    let md = path.metadata().map_err(|_| BLOCKED)?;
    if !md.is_file() || md.len() > 96_000_000 {
        return Err(BLOCKED.into());
    }
    let db = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| BLOCKED)?;
    db.busy_timeout(Duration::from_millis(300))
        .map_err(|_| BLOCKED)?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 32_001_024);
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
        .map_err(|_| BLOCKED)?;
    let kind: String = db
        .query_row(
            "SELECT type FROM sqlite_schema WHERE name='snapshot'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| BLOCKED)?;
    if kind != "table" {
        return Err(BLOCKED.into());
    }
    let data: Option<String> = db
        .query_row("SELECT data FROM snapshot WHERE id=1 LIMIT 1", [], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|_| BLOCKED)?;
    let Some(data) = data else { return Ok(vec![]) };
    let d: Value = serde_json::from_str(&data).map_err(|_| BLOCKED)?;
    if d["schema"] != 1 {
        return Err(BLOCKED.into());
    }
    let mut rows = vec![];
    for (scope, store) in [("task", &d), ("app", &d["apps"])] {
        if store.is_null() {
            continue;
        }
        for (key, versions) in store["versions"].as_object().ok_or(BLOCKED)? {
            if !slug(key) || rows.len() >= 128 {
                return Err(BLOCKED.into());
            }
            let v = versions.as_array().ok_or(BLOCKED)?;
            if v.is_empty() {
                continue;
            }
            let active = store["active"][key].as_u64().ok_or(BLOCKED)? as usize;
            let version = if active == 0 { v.len() } else { active };
            let skill = v.get(version - 1).ok_or(BLOCKED)?;
            let (field, status) = if scope == "task" {
                ("promotion", "approved")
            } else {
                ("proposal", "promoted")
            };
            let pin = skill[field].as_str().filter(|s| slug(s)).ok_or(BLOCKED)?;
            let proposal = &store["proposals"][pin];
            let candidate = if scope == "task" {
                &proposal["candidate"]
            } else {
                &proposal["skill"]
            };
            let body = skill["body"]
                .as_str()
                .filter(|s| safe_text(s, 4096, true))
                .ok_or(BLOCKED)?;
            if skill["key"] != key.as_str()
                || skill["version"] != version
                || proposal["state"] != status
                || candidate["key"] != skill["key"]
                || candidate["body"] != skill["body"]
                || candidate["version"] != skill["version"]
            {
                return Err(BLOCKED.into());
            }
            let d = Skill {
                id: key.clone(),
                title: key.replace(['-', '_'], " "),
                summary: format!(
                    "{project} / {scope} lesson · {} approved version(s)",
                    v.len()
                ),
                license: "Private project".into(),
                source: format!("Kryzz / {scope} gate"),
                pin: pin.to_owned(),
                path: String::new(),
                upstream_sha256: String::new(),
                version: version.to_string(),
                body: body.into(),
            };
            let key = if scope == "task" {
                format!("learned/{key}")
            } else {
                format!("learned/app/{key}")
            };
            rows.push(Record {
                key,
                scope: "learned".into(),
                sha256: d.sha256(),
                document: d,
                locked: true,
                enabled: active > 0,
                state: if active > 0 { "Active" } else { "Rolled back" }.into(),
                previous: None,
                pending: None,
                approval: None,
            });
        }
    }
    Ok(rows)
}
