#![forbid(unsafe_code)]
mod demo;
mod terminal;
use anyhow::{bail, ensure, Context, Result};
use clap::{error::ErrorKind, Args, Parser, Subcommand};
use kryzz_core::{
    apps::{self, SnapshotCmd},
    cards, codex, companion, desktop, engine, evaluator, exchange, flow, gate, home, learning,
    library,
    providers::{self, Filter, RouteArgs},
    references, safe_path, slug,
    suite::Suite,
    uid,
    work::{self, Budget, Output},
    workspace, Project,
};
use serde_json::{json, Value};
use std::{ffi::OsString, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "kryzz",
    version,
    about = "Kryzz Evolution • Rust workbench",
    after_help = "Start with kryzz -p studio project open OWNER.json SOURCE or kryzz demo. App grading needs a trusted local Docker image. Direct API requests require a reviewed job, explicit consent and a supported key."
)]
struct Cli {
    /// Private native state root. Defaults to KRYZZ_HOME or ~/.kryzz-native.
    #[arg(long)]
    home: Option<PathBuf>,
    /// Local project ID.
    #[arg(short = 'p', long)]
    project: Option<String>,
    /// Emit one JSON document on stdout.
    #[arg(long)]
    json: bool,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}
#[derive(Subcommand)]
enum Cmd {
    /// Report compiled features without consulting any home or launching a process.
    Capabilities,
    /// Report storage separation and legacy directory presence without opening SQLite.
    Storage,
    /// Open, plan, prompt and review changes to a scoped local browser project.
    Project {
        #[command(subcommand)]
        action: workspace::Action,
    },
    /// Check Codex sign-in, hand off a reviewed scope or import a local reply.
    Codex {
        #[command(subcommand)]
        action: codex::Action,
    },
    /// Check the separately pinned Rust engine and replay its offline protocol.
    Native(companion::Native),
    /// Preview a public Parallel web or image query offline. Requires --dry-run.
    Research(companion::Research),
    /// Review local reference documents and inspect gated project skills.
    Library(library::LibraryArgs),
    /// Freeze a browser app, exchange manual packets or inspect provider settings.
    App {
        #[command(subcommand)]
        action: App,
    },
    /// Search provider metadata offline, without opening a project.
    Providers(Filter),
    /// Rehearse rejection, approval and a fresh-process retry on synthetic data.
    Demo,
    /// Open an interactive project terminal.
    Shell,
    /// Check or launch a matched, locally installed Rust desktop.
    Desktop {
        #[arg(long)]
        check: bool,
        #[arg(long)]
        executable: Option<PathBuf>,
    },
    /// Show current proposals, active skills and recent decisions.
    Status,
    /// Register exact suite and checker bytes.
    Task { suite: PathBuf },
    /// Extract one supported function from a local module.
    Extract { file: PathBuf, function: String },
    /// Check a training task or export a one-use manual request.
    Run {
        suite: PathBuf,
        task: String,
        #[command(flatten)]
        backend: Backend,
        #[command(flatten)]
        patch: Patch,
        #[arg(long)]
        card: Option<String>,
        /// Include an enabled inert reference in a manual request. Repeat for more.
        #[arg(long, conflicts_with = "card")]
        skill: Vec<String>,
    },
    /// Propose a skill from verified training evidence.
    Review {
        run: String,
        #[arg(long)]
        key: Option<String>,
        #[arg(long,conflicts_with_all=["tactic","seed"])]
        lesson: Option<String>,
        #[arg(long, conflicts_with = "seed")]
        tactic: Option<String>,
        #[arg(long)]
        seed: Option<String>,
    },
    /// Evaluate matched pairs and open final checks once after validation.
    Evolve(Compare),
    /// Run a validation-only pilot with no promotion path.
    Benchmark(Compare),
    /// Inspect an evidence record, pending ticket or version history.
    Inspect { id: String },
    /// Activate one eligible, rechecked skill.
    Approve { proposal: String },
    /// Close an unresolved proposal.
    Reject { proposal: String },
    /// Restore an earlier approved version or deactivate with --to 0.
    Rollback {
        key: String,
        #[arg(long)]
        to: Option<usize>,
    },
    /// Record a short, inert project note.
    Remember { text: String },
    /// Remove a note by its one-based position.
    Forget { index: usize },
    /// List current skills, history and reviewed references.
    Skills,
    /// Retrieve relevant approved guidance under a byte budget.
    Search {
        #[arg(required = true)]
        tags: Vec<String>,
        #[arg(long)]
        skill_tokens: Option<usize>,
        #[arg(long, conflicts_with = "candidates")]
        gamekit: bool,
        #[arg(long)]
        candidates: bool,
    },
    /// Verify a manual response or ingest inert reviewed records.
    Import {
        #[command(subcommand)]
        kind: Import,
    },
    /// Block new project work and stop at the next checkpoint.
    Stop,
    /// Clear the stop marker.
    Resume,
}
#[derive(Subcommand)]
enum App {
    /// Check a current manual handoff with Docker, then propose a lesson.
    Cycle(flow::Cycle),
    /// Poll redacted cycle events after a zero-based cursor.
    Events {
        cycle: Option<String>,
        #[arg(long, default_value_t = 0)]
        after: usize,
    },
    /// Blocked until the separate native OpenCode sandbox is verified.
    NativeRuntime {
        #[arg(long)]
        image: String,
    },
    /// Blocked until the separate native OpenCode engine is verified.
    NativeDemo {
        workshop: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Search the built-in provider registry.
    Providers(Filter),
    /// Save a validated role preset without making a request.
    Route(RouteArgs),
    /// Show all stored or default role presets.
    Routes,
    /// Check planned invocations and spend requirements without executing.
    EnginePlan {
        #[arg(long, default_value_t = 1)]
        max_calls: u8,
        #[arg(long)]
        steps: Option<u8>,
    },
    #[command(flatten)]
    Exchange(exchange::ExchangeCmd),
    #[command(flatten)]
    Snapshot(SnapshotCmd),
}
#[derive(Subcommand)]
enum Import {
    /// Consume a ticket only after checking an answer in the supported subset.
    Result {
        suite: PathBuf,
        file: PathBuf,
        #[command(flatten)]
        patch: Patch,
    },
    /// Import reviewed JSONL. Unpinned entries go to quarantine.
    Seed {
        file: PathBuf,
        #[arg(long)]
        pin: Option<String>,
    },
    /// Verify the exact public synthetic example by its built-in pin.
    Gamekit { file: PathBuf },
}
#[derive(Args)]
struct Patch {
    /// New .diff path, or .json for manual export.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Selected module matching the pinned function.
    #[arg(long, requires = "out")]
    against: Option<PathBuf>,
}
impl Patch {
    fn output<'a>(&'a self, card: Option<&'a str>, skills: &'a [String]) -> Output<'a> {
        Output {
            out: self.out.as_deref(),
            against: self.against.as_deref(),
            card,
            skills,
        }
    }
}
#[derive(Args)]
struct Compare {
    suite: PathBuf,
    proposal: String,
    #[command(flatten)]
    backend: Backend,
}
#[derive(Args)]
struct Backend {
    /// repair, fixture or manual (run only).
    #[arg(long, default_value = "repair")]
    backend: String,
    /// Arm invocation ceiling. Defaults to 1 for run, 16 for evolve, 8 for benchmark.
    #[arg(long)]
    max_calls: Option<usize>,
    #[arg(long, default_value_t = 180)]
    seconds: u64,
    #[arg(long, default_value_t = 60000)]
    max_tokens: usize,
    /// Byte cap on the complete serialized skill list.
    #[arg(long, default_value_t = 512)]
    skill_tokens: usize,
}
impl Backend {
    fn budget(&self, calls: usize) -> Result<Budget> {
        Budget::new(
            &self.backend,
            self.max_calls.unwrap_or(calls),
            self.seconds,
            self.max_tokens,
            self.skill_tokens,
        )
    }
}

