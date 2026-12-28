use super::*;
use std::io::{self, Write};

pub(super) fn panel(cli: &Cli, cmd: &Cmd, watch: u64, width: usize, ascii: bool) -> Result<()> {
    use std::time::{Duration, Instant};
    let end = Instant::now() + Duration::from_secs(watch);
    let rule = if ascii { "-" } else { "─" }.repeat(width);
    let line = |msg: String| {
        let safe = msg
            .chars()
            .filter(|c| !c.is_control())
            .take(width)
            .collect::<String>();
        println!("{safe}");
    };
    loop {
        let row = dispatch(cli, cmd)?;
        let state = if row["stopped"] == true {
            "STOPPED"
        } else {
            "OFFLINE"
        };
        println!("{rule}");
        line(format!(
            "KRYZZ  /  {state}  /  {}",
            row["project"].as_str().unwrap_or_default()
        ));
        println!("{rule}");
        line(format!(
            "{} plans   {} pending   {} notes   {} active skills",
            row["plans"], row["pending"], row["notes"], row["skills"]
        ));
        for role in ["build", "critic", "reviewer"] {
            let route = &row["routes"][role];
            line(format!(
                "{role:<10} {:<12} {}",
                route["provider"].as_str().unwrap_or_default(),
                route["model"].as_str().unwrap_or_default()
            ));
        }
        if let Some(history) = row["history"].as_array().filter(|a| !a.is_empty()) {
            println!("{rule}");
            for item in history.iter().take(5) {
                line(format!(
                    "{}@{}   {}",
                    item[0].as_str().unwrap_or_default(),
                    item[1],
                    item[2].as_str().unwrap_or_default()
                ));
            }
        }
        line("Manual exchange / Docker requires a verified runtime".into());
        io::stdout().flush()?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_secs(1)));
    }
    Ok(())
}

pub(super) fn desktop(check: bool, executable: Option<&Path>) -> Result<Value> {
    ensure!(
        check,
        "Use desktop --check. Launch is disabled in the staged core."
    );
    let target = match executable {
        Some(path) => path.to_owned(),
        None => {
            #[cfg(windows)]
            let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            #[cfg(not(windows))]
            let base = std::env::home_dir().map(|p| p.join(".local/share"));
            base.context("Missing user installation directory.")?
                .join("KryzzEvolution/bin")
                .join(format!("kryzz-desktop{}", std::env::consts::EXE_SUFFIX))
        }
    };
    safe_path(&target)?;
    ensure!(
        target.is_absolute()
            && target.file_name().and_then(|s| s.to_str())
                == Some(&format!("kryzz-desktop{}", std::env::consts::EXE_SUFFIX))
            && target.is_file(),
        "Choose an installed, absolute desktop path."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            target.metadata()?.permissions().mode() & 0o111 != 0,
            "Desktop file is not runnable."
        );
    }
    let marker = target.with_file_name("kryzz-desktop.version");
    safe_path(&marker)?;
    let version = if marker.try_exists()? {
        let v = String::from_utf8(read(&marker, 32)?)?.trim().to_owned();
        ensure!(
            v.strip_prefix("0.3.")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())),
            "Incompatible desktop version."
        );
        Some(v)
    } else {
        None
    };
    Ok(
        json!({"location":if executable.is_some(){"explicit"}else{"user"},"cli_version":env!("CARGO_PKG_VERSION"),"desktop_version":version,"state":"installed"}),
    )
}

