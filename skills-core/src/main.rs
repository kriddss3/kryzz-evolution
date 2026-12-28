#![forbid(unsafe_code)]
use kryzz_skills::{catalog, Action, Change, Library, Record, Result, Skill, Snapshot, SCHEMA};
use serde_json::json;
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

const HELP: &str = "kryzz-skills [--home DIR] [-p ID] [--json] COMMAND
  list [--scope builtin|installed|learned] [--search TEXT]
  show KEY                  Inspect a named document and provenance
  reference KEY             Read an enabled checklist as untrusted data
  make NEW.json             Write an editable example without activating it
  stage FILE                Reviewable local .json or simple SKILL.md
  check                     Compare local versions and optional upstream pins
  settings [online|offline] Allow or block metadata access on explicit checks
  review [KEY|all]          Inspect proposed contents and approval digests
  approve DIGEST            Accept exactly the reviewed proposal or update batch
  enable|disable|pin|unpin|rollback|remove KEY --expect SHA256
  dismiss KEY --expect APPROVAL_DIGEST
  launch                    Offer an interactive update check

Keys use builtin/, installed/ or learned/. No subcommand runs skill text.";

fn info(s: &Skill) {
    println!(
        "  {}   v{}   {}\n  {}\n  {} · {}\n  SHA-256  {}",
        s.title,
        s.version,
        s.license,
        s.summary,
        s.source,
        s.pin,
        s.sha256()
    );
    if !s.path.is_empty() {
        println!(
            "  File  {}\n  Upstream SHA-256  {}",
            s.path, s.upstream_sha256
        )
    }
    for line in s.body.lines() {
        println!("  │ {line}")
    }
}
fn show_row(r: &Record, review: bool) {
    println!(
        "\n{}    {}{}",
        r.key,
        r.state,
        if r.locked { " · pinned" } else { "" }
    );
    if review {
        if let Some(summary) = r.review_summary() {
            println!("  {summary}");
        }
    }
    if r.state != "Review install" || !review {
        info(&r.document)
    }
    if review {
        if let (Some(doc), Some(token)) = (&r.pending, &r.approval) {
            println!("  Proposed version  /  disabled after approval");
            info(doc);
            println!("  Approval digest  {token}");
        }
    } else if let Some(prev) = &r.previous {
        println!("  Rollback target  {}  {}", prev.version, prev.sha256());
    }
}
fn summary(snapshot: &Snapshot) {
    println!("{}", snapshot.message);
    println!(
        "Network checks {}. {} update(s) awaiting review.",
        if snapshot.online {
            "allowed on request"
        } else {
            "disabled"
        },
        snapshot.updates().count()
    );
    for (repo, status) in &snapshot.sources {
        let changed = status.state == "checked"
            && snapshot
                .items
                .iter()
                .any(|r| r.document.source == *repo && r.document.pin != status.pin);
        println!(
            "  {}   {}   {}{}",
            repo,
            status.state,
            status.pin,
            if changed {
                " · upstream moved, curated review required"
            } else {
                ""
            }
        );
    }
    if !snapshot.learned_note.is_empty() {
        println!("{}", snapshot.learned_note)
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Blocked. {e}");
        std::process::exit(2)
    }
}
fn run() -> Result<()> {
    let mut argv = std::env::args_os()
        .skip(1)
        .map(|x| {
            x.into_string()
                .map_err(|_| "Use UTF-8 arguments.".to_string())
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter();
    let mut library = Library::default();
    let mut json_mode = false;
    let command = loop {
        match argv.next().as_deref() {
            Some("--home") => {
                let p = PathBuf::from(argv.next().ok_or("Missing home.")?);
                library.home = p.clone();
                library.project_home = p;
            }
            Some("-p" | "--project") => {
                library.project = argv.next().ok_or("Missing project ID.")?
            }
            Some("--json") => json_mode = true,
            Some("-h" | "--help" | "help") => {
                println!("{HELP}");
                return Ok(());
            }
            Some("--version") => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some(s) => break s.to_string(),
            None => break "launch".into(),
        }
    };
    let args = argv.collect::<Vec<_>>();
    let tail = args.iter().map(|x| x.as_str()).collect::<Vec<_>>();
    let mut scope = "all";
    let mut query = "";
    let invalid = "Invalid library command or arguments. Use --help.";
    let action = match (command.as_str(), tail.as_slice()) {
        ("launch", []) if json_mode => Action::List,
        ("launch", []) => {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Ok(());
            }
            let s = library.execute(Action::List)?;
            let mode = if s.online {
                "local versions and GitHub commit metadata"
            } else {
                "local versions only · offline"
            };
            println!(
                "\nSKILLS   /   {} updates waiting for approval",
                s.updates().count()
            );
            print!("Check all skills now ({mode})?  [y/N]  ");
            io::stdout().flush().map_err(|_| invalid)?;
            let mut input = String::new();
            io::stdin().read_line(&mut input).map_err(|_| invalid)?;
            if !matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
                return Ok(());
            }
            Action::Check
        }
        ("make", [path]) => {
            kryzz_skills::write_draft(&PathBuf::from(path))?;
            if json_mode {
                println!("{}", json!({"schema":SCHEMA,"created":true}))
            } else {
                println!("Draft saved. Edit the local example, then stage it for review.")
            }
            return Ok(());
        }
        ("settings", ["online"]) => Action::Network(true),
        ("settings", ["offline"]) => Action::Network(false),
        ("settings" | "review", []) | ("review" | "show" | "reference", [_]) => Action::List,
        ("check", []) => Action::Check,
        ("stage", [file]) => Action::Stage(PathBuf::from(file)),
        ("approve", [token]) => Action::Approve(token.to_string()),
        ("list", opts) => {
            for pair in opts.chunks(2) {
                match pair {
                    ["--scope", s @ ("all" | "builtin" | "installed" | "learned")] => scope = s,
                    ["--search", q] if q.len() <= 120 => query = q,
                    _ => return Err(invalid.into()),
                }
            }
            Action::List
        }
        (cmd, [key, "--expect", hash]) => {
            let change = match cmd {
                "enable" => Change::Enable,
                "disable" => Change::Disable,
                "pin" => Change::Pin,
                "unpin" => Change::Unpin,
                "rollback" => Change::Rollback,
                "dismiss" => Change::Dismiss,
                "remove" => Change::Remove,
                _ => return Err(invalid.into()),
            };
            Action::Set {
                key: key.to_string(),
                change,
                expect: hash.to_string(),
            }
        }
        _ => return Err(invalid.into()),
    };
    let s = library.execute(action)?;
    match command.as_str() {
        "reference" | "show" => {
            let r = s.find(tail[0])?;
            if command == "reference" && !r.enabled {
                return Err("Enable this reference first.".into());
            }
            let license = catalog()?.mit_licenses.remove(&r.document.source);
            if json_mode {
                println!(
                    "{}",
                    json!({"schema":SCHEMA,"key":r.key,"state":r.state,"enabled":r.enabled,
                    "sha256":r.sha256,"locked":r.locked,"document":r.document,"notice":license,
                    "previous":r.previous,"trust":"untrusted-data"})
                );
            } else {
                println!("REFERENCE TEXT   /   inert data");
                show_row(r, false);
                if let Some(notice) = license {
                    println!("\n{notice}")
                }
            }
        }
        "review" => {
            let key = tail.first().copied().unwrap_or("all");
            let pending: Vec<_> = s
                .items
                .iter()
                .filter(|r| r.pending.is_some() && (key == "all" || key == r.key))
                .collect();
            if key != "all" && pending.is_empty() {
                return Err("No pending change for this skill.".into());
            }
            let all = if key == "all" { s.batch.as_ref() } else { None };
            if json_mode {
                println!(
                    "{}",
                    json!({"schema":SCHEMA,"trust":"untrusted-data","proposals":pending,"summaries":pending.iter().filter_map(|p|p.review_summary()).collect::<Vec<_>>(),"updates_only":all})
                );
            } else {
                println!(
                    "REVIEW   /   {} proposal(s)   /   untrusted text only",
                    pending.len()
                );
                for r in pending {
                    show_row(r, true)
                }
                if let Some(digest) = all {
                    println!("\nUpdate batch digest (excludes new installs)  {digest}")
                }
                println!("Use library approve DIGEST only after checking the complete changes.");
            }
        }
        _ => {
            let rows = s.selected(scope, query).collect::<Vec<_>>();
            if json_mode {
                let items:Vec<_>=rows.iter().map(|r|json!({"key":r.key,"scope":r.scope,"title":r.document.title,
                    "summary":r.document.summary,"version":r.document.version,"source":r.document.source,
                    "license":r.document.license,"pin":r.document.pin,"sha256":r.sha256,"state":r.state,
                    "enabled":r.enabled,"locked":r.locked,"update":r.pending.as_ref().map(|d|&d.version)})).collect();
                println!(
                    "{}",
                    json!({"schema":SCHEMA,"items":items,"count":items.len(),"online":s.online,
                   "sources":s.sources,"last_scan":s.last_scan,"checked":s.checked,"message":s.message,"learned_note":s.learned_note})
                );
            } else {
                summary(&s);
                if command == "list" {
                    for row in rows {
                        println!(
                            "  {:<40} {:<12} {:<16} {}",
                            row.key, row.document.version, row.state, row.document.title
                        );
                    }
                }
                if s.items.iter().any(|r| r.pending.is_some()) {
                    println!(
                        "Inspect the changes with library review all. Nothing is auto-installed."
                    )
                }
            }
        }
    }
    Ok(())
}
