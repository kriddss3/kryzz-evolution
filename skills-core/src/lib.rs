//! Bounded, inert skill references for both the CLI and the native GUI.
//! Opening the library never checks a remote source. Neither a check nor
//! approving a document can authorize code, spend or learning.
#![forbid(unsafe_code)]

mod lessons;
mod model;
#[cfg(test)]
mod registry_tests;
mod sources;
mod storage;
use model::{hash, newer, slug, valid_hash, Entry, Journal};
pub use model::{Action, Catalog, Change, Draft, Record, Skill, Snapshot};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use storage::{small_file, Store};

pub type Result<T> = std::result::Result<T, String>;
const MAX_INSTALLED: usize = 32;
const INVALID: &str = "Invalid skill library. Restore a verified private backup.";
const STALE: &str = "The selection changed. Inspect the current document and review again.";
const WAIT: &str = "Review or dismiss the existing proposal first.";
const LOCKED: &str = "This version is pinned. Unpin it before checking changes.";
pub const SCHEMA: &str = "kryzz.library/v1";

#[derive(Debug, Clone)]
pub struct Library {
    pub home: PathBuf,
    pub project_home: PathBuf,
    pub project: String,
}
impl Default for Library {
    fn default() -> Self {
        let home = std::env::home_dir()
            .map(|d| d.join(".kryzz-evolution"))
            .unwrap_or_default();
        Self::new(home, "local".into())
    }
}
pub fn catalog() -> Result<Catalog> {
    let doc: Catalog =
        serde_json::from_str(include_str!("../data/catalog.json")).map_err(|_| INVALID)?;
    let mut seen = std::collections::BTreeSet::new();
    for s in &doc.builtins {
        s.validate()?;
        if !seen.insert(&s.id) {
            return Err(INVALID.into());
        }
        match s.source.as_str() {
            "Kryzz" if s.pin == "bundled" && s.license == "Apache-2.0" && s.path.is_empty() => {}
            _ if sources::PINS.contains(&(s.source.as_str(), s.pin.as_str()))
                && s.license == "MIT"
                && valid_hash(&s.upstream_sha256)
                && s.path.ends_with("SKILL.md")
                && doc.mit_licenses.contains_key(&s.source) => {}
            _ => return Err(INVALID.into()),
        }
    }
    Ok(doc)
}

fn unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn validate(j: &Journal) -> Result<()> {
    if j.records.len() > MAX_INSTALLED + 64
        || j.records
            .keys()
            .filter(|k| k.starts_with("installed/"))
            .count()
            > MAX_INSTALLED
        || j.sources.len() > 2
    {
        return Err(INVALID.into());
    }
    for (key, e) in &j.records {
        let (scope, id) = key.split_once('/').ok_or(INVALID)?;
        if !matches!(scope, "builtin" | "installed")
            || !slug(id)
            || e.current.is_none()
                && (e.pending.is_none() || e.previous.is_some() || e.enabled || e.locked)
            || e.pending.is_some() && e.locked
        {
            return Err(INVALID.into());
        }
        for doc in [e.current.as_ref(), e.pending.as_ref(), e.previous.as_ref()]
            .into_iter()
            .flatten()
        {
            doc.validate()?;
            if scope == "installed" {
                let input = Draft {
                    id: doc.id.clone(),
                    title: doc.title.clone(),
                    summary: doc.summary.clone(),
                    version: doc.version.clone(),
                    license: doc.license.clone(),
                    body: doc.body.clone(),
                };
                if input.document().as_ref().ok() != Some(doc) {
                    return Err(INVALID.into());
                }
            } else if !matches!(
                doc.source.as_str(),
                "Kryzz" | "wshobson/agents" | "miqdadbadjuber/anti-slop"
            ) {
                return Err(INVALID.into());
            }
            if doc.id != id {
                return Err(INVALID.into());
            }
        }
        if let (Some(old), Some(next)) = (&e.current, &e.pending) {
            if !newer(next, old)? {
                return Err(INVALID.into());
            }
        }
    }
    for (name, v) in &j.sources {
        if !sources::PINS.iter().any(|(repo, _)| *repo == name.as_str())
            || !matches!(v.state.as_str(), "offline" | "checked")
            || (v.state == "offline" && !v.pin.is_empty())
            || (v.state == "checked"
                && (v.pin.len() != 40 || !v.pin.bytes().all(|b| b.is_ascii_hexdigit())))
        {
            return Err(INVALID.into());
        }
    }
    Ok(())
}

fn initial(c: &Catalog) -> Journal {
    let records = c
        .builtins
        .iter()
        .map(|s| {
            (
                format!("builtin/{}", s.id),
                Entry {
                    current: Some(s.clone()),
                    enabled: true,
                    ..Entry::default()
                },
            )
        })
        .collect();
    Journal {
        records,
        ..Journal::default()
    }
}