pub(super) fn render(cmd: &Cmd, r: &Value, as_json: bool) -> Result<()> {
    if as_json {
        println!("{}", serde_json::to_string(r)?);
        return Ok(());
    }
    let text = |k: &str| r[k].as_str().unwrap_or("");
    match cmd {
        Cmd::Library(_) => library::render(r)?,
        Cmd::Status => {
            let status = if r["stopped"] == true {
                "STOPPED"
            } else {
                "READY"
            };
            println!("KRYZZ  /  {}  /  {status}", text("project"));
            println!(
                "{} runs   {} proposals   {} pending tickets",
                r["runs"].as_array().unwrap().len(),
                r["proposals"].as_object().unwrap().len(),
                r["tickets"].as_array().unwrap().len()
            );
            for (key, pin) in r["suites"].as_object().unwrap() {
                println!(
                    "  {key}    holdout {}    training {}",
                    pin["holdout"].as_str().unwrap_or_default(),
                    pin["train"]
                );
            }
            for (key, p) in r["proposals"].as_object().unwrap() {
                println!(
                    "  {key}    {}    {}",
                    p["state"].as_str().unwrap_or_default(),
                    p["key"].as_str().unwrap_or_default()
                );
            }
            println!("Active   {}\nState    {}", r["active"], text("state_dir"));
        }
        Cmd::Demo => {
            println!(
                "KRYZZ  /  OFFLINE DEMO    {}    0 model calls    USD 0",
                text("project")
            );
            println!("\nThe first label failed on repeated whitespace. The compact tactic lost a protected check and was rejected before holdout.");
            println!(
                "\n{:<14} {:>9} {:>9} {:>9}",
                "Split", "Baseline", "Candidate", "Losses"
            );
            for k in ["train", "validation", "holdout"] {
                let s = &r["comparison"][k];
                println!(
                    "{:<14} {:>9} {:>9} {:>9}",
                    k,
                    format!("{}/{}", s["old_pass"], s["tasks"]),
                    format!("{}/{}", s["new_pass"], s["tasks"]),
                    s["lost_checks"].as_array().unwrap().len()
                )
            }
            println!("\nThe demo approved word-joins@1. A new process reused it on page and a separate kiosk task passed.\n\n{}",text("patch"));
            println!(
                "Evidence   {}\nState      {}",
                r["promotion"]["proposal"].as_str().unwrap(),
                text("state_dir")
            );
        }
        Cmd::Run { .. } if r["checks"].is_array() => {
            let checks = r["checks"].as_array().unwrap();
            println!(
                "{}   {}   {}/{} checks   Skills {}",
                text("id"),
                if r["passed"] == true { "PASS" } else { "FAIL" },
                checks.iter().filter(|v| **v == true).count(),
                checks.len(),
                r["used"]
            );
        }
        Cmd::Review { .. } => println!("{}   PROPOSED\n{}", text("id"), text("diff")),
        Cmd::Benchmark(_) | Cmd::Evolve(_) => {
            println!("{}   {}  {}", text("id"), text("state"), text("reason"));
            for split in ["train", "validation", "holdout"] {
                let s = &r["evidence"][split]["summary"];
                if s.is_object() {
                    println!(
                        "{:<12}  {} → {} of {}   lost checks {}",
                        split, s["old_pass"], s["new_pass"], s["tasks"], s["lost_checks"]
                    )
                }
            }
        }
        Cmd::Providers(_)
        | Cmd::App {
            action: App::Providers(_),
        } => {
            println!(
                "{} matching providers. Offline configuration only.",
                r["count"]
            );
            for row in r["providers"]
                .as_array()
                .context("Missing provider directory.")?
            {
                println!(
                    "{:<18} {:<25} {}",
                    row["id"].as_str().unwrap_or(""),
                    row["title"].as_str().unwrap_or(""),
                    row["via"]
                );
                if r["count"] == 1 {
                    println!(
                        "  Roles   {}\n  Key name   {}\n  {}",
                        row["roles"],
                        row["variable"].as_str().unwrap_or("none"),
                        row["note"].as_str().unwrap_or_default()
                    );
                }
            }
        }
        _ => println!("{}", serde_json::to_string_pretty(r)?),
    }
    Ok(())
}

// Parse only CLI arguments. No shell expansion, command substitution or execution.
fn words(line: &str) -> Result<Vec<String>> {
    let mut args = vec![];
    let mut current = String::new();
    let mut quote = None;
    for c in line.chars() {
        if Some(c) == quote {
            quote = None
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c)
        } else if quote.is_none() && c.is_whitespace() {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current))
            }
        } else {
            current.push(c)
        }
    }
    ensure!(quote.is_none(), "Unclosed quote.");
    if !current.is_empty() {
        args.push(current)
    }
    Ok(args)
}
fn prompt(label: &str) -> Result<String> {
    print!("{label}  /  ");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Ok("exit".to_owned());
    }
    Ok(line.trim().to_owned())
}
pub(super) fn shell(cli: Cli) -> Result<u8> {
    let home = home(cli.home.as_deref())?;
    let project = cli.project.as_deref().unwrap_or("local");
    slug(project)?;
    let send = |args: Vec<String>| {
        let mut argv: Vec<OsString> = vec![
            "kryzz".into(),
            "--home".into(),
            home.clone().into_os_string(),
        ];
        if args.first().is_none_or(|s| s != "demo") {
            argv.extend([OsString::from("-p"), project.into()])
        }
        argv.extend(args.into_iter().map(OsString::from));
        report(execute(argv, false));
    };
    println!("Kryzz Evolution   •   Offline Rust core   •   ? for commands");
    if library::startup(&home, project).is_err() {
        eprintln!("Skill review unavailable. Use library list to inspect the local registry.");
    }
    send(vec!["status".into()]);
    loop {
        let line = prompt(project)?;
        match line.as_str() {
            "" => continue,
            "exit" | "quit" => break,
            "?" | "help" | "palette" => send(vec!["--help".into()]),
            "view" => send(vec!["app".into(), "panel".into()]),
            "routes" => send(vec!["app".into(), "routes".into()]),
            "setup" => {
                let role = prompt("Role")?;
                if !matches!(role.as_str(), "build" | "critic" | "reviewer") {
                    continue;
                }
                let provider = loop {
                    let p = prompt("Provider or ?search")?;
                    if let Some(q) = p.strip_prefix('?') {
                        let mut args = vec!["providers".into(), "--role".into(), role.clone()];
                        if !q.is_empty() {
                            args.push(q.to_owned())
                        }
                        send(args);
                    } else {
                        break p;
                    }
                };
                if provider.is_empty() || provider.starts_with('-') {
                    continue;
                }
                let model = prompt("Model (blank for rules or manual)")?;
                if model.starts_with('-') {
                    continue;
                }
                let mut args = vec!["app".into(), "route".into(), role, provider];
                if !model.is_empty() {
                    args.push(model)
                }
                send(args);
            }
            _ => match words(&line) {
                Ok(a)
                    if a.first()
                        .is_some_and(|s| !s.starts_with('-') && s != "shell") =>
                {
                    send(a)
                }
                _ => eprintln!("Invalid arguments. Type help."),
            },
        }
    }
    Ok(0)
}
