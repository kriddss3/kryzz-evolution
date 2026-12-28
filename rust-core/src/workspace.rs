//! A local work scope over the v2 owner, exchange and review contracts.
//! Nothing here grants a service credentials, write access or learning authority.
use crate::{
    apps, clean, digest, direct, engine, providers, read, sha, slug,
    snapshot::{self, Origin, Plan, MAX_BYTES},
    Project,
};
use anyhow::{ensure, Context, Result};
use clap::Subcommand;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

const SCHEMA: &str = "kryzz.project/v1";

#[derive(Subcommand)]
pub enum Action {
    /// Inspect the owner rules and selected files. Retain paths and hashes privately.
    Open { owner: PathBuf, source: PathBuf },
    /// Recheck the selected scope without creating state or grading.
    Status,
    /// Freeze exactly the reviewed scope in a new directory.
    Plan {
        /// scope_sha256 returned by project open or status.
        #[arg(long)]
        expect: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Review a manual handoff or a direct API proposal. No request is sent.
    Prompt {
        plan: PathBuf,
        /// Short plain-text direction. Prefer --prompt-file to keep text out of argv.
        #[arg(
            long,
            required_unless_present = "prompt_file",
            conflicts_with = "prompt_file"
        )]
        message: Option<String>,
        #[arg(long, required_unless_present = "message")]
        prompt_file: Option<PathBuf>,
        /// Include instructions for a user-operated OpenCode session. Manual only.
        #[arg(long)]
        opencode: bool,
        /// 0 for manual, 1 for direct proposal or 2 for proposal and revision.
        #[arg(long)]
        max_calls: u8,
        /// Local grading time budget in seconds, 1 to 180.
        #[arg(long)]
        seconds: u64,
        /// Total UTF-8 bytes in complete replacement files, 1 to 196608.
        #[arg(long)]
        max_changed_bytes: usize,
        /// Explicit enabled builtin/NAME, installed/NAME or active learned/app/KEY.
        #[arg(long)]
        skill: Vec<String>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Send a previously reviewed direct request. Requires three explicit grants.
    Send(direct::SendArgs),
    /// Invalidate a project job. An in-flight call may already have incurred charges.
    Cancel { ticket: String },
    /// Grade a project reply with the independent pinned Docker runtime.
    Check {
        plan: PathBuf,
        answer: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export a checked copy after reading the review and confirming its exact diff.
    Approve {
        plan: PathBuf,
        review: PathBuf,
        /// Raw SHA-256 of the reviewed candidate.diff.
        #[arg(long)]
        expect: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Restore the original selection to a fresh output directory.
    Rollback {
        plan: PathBuf,
        run: String,
        #[arg(long)]
        out: PathBuf,
    },
}

pub fn capabilities() -> Value {
    json!({
        "schema":"kryzz.capabilities/v1","cli_version":env!("CARGO_PKG_VERSION"),
        "companion":crate::companion::capabilities(),
        "platform":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH},
        "contracts":{"project":SCHEMA,"owner":"kryzz.app/v2","exchange":"kryzz.exchange/v2",
            "events":"kryzz.events/v1","desktop_pair":"kryzz.desktop-pair/v1"},
        "codex":crate::codex::capabilities(),
        "features":{"codex_interactive":true,"codex_automated":false,"desktop_launch":true,"library":true,"skill_drop_in":true,
            "project_open":true,"manual_handoff":true,"app_docker_grading":true,
            "direct_api":true,"opencode_handoff":true,
            "reviewed_export":true,"rollback":true,"learning_gate":true,
            "native_live":false,"parallel_live":false,"host_code":false,"in_place_edits":false},
        "project_commands":["open","status","plan","prompt","send","cancel","check","approve","rollback"],
        "direct":direct::capabilities(),
        "requirements":{"desktop_launch":"verified_sibling_pair",
            "app_docker_grading":"pinned_local_docker_image",
            "build_routes":["manual","alibaba","openrouter","deepseek","openai","codex"],"critic":"rules","reviewer":"rules"},
        "limits":{"calls":2,"grade_seconds":180,"selected_files":32,"editable_files":12,
            "file_bytes":49152,"source_bytes":MAX_BYTES,"prompt_bytes":1600,
            "suffixes":[".js",".mjs",".html",".css",".json"]},
        "storage":{"default":".kryzz-native","legacy":".kryzz-evolution","sqlite_migration":false},
        "live_coding":true,"automatic_fallback":false
    })
}

fn current(p: &Project) -> Result<Origin> {
    let state = &p.data["workspace"];
    let origin = Origin::inspect(
        p,
        Path::new(state["owner"].as_str().context("Use project open first.")?),
        Path::new(
            state["source"]
                .as_str()
                .context("Use project open first.")?,
        ),
    )?;
    ensure!(
        origin.spec.split == "work" && state["scope_sha256"] == digest(&origin.pin),
        "The selection changed. Review project open again."
    );
    Ok(origin)
}

fn summary(p: &Project, origin: &Origin) -> Result<Value> {
    let mut result = origin.summary();
    result["schema"] = json!(SCHEMA);
    result["project"] = json!(p.name);
    result["state"] = json!(
        if p.data["workspace"]["confirmed"] == result["scope_sha256"]
            && p.data["apps"]["plans"][&origin.spec.id] == origin.pin
        {
            "planned"
        } else {
            "open"
        }
    );
    result["stopped"] = json!(p.stopped()?);
    result["runtime_pinned"] = json!(if p.data.get("app_runtime").is_some() {
        crate::container::runtime(p)?;
        true
    } else {
        false
    });
    result["build"] = providers::routes(p)?["build"].clone();
    Ok(result)
}

pub fn status(project: Option<&Project>, name: &str) -> Result<Value> {
    let Some(p) = project.filter(|p| !p.data["workspace"].is_null()) else {
        return Ok(json!({"schema":SCHEMA,"project":name,"state":"closed"}));
    };
    summary(p, &current(p)?)
}

/// Check both the currently selected task and the plan pinned by the grader.
/// Switching workspaces or editing the source requires a fresh review.
pub(crate) fn bound(p: &Project, plan: &Plan) -> Result<String> {
    let origin = current(p)?;
    let scope = digest(&origin.pin);
    ensure!(
        plan.owner.id == origin.spec.id
            && p.data["workspace"]["confirmed"] == scope
            && p.data["apps"]["plans"][&plan.owner.id] == origin.pin,
        "Select the exact plan confirmed with project plan."
    );
    Ok(scope)
}

fn manual_routes(p: &Project) -> Result<Value> {
    let routes = providers::routes(p)?;
    ensure!(
        engine::plan(&routes, 0)?.execution == "manual"
            && matches!(
                routes["build"]["provider"].as_str(),
                Some("manual" | "alibaba")
            )
            && routes["critic"]["provider"] == "rules"
            && routes["reviewer"]["provider"] == "rules",
        "Select a manual build and rules for both advisory roles."
    );
    Ok(routes)
}

/// This marker lives only on a private ticket. It cannot be supplied by a reply.
pub(crate) fn verify(p: &Project, plan: &Plan, ticket: &Value) -> Result<(u64, usize)> {
    let r = &ticket["project_prompt"];
    let scope = bound(p, plan)?;
    let routes = if ticket["backend"] == "codex" {
        let routes = crate::codex::routes(p)?;
        ensure!(
            ticket["build_route"] == routes["build"]
                && r["max_calls"] == 0
                && ticket["calls_reserved"] == 0,
            "Codex route changed."
        );
        routes
    } else if ticket["backend"] == "direct" {
        let routes = direct::routes(p)?;
        ensure!(
            ticket["build_route"] == routes["build"]
                && r["max_calls"]
                    .as_u64()
                    .is_some_and(|n| (1..=2).contains(&n))
                && r["max_calls"] == ticket["direct"]["max_calls"],
            "Direct route or call limit changed."
        );
        routes
    } else {
        let routes = manual_routes(p)?;
        ensure!(
            ticket["backend"] == "manual"
                && ticket["manual_route"] == routes["build"]
                && r["max_calls"] == 0,
            "Invalid manual ticket."
        );
        routes
    };
    ensure!(
        r["scope_sha256"] == scope && r["routes_sha256"] == digest(&routes),
        "The project ticket, route or approved plan changed."
    );
    let seconds = r["seconds"]
        .as_u64()
        .filter(|n| (1..=180).contains(n))
        .context("Invalid time limit.")?;
    let bytes = r["max_changed_bytes"]
        .as_u64()
        .filter(|n| (1..=MAX_BYTES as u64).contains(n))
        .context("Invalid byte limit.")?;
    Ok((seconds, bytes as usize))
}

pub(crate) struct Brief {
    pub message: String,
    pub limits: Value,
    pub advice: Vec<Value>,
}

pub(crate) fn selected_input(
    p: &Project,
    frozen: &Plan,
    message: &Option<String>,
    prompt_file: &Option<PathBuf>,
    skill: &[String],
) -> Result<(String, Vec<String>, Vec<Value>)> {
    let message = match (message, prompt_file) {
        (Some(s), None) => s.clone(),
        (None, Some(path)) => String::from_utf8(read(&snapshot::local(path)?, 1602)?)?,
        _ => anyhow::bail!("Choose one message or prompt file."),
    };
    let message = message
        .strip_suffix("\r\n")
        .or_else(|| message.strip_suffix('\n'))
        .unwrap_or(&message)
        .to_owned();
    snapshot::safe_text(&message, 1600)?;
    clean(&message, 1600, true)?;
    let mut refs = vec![];
    let mut learned = HashSet::new();
    let active = apps::active(p)?;
    let mut selected = json!({});
    for key in skill {
        if let Some(k) = key.strip_prefix("learned/app/") {
            slug(k)?;
            ensure!(
                learned.insert(k) && active[k].is_object(),
                "Choose each active app skill once."
            );
            selected[k] = active[k].clone();
        } else {
            refs.push(key.clone());
        }
    }
    let advice = apps::pick(&selected, &frozen.owner.tags)?;
    ensure!(
        advice.len() == learned.len(),
        "Select only matching app skills within the advice budget."
    );
    Ok((message, refs, advice))
}

pub fn dispatch(p: &mut Project, action: &Action) -> Result<Value> {
    if matches!(action, Action::Status) {
        return status(Some(p), &p.name);
    }
    p.check()?;
    match action {
        Action::Status => unreachable!(),
        Action::Open { owner, source } => {
            let origin = Origin::inspect(p, owner, source)?;
            ensure!(
                origin.spec.split == "work",
                "Only work tasks may be opened interactively."
            );
            snapshot::outside(&origin.owner, &p.root)?;
            let scope = digest(&origin.pin);
            if p.data["workspace"]["scope_sha256"] != scope
                || p.data["workspace"]["owner"] != json!(origin.owner)
                || p.data["workspace"]["source"] != json!(origin.source)
            {
                p.data["workspace"] =
                    json!({"owner":origin.owner,"source":origin.source,"scope_sha256":scope});
                p.save("project-open", &origin.spec.id)?;
            }
            summary(p, &origin)
        }
        Action::Plan { expect, out } => {
            let origin = current(p)?;
            ensure!(
                *expect == digest(&origin.pin),
                "Review and confirm the exact scope_sha256."
            );
            let mut result = summary(p, &origin)?;
            p.data["workspace"]["confirmed"] = json!(expect);
            origin.freeze(p, out)?;
            result["state"] = json!("planned");
            Ok(result)
        }
        Action::Prompt {
            plan,
            message,
            prompt_file,
            opencode,
            max_calls,
            seconds,
            max_changed_bytes,
            skill,
            out,
        } => {
            ensure!(
                *max_calls <= 2
                    && (1..=180).contains(seconds)
                    && (1..=MAX_BYTES).contains(max_changed_bytes),
                "Supply an explicit budget of zero to two calls and valid grading limits."
            );
            let routes = if *max_calls == 0 {
                manual_routes(p)?
            } else {
                direct::routes(p)?
            };
            ensure!(
                !opencode || (*max_calls == 0 && routes["build"]["provider"] == "manual"),
                "OpenCode handoff requires a manual route and zero automated calls."
            );
            let frozen = Plan::load_work(p, plan)?;
            let scope = bound(p, &frozen)?;
            let (message, refs, advice) = selected_input(p, &frozen, message, prompt_file, skill)?;
            let limits = json!({"scope_sha256":scope,"routes_sha256":digest(&routes),
                "prompt_sha256":sha(&message),"max_calls":max_calls,"seconds":seconds,"max_changed_bytes":max_changed_bytes});
            let brief = Brief {
                message,
                limits,
                advice,
            };
            if *max_calls > 0 {
                direct::prepare(p, &frozen, out, &refs, &brief)
            } else {
                let mut receipt = apps::prompt(p, plan, out, &refs, &brief)?;
                if *opencode {
                    receipt["interactive"] = json!({"mode":"user_operated","command":"opencode","automated":false,
                      "instructions":"Start opencode yourself in an empty trusted directory. Choose your authorized account manually, disable tools and paste only the reviewed request.json. Save the returned JSON as answer.json and validate it with Kryzz. Subscription limits and charges depend on your account."});
                }
                Ok(receipt)
            }
        }
        Action::Send(args) => direct::send(p, args),
        Action::Cancel { ticket } => {
            slug(ticket)?;
            let job = &mut p.data["apps"]["tickets"][ticket];
            ensure!(
                job["id"] == *ticket
                    && matches!(
                        job["state"].as_str(),
                        Some("pending" | "prepared" | "sending" | "awaiting_reply")
                    )
                    && job["project_prompt"].is_object(),
                "Select a pending project ticket."
            );
            job["state"] = json!("cancelled");
            p.save("project-cancelled", ticket)?;
            Ok(json!({"id":ticket,"state":"cancelled"}))
        }
        Action::Check { plan, answer, out } => apps::project_check(p, plan, answer, out),
        Action::Approve {
            plan,
            review,
            expect,
            out,
        } => apps::approve_review(p, plan, review, out, Some(expect)),
        Action::Rollback { plan, run, out } => {
            slug(run)?;
            let frozen = Plan::load_work(p, plan)?;
            let scope = bound(p, &frozen)?;
            let id = p.data["apps"]["runs"][run]["ticket"]
                .as_str()
                .context("Missing checked run.")?;
            ensure!(
                p.data["apps"]["tickets"][id]["project_prompt"]["scope_sha256"] == scope,
                "Select an approved run from this project scope."
            );
            apps::rollback(p, plan, run, out)
        }
    }
}