fn local_file(path: &Path) -> Result<Skill> {
    let md = match path.extension().and_then(|v| v.to_str()) {
        Some("md") => true,
        Some("json") => false,
        _ => return Err("Choose a .json or .md document.".into()),
    };
    Draft::parse(&small_file(path, 12_288)?, md)?.document()
}

fn submit(j: &mut Journal, doc: Skill) -> Result<String> {
    let key = format!("installed/{}", doc.id);
    if !j.records.contains_key(&key)
        && j.records
            .keys()
            .filter(|k| k.starts_with("installed/"))
            .count()
            >= MAX_INSTALLED
    {
        return Err("Installed library full. Review and remove unused items first.".into());
    }
    let e = j.records.entry(key).or_default();
    if e.locked {
        return Err(LOCKED.into());
    }
    if e.pending.is_some() {
        return Err(WAIT.into());
    }
    if let Some(old) = &e.current {
        if !newer(&doc, old)? {
            return Err(
                "Choose a newer version. Equal versions and downgrades are blocked.".into(),
            );
        }
    }
    let msg = format!(
        "Review installed/{} {}. Approval leaves it disabled.",
        doc.id, doc.version
    );
    e.pending = Some(doc);
    Ok(msg)
}
fn render(j: &Journal, c: &Catalog) -> Result<Vec<Record>> {
    let mut rows = j
        .records
        .iter()
        .map(|(k, e)| Record::from_entry(k, e))
        .collect::<Result<Vec<_>>>()?;
    rows.sort_by_key(|r| {
        c.builtins
            .iter()
            .position(|s| r.scope == "builtin" && s.id == r.document.id)
            .unwrap_or(usize::MAX)
    });
    Ok(rows)
}
fn batch(rows: &[Record]) -> Option<String> {
    let approvals: Vec<_> = rows
        .iter()
        .filter(|r| r.state == "Review update")
        .filter_map(|r| r.approval.as_deref())
        .collect();
    (!approvals.is_empty())
        .then(|| hash(serde_json::to_vec(&("kryzz.review-batch/v1", approvals)).expect("strings")))
}
fn approve(j: &mut Journal, c: &Catalog, token: &str) -> Result<String> {
    let rows = render(j, c)?;
    if !valid_hash(token) {
        return Err(STALE.into());
    }
    let group = batch(&rows).as_deref() == Some(token);
    let mut accepted = 0;
    for row in &rows {
        if (group && row.state == "Review update") || row.approval.as_deref() == Some(token) {
            let e = j.records.get_mut(&row.key).ok_or(STALE)?;
            if e.locked {
                return Err(LOCKED.into());
            }
            let doc = e.pending.take().ok_or(STALE)?;
            if row.scope == "builtin" && !c.builtins.contains(&doc) {
                return Err(STALE.into());
            }
            e.previous = e.current.replace(doc);
            e.enabled = false;
            accepted += 1;
        }
    }
    if accepted == 0 {
        return Err(STALE.into());
    }
    Ok(format!(
        "Approved {accepted} document(s). Enable each separately after review."
    ))
}
fn modify(j: &mut Journal, key: String, change: Change, expect: String) -> Result<String> {
    if key.starts_with("learned/") {
        return Err("Use the project’s verified approval or rollback flow.".into());
    }
    let e = j.records.get_mut(&key).ok_or("Unknown reference.")?;
    let snapshot = Record::from_entry(&key, e)?;
    let expected = if change == Change::Dismiss {
        snapshot.approval.as_deref().ok_or("Nothing to dismiss.")?
    } else {
        &snapshot.sha256
    };
    if expected != expect {
        return Err(STALE.into());
    }
    if change == Change::Dismiss {
        e.pending = None;
        if e.current.is_none() {
            j.records.remove(&key);
        }
        return Ok("Proposal dismissed. Current skills were preserved.".into());
    }
    if e.current.is_none() {
        return Err("Approve this document before activation.".into());
    }
    match change {
        Change::Enable | Change::Disable => e.enabled = change == Change::Enable,
        Change::Pin | Change::Unpin => {
            if e.pending.is_some() {
                return Err(WAIT.into());
            }
            e.locked = change == Change::Pin;
        }
        Change::Rollback => {
            if e.locked {
                return Err(LOCKED.into());
            }
            if e.pending.is_some() {
                return Err(WAIT.into());
            }
            let old = e.previous.take().ok_or("No previous version.")?;
            e.current = Some(old);
            e.enabled = false;
            e.locked = true;
            return Ok("Previous version restored, disabled and pinned.".into());
        }
        Change::Remove if key.starts_with("installed/") => {
            if e.pending.is_some() {
                return Err(WAIT.into());
            }
            j.records.remove(&key);
            return Ok("Local copy removed. The input file was not changed.".into());
        }
        _ => return Err("Only personal imports can be removed.".into()),
    }
    Ok(format!("Updated {key}."))
}