fn status(p: &Project) -> Result<Value> {
    let d = &p.data;
    let mut runs = vec![];
    for row in d["runs"].as_object().unwrap().values() {
        runs.push(
            json!({"id":row["id"],"task":row["task"],"passed":row["passed"],"used":row["used"]}),
        );
    }
    let mut proposals = json!({});
    for (key, row) in d["proposals"].as_object().unwrap() {
        proposals[key] = json!({"state":row["state"],"key":row["candidate"]["key"]});
    }
    let audit = d["audit"].as_array().unwrap();
    Ok(
        json!({"project":p.name,"state_dir":p.root,"stopped":p.stopped()?,"notes":d["notes"],"suites":d["suites"],"runs":runs,
        "proposals":proposals,"active":d["active"],"tickets":d["tickets"].as_object().unwrap().keys().collect::<Vec<_>>(),
        "seed_candidates":d["seeds"].as_object().unwrap().len(),"gamekit":cards::overview(p)?,
        "quarantine":d["quarantine"].as_object().unwrap().len(),"recent":audit[audit.len().saturating_sub(10)..]}),
    )
}

fn dispatch(cli: &Cli, cmd: &Cmd) -> Result<Value> {
    if let Cmd::Codex { action } = cmd {
        if let Some(v) = codex::status(action) {
            return Ok(v);
        }
    }
    match cmd {
        Cmd::Capabilities => return Ok(workspace::capabilities()),
        Cmd::Storage => return Ok(kryzz_core::storage(&home(cli.home.as_deref())?)),
        Cmd::Native(args) => return companion::native(args, cli.json),
        Cmd::Research(args) => return companion::research(args),
        Cmd::App {
            action: App::NativeRuntime { .. } | App::NativeDemo { .. },
        } => bail!(flow::BLOCKED),
        Cmd::Providers(args)
        | Cmd::App {
            action: App::Providers(args),
        } => return providers::project_catalog(args),
        Cmd::Extract { file, function } => {
            return Ok(json!({"source":evaluator::excerpt(&work::module(file)?.1,function)?}))
        }
        Cmd::Desktop { check, executable } => {
            let base = home(cli.home.as_deref())?;
            let project = cli.project.as_deref().unwrap_or("local");
            slug(project)?;
            return desktop::launch(*check, executable.as_deref(), &base, project);
        }
        _ => {}
    }
    let base = home(cli.home.as_deref())?;
    if let Cmd::Library(args) = cmd {
        return library::dispatch(&base, cli.project.as_deref().unwrap_or("local"), args);
    }
    if matches!(cmd, Cmd::Demo) {
        let name = cli.project.clone().unwrap_or_else(|| uid("demo"));
        return demo::demo(&base, &name);
    }
    let name = cli
        .project
        .as_deref()
        .context("Choose a project with --project NAME before the command.")?;
    slug(name)?;
    if let Cmd::Project {
        action: workspace::Action::Status,
    } = cmd
    {
        return workspace::status(Project::open_read(&base, name)?.as_ref(), name);
    }
    if let Cmd::Project {
        action: workspace::Action::Open { source, .. },
    }
    | Cmd::App {
        action:
            App::Snapshot(
                SnapshotCmd::Plan { source, .. }
                | SnapshotCmd::Demo {
                    workshop: source, ..
                },
            ),
    } = cmd
    {
        safe_path(source)?;
        ensure!(source.is_dir(), "Select an existing source directory.");
        let project = base.join(format!("project-{name}"));
        let parent = project
            .ancestors()
            .find(|p| p.exists())
            .context("Missing state parent.")?
            .canonicalize()?;
        let source = source.canonicalize()?;
        ensure!(
            !parent.starts_with(&source),
            "Keep native state outside the selected source."
        );
        #[cfg(windows)]
        ensure!(
            !parent
                .ancestors()
                .any(|dir| dir.as_os_str().to_string_lossy().to_lowercase()
                    == source.as_os_str().to_string_lossy().to_lowercase()),
            "Keep native state outside the selected source."
        );
    }
    let mut p = Project::open(&base, name)?;
    match cmd {
        Cmd::App { action } => match action {
            App::Providers(_) => unreachable!(),
            App::Route(args) => providers::configure(&mut p, args),
            App::Routes => providers::routes(&p),
            App::EnginePlan { max_calls, steps } => Ok(json!(engine::plan_with_steps(
                &providers::routes(&p)?,
                *max_calls,
                *steps
            )?)),
            App::Exchange(args) => exchange::dispatch(&mut p, args),
            App::Cycle(args) => flow::cycle(&mut p, args),
            App::Events { cycle, after } => flow::stream(&p, cycle.as_deref(), *after),
            App::NativeRuntime { .. } | App::NativeDemo { .. } => unreachable!(),
            App::Snapshot(args) => apps::dispatch(&mut p, args),
        },
        Cmd::Codex { action } => codex::dispatch(&mut p, action),
        Cmd::Project { action } => workspace::dispatch(&mut p, action),
        Cmd::Status => status(&p),
        Cmd::Task { suite } => {
            let suite = Suite::register(&mut p, suite, true)?;
            let mut row = p.data["suites"][&suite.id].clone();
            row["id"] = json!(suite.id);
            Ok(row)
        }
        Cmd::Run {
            suite,
            task,
            backend,
            patch,
            card,
            skill,
        } => work::run(
            &mut p,
            suite,
            task,
            &mut backend.budget(1)?,
            patch.output(card.as_deref(), skill),
            None,
        ),
        Cmd::Review {
            run,
            key,
            lesson,
            tactic,
            seed,
        } => learning::review(
            &mut p,
            run,
            key.as_deref(),
            lesson.as_deref(),
            tactic.as_deref(),
            seed.as_deref(),
        ),
        Cmd::Evolve(c) | Cmd::Benchmark(c) => {
            let pilot = matches!(cmd, Cmd::Benchmark(_));
            gate::compare(
                &mut p,
                &c.suite,
                &c.proposal,
                &mut c.backend.budget(if pilot { 8 } else { 16 })?,
                pilot,
            )
        }
        Cmd::Approve { proposal } => learning::approve(&mut p, proposal),
        Cmd::Reject { proposal } => learning::reject(&mut p, proposal),
        Cmd::Rollback { key, to } => learning::rollback(&mut p, key, *to),
        Cmd::Remember { text } => p.remember(text),
        Cmd::Forget { index } => p.forget(*index),
        Cmd::Stop | Cmd::Resume => p.set_stop(matches!(cmd, Cmd::Stop)),
        Cmd::Inspect { id } => {
            if let Some(key) = id.strip_prefix("gamekit/") {
                return cards::records(&p)?
                    .get(key)
                    .cloned()
                    .context("Unknown card.");
            }
            for table in [
                "runs",
                "proposals",
                "tickets",
                "versions",
                "seeds",
                "quarantine",
                "suites",
            ] {
                if let Some(row) = p.data[table].get(id) {
                    return Ok(row.clone());
                }
            }
            bail!("Unknown id. Use status.")
        }
        Cmd::Skills => {
            let mut history = json!({});
            for (key, v) in p.data["versions"].as_object().unwrap() {
                history[key] = json!(v.as_array().context("Invalid version history.")?.len())
            }
            Ok(
                json!({"active":p.active()?,"history":history,"references":p.data["seeds"].as_object().unwrap().keys().collect::<Vec<_>>(),"quarantine":p.data["quarantine"],"gamekit":cards::overview(&p)?}),
            )
        }
        Cmd::Search {
            tags,
            skill_tokens,
            gamekit,
            candidates,
        } => {
            if *gamekit {
                cards::search(&p, &tags.join(" "), skill_tokens.unwrap_or(1800))
            } else {
                work::search(&p, &json!(tags), skill_tokens.unwrap_or(512), *candidates)
            }
        }
        Cmd::Import { kind } => match kind {
            Import::Result { suite, file, patch } => {
                work::import(&mut p, suite, file, patch.output(None, &[]))
            }
            Import::Gamekit { file } => cards::ingest(&mut p, file),
            Import::Seed { file, pin } if pin.as_deref() == Some(cards::PIN) => {
                cards::ingest(&mut p, file)
            }
            Import::Seed { file, pin } => references::ingest(&mut p, file, pin.as_deref()),
        },
        _ => bail!("Unsupported command."),
    }
}

