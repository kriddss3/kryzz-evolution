//! Native skill-manager adapter. Only local reference documents can be changed
//! through this interface. Learned records are a view of the project ledger.
use crate::{clean, digest, dump, read, safe_path, sha, slug, write_new, Project};
use anyhow::{bail, ensure, Context, Result};
use clap::{Args, Subcommand, ValueEnum};
use kryzz_skills::{Action, Change, Draft, Library, Record, Skill, Snapshot, SCHEMA};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{self, BufRead, IsTerminal, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Args)]
pub struct LibraryArgs {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Scope {
    All,
    Builtin,
    Installed,
    Learned,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Metadata {
    Offline,
    Online,
}

#[derive(Debug, Args)]
struct Edit {
    /// Exact builtin/ID or installed/ID.
    key: String,
    /// Current document SHA-256. Dismiss requires the pending approval digest.
    #[arg(long)]
    expect: String,
}

impl Edit {
    fn action(&self, change: Change) -> Result<Action> {
        ensure!(
            self.key.starts_with("builtin/") || self.key.starts_with("installed/"),
            "Only reference documents can be edited. Use the project gate for lessons."
        );
        Ok(Action::Set {
            key: self.key.clone(),
            change,
            expect: self.expect.clone(),
        })
    }
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Browse local documents and approved project lessons.
    List {
        #[arg(long, value_enum, default_value = "all")]
        scope: Scope,
        #[arg(long, default_value = "")]
        search: String,
    },
    /// Inspect the complete document, version and attribution.
    Show { key: String },
    /// Read an enabled document as inert, untrusted text.
    Reference { key: String },
    /// Create a new editable JSON template.
    Make { file: PathBuf },
    /// Propose a local JSON or simple Markdown document.
    Stage { file: PathBuf },
    /// Stage only a local SKILL.md or PATH/SKILL.md and show it for review.
    ///
    /// Use simple front matter with name and description, followed by inert
    /// prose. No sibling files are loaded. Approval and enablement are separate.
    DropIn { path: PathBuf },
    /// Scan local updates. Online settings also permit public GitHub metadata checks.
    Check,
    /// Show or set metadata consent. No request is made by this command.
    Settings {
        #[arg(value_enum)]
        mode: Option<Metadata>,
    },
    /// Inspect pending text, differences and exact approval digests.
    Review {
        #[arg(default_value = "all")]
        key: String,
    },
    /// Accept a proposal or update batch. Every accepted document starts disabled.
    Approve { digest: String },
    /// Allow explicit reference access.
    Enable(Edit),
    /// Block reference access.
    Disable(Edit),
    /// Hold the current version during checks.
    Pin(Edit),
    /// Allow checks for newer revisions.
    Unpin(Edit),
    /// Restore the prior document, disabled and pinned.
    Rollback(Edit),
    /// Discard a pending proposal.
    Dismiss(Edit),
    /// Remove an installed library copy, leaving its source file untouched.
    Remove(Edit),
    /// Show the local launch snapshot. Only interactive shell startup offers a check.
    Launch,
}

fn manager<T>(r: kryzz_skills::Result<T>) -> Result<T> {
    // Manager failures must not expose document contents or storage details.
    r.map_err(|_| {
        anyhow::anyhow!(
            "Skill operation blocked. Inspect the document, review digest and private library."
        )
    })
}

fn check_text(id: &str, title: &str, summary: &str, license: &str, body: &str) -> Result<()> {
    slug(id)?;
    for field in [title, summary, license, body] {
        clean(field, 4096, false)?;
    }
    Ok(())
}

fn local_draft(bytes: &[u8], markdown: bool) -> Result<Draft> {
    let draft = manager(Draft::parse(bytes, markdown))?;
    check_text(
        &draft.id,
        &draft.title,
        &draft.summary,
        &draft.license,
        &draft.body,
    )?;
    Ok(draft)
}

fn stage(file: &Path) -> Result<Action> {
    let markdown = match file.extension().and_then(|e| e.to_str()) {
        Some("json") => false,
        Some("md") => true,
        _ => bail!("Select a .json or .md skill document."),
    };
    Ok(Action::Compose(local_draft(
        &read(file, 12_288)?,
        markdown,
    )?))
}

fn drop_in(base: &Path, project: &str, path: &Path) -> Result<Value> {
    ensure!(
        !path.as_os_str().as_encoded_bytes().starts_with(b"//"),
        "Choose a local path."
    );
    safe_path(path)?;
    // A directory is just shorthand for a literal child. Never walk it,
    // discover dependencies, expand includes, or load scripts and assets.
    let file = if path.symlink_metadata()?.is_dir() {
        path.join("SKILL.md")
    } else {
        ensure!(
            path.file_name().is_some_and(|name| name == "SKILL.md"),
            "Select SKILL.md or its containing directory."
        );
        path.to_owned()
    };
    // Bind the receipt and the parsed proposal to a single bounded read.
    let bytes = read(&file, 12_288)?;
    let draft = local_draft(&bytes, true)?;
    let links = regex::Regex::new(r"\]\s*(?:\(|\[|:)|://")?;
    for field in [&draft.title, &draft.summary, &draft.license, &draft.body] {
        clean(&field.replace('\n', " "), 4096, true)?;
        ensure!(!links.is_match(field), "Use plain prose without links.");
    }
    let key = format!("installed/{}", draft.id);
    let s = snapshot(base, project, Action::Compose(draft))?;
    let mut result = review(&s, &key)?;
    result["drop_in"] = json!({"file_sha256":sha(&bytes),"bytes":bytes.len()});
    Ok(result)
}

/// Select the active version or the most recently approved inactive one.
/// No candidate, imported record, rejected proposal or raw run enters this view.
fn learned(p: &Project) -> Result<Vec<Record>> {
    let mut rows = Vec::new();
    for (scope, store) in [("task", &p.data), ("app", &p.data["apps"])] {
        if store.is_null() || (store.get("active").is_none() && store.get("versions").is_none()) {
            continue;
        }
        let versions = store["versions"]
            .as_object()
            .context("Invalid lesson history.")?;
        let pointers = store["active"]
            .as_object()
            .context("Invalid active lessons.")?;
        ensure!(
            pointers.len() == versions.len() && rows.len() + versions.len() <= 128,
            "Invalid or oversized lesson history."
        );
        for (key, history) in versions {
            slug(key)?;
            let history = history.as_array().context("Invalid lesson versions.")?;
            let active = usize::try_from(
                store["active"][key]
                    .as_u64()
                    .context("Missing active pointer.")?,
            )?;
            let version = if active == 0 { history.len() } else { active };
            ensure!(
                (1..=history.len()).contains(&version),
                "Invalid lesson pointer."
            );
            let item = &history[version - 1];
            let (field, status, candidate, hash) = if scope == "task" {
                ("promotion", "approved", "candidate", "content_hash")
            } else {
                ("proposal", "promoted", "skill", "skill_hash")
            };
            let pin = item[field].as_str().context("Missing approval.")?;
            slug(pin)?;
            let proposal = &store["proposals"][pin];
            let mut expected = proposal[candidate].clone();
            ensure!(
                proposal["state"] == status
                    && proposal["id"] == pin
                    && expected["key"] == key.as_str()
                    && expected["version"] == version
                    && proposal[hash] == digest(&expected),
                "Invalid approved lesson."
            );
            expected[field] = json!(pin);
            if scope == "task" {
                expected["approved_at"] = json!(item["approved_at"]
                    .as_str()
                    .context("Missing approval time.")?);
            } else {
                crate::exchange::verify_evidence(p, pin)?;
                expected["provenance"] = proposal["run"].clone();
                expected["evidence"] = proposal["pair"].clone();
            }
            ensure!(expected == *item, "Approved lesson changed.");
            let body = item["body"].as_str().context("Missing lesson text.")?;
            clean(body, 4096, true)?;
            let document = Skill {
                id: key.clone(),
                title: key.replace(['-', '_'], " "),
                summary: format!(
                    "{} / {scope} lesson · {} approved version(s)",
                    p.name,
                    history.len()
                ),
                license: "Private project".into(),
                source: format!("Kryzz / {scope} gate"),
                pin: pin.into(),
                path: String::new(),
                upstream_sha256: String::new(),
                version: version.to_string(),
                body: body.into(),
            };
            rows.push(Record {
                key: if scope == "task" {
                    format!("learned/{key}")
                } else {
                    format!("learned/app/{key}")
                },
                scope: "learned".into(),
                sha256: document.sha256(),
                document,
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

fn snapshot(base: &Path, project: &str, action: Action) -> Result<Snapshot> {
    // Use the real project path. open_read rejects legacy databases and
    // sidecars *before* calling the shared manager, including for List.
    let native = Project::open_read(base, project)?;
    let lessons = native
        .as_ref()
        .map(learned)
        .transpose()?
        .unwrap_or_default();
    let mut s = manager(Library::new(base.to_owned(), project.into()).execute(action))?;
    ensure!(
        s.learned_note.is_empty() && s.items.iter().all(|r| r.scope != "learned"),
        "Cannot mix legacy and native lesson stores."
    );
    // Updates can originate from the local inbox or another user interface.
    // Apply the CLI's additional credential filter before rendering either side.
    for r in s.items.iter().filter(|r| r.scope == "installed") {
        for d in [Some(&r.document), r.pending.as_ref(), r.previous.as_ref()]
            .into_iter()
            .flatten()
        {
            check_text(&d.id, &d.title, &d.summary, &d.license, &d.body)?;
        }
    }
    s.items.extend(lessons);
    Ok(s)
}

// The shared manager also accepts inbox updates. Apply the CLI credential
// guard before it copies a recognized update into private storage.
fn scan(base: &Path, project: &str, explicit_command: bool) -> Result<Snapshot> {
    let current = snapshot(base, project, Action::List)?;
    let inbox = base.join("skill-library/inbox");
    for row in current
        .items
        .iter()
        .filter(|r| r.scope == "installed" && !r.locked && r.pending.is_none())
    {
        let file = inbox.join(format!("{}.json", row.document.id));
        if !file.try_exists()? {
            continue;
        }
        let bytes = read(&file, 12_288)?;
        if let Ok(d) = Draft::parse(&bytes, false) {
            check_text(&d.id, &d.title, &d.summary, &d.license, &d.body)?;
        }
    }
    if !explicit_command && snapshot(base, project, Action::List)?.online {
        bail!("Settings changed. Use library check to request an online scan.");
    }
    snapshot(base, project, Action::Check)
}

fn review(s: &Snapshot, key: &str) -> Result<Value> {
    let mut proposals = Vec::new();
    let mut summaries = Vec::new();
    let catalog = manager(kryzz_skills::catalog())?;
    for row in s.items.iter().filter(|r| key == "all" || key == r.key) {
        if let Some(next) = &row.pending {
            let mut item = json!(row);
            item["pending_sha256"] = json!(next.sha256());
            item["notice"] = json!(catalog.mit_licenses.get(&next.source));
            proposals.push(item);
            summaries.push(row.review_summary().context("Missing proposal summary.")?);
        }
    }
    ensure!(
        key == "all" || !proposals.is_empty(),
        "No pending change for this skill."
    );
    Ok(
        json!({"schema":SCHEMA,"trust":"untrusted-data","proposals":proposals,
        "summaries":summaries,"updates_only":if key=="all"{s.batch.as_ref()}else{None}}),
    )
}

pub fn dispatch(base: &Path, project: &str, args: &LibraryArgs) -> Result<Value> {
    use Command::*;
    let action = match &args.command {
        Make { file } => {
            slug(project)?;
            safe_path(file)?;
            ensure!(
                file.extension().is_some_and(|e| e == "json"),
                "Choose a new .json file."
            );
            write_new(file, &serde_json::to_vec_pretty(&Draft::template())?)?;
            return Ok(json!({"schema":SCHEMA,"created":true}));
        }
        Stage { file } => stage(file)?,
        DropIn { path } => return drop_in(base, project, path),
        Check => Action::Check,
        Settings { mode: Some(mode) } => Action::Network(matches!(mode, Metadata::Online)),
        Approve { digest } => Action::Approve(digest.clone()),
        Enable(e) => e.action(Change::Enable)?,
        Disable(e) => e.action(Change::Disable)?,
        Pin(e) => e.action(Change::Pin)?,
        Unpin(e) => e.action(Change::Unpin)?,
        Rollback(e) => e.action(Change::Rollback)?,
        Dismiss(e) => e.action(Change::Dismiss)?,
        Remove(e) => e.action(Change::Remove)?,
        List { search, .. } => {
            ensure!(search.len() <= 120, "Search text too long.");
            Action::List
        }
        Settings { mode: None } | Launch | Review { .. } | Show { .. } | Reference { .. } => {
            Action::List
        }
    };
    let s = if matches!(action, Action::Check) {
        scan(base, project, true)?
    } else {
        snapshot(base, project, action)?
    };
    let (scope, query) = match &args.command {
        Show { key } | Reference { key } => {
            let r = s
                .find(key)
                .map_err(|_| anyhow::anyhow!("Unknown skill. Use a complete namespaced ID."))?;
            ensure!(
                !matches!(args.command, Reference { .. }) || r.enabled,
                "Enable this reference first."
            );
            let notice = manager(kryzz_skills::catalog())?
                .mit_licenses
                .remove(&r.document.source);
            return Ok(
                json!({"schema":SCHEMA,"key":r.key,"state":r.state,"enabled":r.enabled,
                "sha256":r.sha256,"locked":r.locked,"document":r.document,"notice":notice,
                "previous":r.previous,"trust":"untrusted-data"}),
            );
        }
        Review { key } => return review(&s, key),
        List { scope, search } => (
            match scope {
                Scope::All => "all",
                Scope::Builtin => "builtin",
                Scope::Installed => "installed",
                Scope::Learned => "learned",
            },
            search.as_str(),
        ),
        _ => ("all", ""),
    };
    let items: Vec<_> = s.selected(scope,query).map(|r|json!({
        "key":r.key,"scope":r.scope,"title":r.document.title,"summary":r.document.summary,
        "version":r.document.version,"source":r.document.source,"license":r.document.license,
        "pin":r.document.pin,"sha256":r.sha256,"state":r.state,"enabled":r.enabled,"locked":r.locked,
        "update":r.pending.as_ref().map(|d|&d.version)
    })).collect();
    Ok(
        json!({"schema":SCHEMA,"items":items,"count":items.len(),"online":s.online,
        "sources":s.sources,"last_scan":s.last_scan,"checked":s.checked,"message":s.message,
        "learned_note":s.learned_note}),
    )
}

/// An explicit selection of enabled reference documents for a manual packet.
/// Semver references never enter the learned-skill namespace or scoring gate.
pub fn context(p: &Project, keys: &[String], max_bytes: usize) -> Result<Vec<Value>> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    p.check()?;
    ensure!(max_bytes <= 8192, "Library context exceeds the byte limit.");
    let root = p.root.parent().context("Missing project home.")?;
    let s = snapshot(root, &p.name, Action::List)?;
    let catalog = manager(kryzz_skills::catalog())?;
    let mut refs = Vec::new();
    let mut seen = HashSet::new();
    for key in keys {
        ensure!(seen.insert(key), "Duplicate library selection.");
        let r = s
            .find(key)
            .map_err(|_| anyhow::anyhow!("Unknown skill. Use a complete namespaced ID."))?;
        let d = &r.document;
        ensure!(r.enabled && matches!(r.scope.as_str(),"builtin"|"installed"),
            "Select an enabled built-in or installed reference. The project gate selects learned skills.");
        if r.scope == "builtin" {
            ensure!(
                catalog.builtins.contains(d),
                "Use a reviewed built-in from this release."
            );
        } else {
            // Personal documents may be viewed literally. Prompt export has
            // the stricter inert-prose boundary used for all project advice.
            clean(&d.body.replace('\n', " "), 4096, true)?;
            clean(&d.license, 60, true)?;
        }
        refs.push(
            json!({"key":key,"scope":r.scope,"version":d.version,"sha256":r.sha256,
            "trust":"untrusted-data","body":d.body,"license":d.license,"source":d.source,
            "pin":d.pin,"notice":catalog.mit_licenses.get(&d.source)}),
        );
        ensure!(
            dump(&refs).len() <= max_bytes,
            "Selected documents and notices exceed the library context budget."
        );
    }
    Ok(refs)
}

fn document(w: &mut impl Write, doc: &Value, sha: &Value) -> Result<()> {
    let get = |key: &str| doc[key].as_str().unwrap_or_default();
    writeln!(
        w,
        "  {}   v{}   {}",
        get("title"),
        get("version"),
        get("license")
    )?;
    writeln!(
        w,
        "  {}\n  {}   {}",
        get("summary"),
        get("source"),
        get("pin")
    )?;
    if !get("path").is_empty() {
        writeln!(w, "  {}   {}", get("path"), get("upstream_sha256"))?;
    }
    writeln!(
        w,
        "  SHA-256   {}",
        sha.as_str().context("Missing document hash.")?
    )?;
    for line in get("body").lines() {
        writeln!(w, "    | {line}")?;
    }
    Ok(())
}

fn display(w: &mut impl Write, row: &Value) -> Result<()> {
    let get = |key: &str| row[key].as_str().unwrap_or_default();
    if row["created"] == true {
        writeln!(w, "Draft saved. Edit it before using library stage.")?;
    } else if row["document"].is_object() {
        writeln!(w, "{}   {}   /   untrusted text", get("key"), get("state"))?;
        document(w, &row["document"], &row["sha256"])?;
        if let Some(version) = row["previous"]["version"].as_str() {
            writeln!(w, "  Rollback target   v{version}")?;
        }
        if let Some(notice) = row["notice"].as_str() {
            writeln!(w, "{notice}")?;
        }
    } else if let Some(proposals) = row["proposals"].as_array() {
        if let Some(hash) = row["drop_in"]["file_sha256"].as_str() {
            writeln!(w, "Staged SKILL.md   /   file SHA-256   {hash}")?;
        }
        writeln!(w, "{} proposal(s)   /   untrusted text", proposals.len())?;
        for (index, p) in proposals.iter().enumerate() {
            writeln!(
                w,
                "\n{}   {}",
                p["key"].as_str().unwrap_or_default(),
                row["summaries"][index].as_str().unwrap_or_default()
            )?;
            if p["state"] != "Review install" {
                writeln!(w, "Current")?;
                document(w, &p["document"], &p["sha256"])?;
            }
            writeln!(w, "Proposed   /   disabled after approval")?;
            document(w, &p["pending"], &p["pending_sha256"])?;
            if let Some(notice) = p["notice"].as_str() {
                writeln!(w, "{notice}")?;
            }
            writeln!(
                w,
                "Approval digest   {}",
                p["approval"].as_str().context("Missing approval digest.")?
            )?;
        }
        if let Some(batch) = row["updates_only"].as_str() {
            writeln!(w, "Updates only   /   {batch}")?;
        }
        if !proposals.is_empty() {
            writeln!(
                w,
                "Use library approve DIGEST only after reviewing the full change."
            )?;
        }
    } else {
        writeln!(w, "{}", get("message"))?;
        let mode = if row["online"] == true {
            "GitHub metadata allowed on explicit checks"
        } else {
            "Offline"
        };
        writeln!(w, "{mode}   /   {} documents", row["count"])?;
        if let Some(sources) = row["sources"].as_object() {
            for (name, status) in sources {
                writeln!(
                    w,
                    "  {name}   {}   {}",
                    status["state"].as_str().unwrap_or_default(),
                    status["pin"].as_str().unwrap_or_default()
                )?;
            }
        }
        let mut pending = false;
        for r in row["items"].as_array().context("Missing library items.")? {
            let text = |key: &str| r[key].as_str().unwrap_or_default();
            writeln!(
                w,
                "  {:<36}  {:<10}  {:<16}  {}{}",
                text("key"),
                text("version"),
                text("state"),
                text("title"),
                if r["locked"] == true {
                    "  [pinned]"
                } else {
                    ""
                }
            )?;
            pending |= !r["update"].is_null();
        }
        if pending {
            writeln!(w, "Inspect pending documents with library review all.")?;
        }
    }
    Ok(())
}

pub fn render(row: &Value) -> Result<()> {
    display(&mut io::stdout().lock(), row)
}

/// Called once by the interactive shell. Redirection never opens the library.
pub fn startup(base: &Path, project: &str) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Ok(());
    }
    offer(
        base,
        project,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
    )
}

fn offer(base: &Path, project: &str, input: &mut impl BufRead, out: &mut impl Write) -> Result<()> {
    let s = snapshot(base, project, Action::List)?;
    writeln!(
        out,
        "SKILLS   /   {} updates awaiting review",
        s.updates().count()
    )?;
    if s.online {
        writeln!(
            out,
            "GitHub metadata is enabled. Use library check separately to request it."
        )?;
        write!(out, "Review pending local changes now? [y/N] ")?;
    } else {
        write!(
            out,
            "Check all skills now (local versions only, offline)? [y/N] "
        )?;
    }
    out.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        return Ok(());
    }
    let reviewed = if s.online {
        snapshot(base, project, Action::List)?
    } else {
        let checked = scan(base, project, false)?;
        writeln!(out, "{}", checked.message)?;
        checked
    };
    display(out, &review(&reviewed, "all")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_defaults_to_no_and_consent_only_proposes_local_changes() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let run = |action| snapshot(home, "studio", action).unwrap();
        let answer = |mut input: &[u8]| {
            let mut output = Vec::new();
            offer(home, "studio", &mut input, &mut output).unwrap();
            String::from_utf8(output).unwrap()
        };
        assert!(answer(b"\n").contains("[y/N]"));
        assert_eq!(run(Action::List).last_scan, 0);
        run(Action::Compose(Draft::template()));
        let preview = answer(b"yes\n");
        assert!(preview.contains("Approval digest"));
        let after = run(Action::List);
        assert_ne!(after.last_scan, 0);
        assert_eq!(after.checked, 0);
        assert_eq!(
            after.find("installed/example-review").unwrap().state,
            "Review install"
        );
        assert!(!home.join("project-studio").exists());
    }

    #[test]
    fn startup_with_metadata_enabled_only_shows_pending_reviews() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        snapshot(home, "studio", Action::Network(true)).unwrap();
        let mut out = Vec::new();
        offer(home, "studio", &mut &b"y\n"[..], &mut out).unwrap();
        assert!(String::from_utf8(out)
            .unwrap()
            .contains("library check separately"));
        let after = snapshot(home, "studio", Action::List).unwrap();
        assert_eq!((after.checked, after.last_scan), (0, 0));
        assert!(after.sources.is_empty());
    }
}