// Scan at most one designated inbox document per existing import. A local
// manifest cannot choose a different path or update a built-in or learned item.
fn scan(j: &mut Journal, c: &Catalog, inbox: &Path) -> Result<usize> {
    let mut skipped = 0;
    for doc in &c.builtins {
        let entry = j.records.entry(format!("builtin/{}", doc.id)).or_default();
        if entry.locked || entry.pending.is_some() {
            continue;
        }
        match &entry.current {
            Some(old) if !newer(doc, old)? => {
                if old.version == doc.version && old != doc {
                    skipped += 1
                }
            }
            _ => entry.pending = Some(doc.clone()),
        }
    }
    for (key, e) in &mut j.records {
        if !key.starts_with("installed/") || e.locked || e.pending.is_some() {
            continue;
        }
        let Some(old) = e.current.as_ref() else {
            continue;
        };
        let path = inbox.join(format!("{}.json", old.id));
        if matches!(path.try_exists(), Ok(false)) {
            continue;
        }
        match local_file(&path) {
            Ok(new) if new.id == old.id && newer(&new, old)? => e.pending = Some(new),
            Ok(same) if same == *old => {}
            _ => skipped += 1,
        }
    }
    Ok(skipped)
}

impl Library {
    pub fn new(home: PathBuf, project: String) -> Self {
        Library {
            project_home: home.clone(),
            home,
            project,
        }
    }
    pub fn execute(&self, action: Action) -> Result<Snapshot> {
        self.execute_with(action, unix(), sources::check_sources)
    }
    fn execute_with(
        &self,
        action: Action,
        now: u64,
        fetch: impl FnOnce(Duration) -> BTreeMap<String, sources::SourceStatus>,
    ) -> Result<Snapshot> {
        if !slug(&self.project) {
            return Err("Choose a valid project ID.".into());
        }
        let c = catalog()?;
        let mut store = Store::open(&self.home)?;
        let prior = store.load()?;
        let initial_write = prior.is_none();
        let mut j = prior.unwrap_or_else(|| initial(&c));
        validate(&j)?;
        let save = initial_write || !matches!(action, Action::List);
        let mut message = match action {
            Action::List => String::new(),
            Action::Stage(path) => submit(&mut j, local_file(&path)?)?,
            Action::Compose(draft) => submit(&mut j, draft.document()?)?,
            Action::Approve(token) => approve(&mut j, &c, &token)?,
            Action::Set {
                key,
                change,
                expect,
            } => modify(&mut j, key, change, expect)?,
            Action::Network(enabled) => {
                j.online = enabled;
                if enabled {
                    "GitHub metadata allowed only on Check all."
                } else {
                    "Offline. Checks stay on this device."
                }
                .into()
            }
            Action::Check => {
                let ttl = if j.sources.values().any(|s| s.state == "offline") {
                    900
                } else {
                    21_600
                };
                let note = if !j.online {
                    "Offline · local only"
                } else if j.checked > 0 && j.checked <= now && now - j.checked < ttl {
                    "Cached GitHub metadata"
                } else {
                    let previous_check = j.checked;
                    drop(store);
                    let result = fetch(Duration::from_secs(5));
                    store = Store::open(&self.home)?;
                    j = store.load()?.ok_or(STALE)?;
                    validate(&j)?;
                    if !j.online || j.checked != previous_check {
                        return Err("Settings changed during the check. Refresh and retry.".into());
                    }
                    j.checked = now;
                    let offline = result.values().any(|s| s.state == "offline");
                    j.sources = result;
                    if offline {
                        "GitHub unavailable or incomplete"
                    } else {
                        "GitHub metadata checked"
                    }
                };
                let skipped = scan(&mut j, &c, &store.inbox)?;
                j.last_scan = now;
                let pending = j
                    .records
                    .values()
                    .filter(|e| e.current.is_some() && e.pending.is_some())
                    .count();
                format!("{note} · {pending} update(s) to review · {skipped} invalid or stale.")
            }
        };
        validate(&j)?;
        if save {
            store.save(&j)?
        }
        drop(store);
        let mut items = render(&j, &c)?;
        let approvals = batch(&items);
        let learned_note = match lessons::load(&self.project_home, &self.project) {
            Ok(rows) => {
                items.extend(rows);
                String::new()
            }
            Err(e) => e,
        };
        if matches!(message.as_str(), "") {
            message = "Local catalog. No network check requested.".into()
        }
        Ok(Snapshot {
            schema: SCHEMA,
            items,
            online: j.online,
            checked: j.checked,
            last_scan: j.last_scan,
            sources: j.sources,
            batch: approvals,
            message,
            learned_note,
        })
    }
}

/// Create a new inert template. Never overwrite a local file or follow a redirect.
pub fn write_draft(path: &Path) -> Result<()> {
    use std::io::Write;
    storage::verify_path(path)?;
    if path.extension().is_none_or(|v| v != "json") {
        return Err("Choose a new .json document.".into());
    }
    let mut f = std::fs::File::create_new(path)
        .map_err(|_| "Choose a new .json document in a private folder.")?;
    f.write_all(&serde_json::to_vec_pretty(&Draft::template()).expect("strings"))
        .map_err(|_| "Could not save the draft.".into())
}