fn execute(args: Vec<OsString>, interactive: bool) -> Result<u8> {
    let cli = match Cli::try_parse_from(args) {
        Ok(v) => v,
        Err(err) => match err.kind() {
            ErrorKind::DisplayHelp => {
                err.print()?;
                return Ok(0);
            }
            ErrorKind::DisplayVersion => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(0);
            }
            _ => {
                eprintln!("Invalid arguments. Use --help. Values suppressed for privacy.");
                return Ok(2);
            }
        },
    };
    if matches!(cli.cmd, None | Some(Cmd::Shell)) {
        ensure!(
            interactive && !cli.json,
            "Use a non-interactive command with --json."
        );
        return terminal::shell(cli);
    }
    let cmd = cli.cmd.as_ref().unwrap();
    if let Cmd::App {
        action:
            App::Snapshot(SnapshotCmd::Panel {
                watch,
                width,
                ascii,
            }),
    } = cmd
    {
        if !cli.json {
            terminal::panel(&cli, cmd, *watch, usize::from(*width), *ascii)?;
            return Ok(0);
        }
    }
    let row = dispatch(&cli, cmd)?;
    let failed = row["passed"] == false
        || (matches!(
            cmd,
            Cmd::Evolve(_)
                | Cmd::App {
                    action: App::Exchange(exchange::ExchangeCmd::Score(_))
                }
        ) && row["state"] == "rejected");
    terminal::render(cmd, &row, cli.json)?;
    Ok(u8::from(failed))
}
fn report(result: Result<u8>) -> u8 {
    match result {
        Ok(code) => code,
        Err(err) => {
            // Never echo OS errors, raw user input, model strings or parser details.
            let safe = err
                .downcast_ref::<&'static str>()
                .copied()
                .unwrap_or("Invalid input or local storage failure. Raw details suppressed.");
            eprintln!("Blocked. {safe}");
            2
        }
    }
}
fn main() -> ExitCode {
    ExitCode::from(report(execute(std::env::args_os().collect(), true)))
}
