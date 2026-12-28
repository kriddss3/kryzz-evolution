//! Codex uses the operator's existing ChatGPT session. Kryzz can probe a
//! separately trusted CLI but never starts a model turn or reads its auth.
//! Imported text is an untrusted proposal, not evidence of quota or identity.
mod events;
mod probe;

use crate::{
    apps, digest,
    direct::{encoded, validate, verify_selection},
    engine_id, library, now, parse, providers, read, sha, slug,
    snapshot::{self, Plan, MAX_BYTES},
    uid, workspace, write_new, Project,
};
use anyhow::{ensure, Context, Result};
use clap::{Args, Subcommand};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const LIMIT: usize = 262144;
const RESPONSE_SCHEMA: &str = include_str!("../schemas/app-reply.schema.json");
const NOTICE:&str="Check ChatGPT sign-in, workspace and usage in Codex yourself. Available credits or metered usage may apply after included limits. Stop if you cannot confirm your allowance and controls.";

#[derive(Subcommand)]
pub enum Action {
    /// Check only the official version, help and login status commands.
    Status(probe::Probe),
    /// Freeze a review packet. No model call, login or credential import.
    Prepare(Prepare),
    /// Authorize one user-operated session and export only the approved packet.
    Handoff(Handoff),
    /// Validate a local JSON reply or explicitly selected Codex JSON Lines file.
    Import(Import),
}

#[derive(Args)]
pub struct Prepare {
    plan: PathBuf,
    /// Private UTF-8 one-line instruction file.
    #[arg(long)]
    prompt_file: PathBuf,
    /// Independent Docker grading budget in seconds (1 to 180).
    #[arg(long)]
    seconds: u64,
    /// Ceiling on the combined UTF-8 bytes of all replacement files.
    #[arg(long)]
    max_changed_bytes: usize,
    /// Time to return an answer once released. Cannot revoke a shared copy.
    #[arg(long, default_value_t = 3600)]
    expires_in: u64,
    /// Explicitly selected enabled reference or matching active app lesson.
    #[arg(long)]
    skill: Vec<String>,
    /// Use a personally verified interactive client without probing any executable.
    #[arg(long,conflicts_with_all=["executable","sha256"])]
    interactive: bool,
    #[command(flatten)]
    client: Client,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Args)]
struct Client {
    /// Reviewed native CLI, only for a status probe. No PATH search.
    #[arg(long, requires = "sha256")]
    executable: Option<PathBuf>,
    /// Independently verified SHA-256 of the native executable.
    #[arg(long, requires = "executable")]
    sha256: Option<String>,
}
impl Client {
    fn inspect(&self) -> Result<Value> {
        match (&self.executable, &self.sha256) {
            (Some(path), Some(hex)) => {
                let result = probe::status(&probe::Probe {
                    executable: path.clone(),
                    sha256: hex.clone(),
                });
                ensure!(result["chatgpt"]==true,
                    "Codex ChatGPT sign-in unconfirmed. Check codex status, then sign in yourself with codex login if needed.");
                Ok(json!({"mode":"checked_cli","version":result["cli_version"],
                    "executable_sha256":hex.to_ascii_lowercase()}))
            }
            (None, None) => Ok(json!({"mode":"operator_check"})),
            _ => anyhow::bail!("Choose one trusted CLI and its reviewed digest."),
        }
    }
}

#[derive(Args)]
pub struct Handoff {
    plan: PathBuf,
    job: PathBuf,
    /// approval_sha256 after reviewing the packet, selected model and limits.
    #[arg(long)]
    expect: String,
    /// Permit sharing the reviewed source and prompt.
    #[arg(long)]
    allow_share: bool,
    /// Confirm you checked plan usage and authorize one interactive submission.
    #[arg(long)]
    allow_quota: bool,
    /// Confirm a separate trusted session with read-only sandbox and no tools.
    #[arg(long)]
    allow_sandbox: bool,
    #[command(flatten)]
    client: Client,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Args)]
pub struct Import {
    plan: PathBuf,
    job: PathBuf,
    /// A separate local file returned by the operator.
    answer: PathBuf,
    /// SHA-256 of the raw answer or event file after reviewing it.
    #[arg(long)]
    expect: String,
    /// Require one complete, tool-free codex exec --json turn.
    #[arg(long)]
    events: bool,
    #[arg(long)]
    out: PathBuf,
}

pub fn capabilities() -> Value {
    json!({"schema":"kryzz.codex/v1","commands":["status","prepare","handoff","import"],
        "status_supported":cfg!(any(target_os="linux",windows)),
        "interactive":true,"automated":false,"api_key_fallback":false,
        "quota_verified":false,"answer_formats":["reply","jsonl"],
        "approval_required":true,"verification_requires_docker":true,
        "max_packet_bytes":LIMIT,"max_event_bytes":524288,"status_timeout_seconds":8})
}
pub fn status(a: &Action) -> Option<Value> {
    match a {
        Action::Status(args) => Some(probe::status(args)),
        _ => None,
    }
}
pub fn dispatch(p: &mut Project, a: &Action) -> Result<Value> {
    p.check()?;
    match a {
        Action::Status(s) => Ok(probe::status(s)),
        Action::Prepare(x) => prepare(p, x),
        Action::Handoff(x) => handoff(p, x),
        Action::Import(x) => import(p, x),
    }
}

pub(crate) fn model_allowed(m: &str) -> bool {
    let lower = m.to_ascii_lowercase();
    m.starts_with("gpt-")
        && m.as_bytes().get(4).is_some_and(u8::is_ascii_digit)
        && m.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
        && !lower
            .split(['-', '.', '_'])
            .any(|word| matches!(word, "" | "latest" | "auto" | "search" | "router"))
}

pub(crate) fn routes(p: &Project) -> Result<Value> {
    let r = providers::routes(p)?;
    let m = r["build"]["model"].as_str().context("Select a model.")?;
    ensure!(
        r["build"]["provider"] == "codex"
            && r["critic"]["provider"] == "rules"
            && r["reviewer"]["provider"] == "rules"
            && model_allowed(m),
        "Select an exact Codex GPT model for build and rules for both advisory roles."
    );
    Ok(r)
}

fn approval(ticket: &Value) -> String {
    digest(&json!([
        "kryzz.codex/v1",
        ticket["id"],
        ticket["context"],
        ticket["request_sha256"],
        ticket["public_sha256"],
        ticket["project_prompt"],
        ticket["build_route"],
        ticket["client"],
        ticket["expires_in"],
        sha(RESPONSE_SCHEMA),
        engine_id()
    ]))
}

fn prepare(p: &mut Project, args: &Prepare) -> Result<Value> {
    ensure!(
        args.interactive != args.client.executable.is_some(),
        "Select --interactive or a local CLI with --executable and --sha256."
    );
    ensure!(
        (1..=180).contains(&args.seconds)
            && (1..=MAX_BYTES).contains(&args.max_changed_bytes)
            && (1..=86400).contains(&args.expires_in),
        "Invalid grading, byte or return limit."
    );
    let plan = Plan::load_work(p, &args.plan)?;
    let dest = plan.destination(p, &args.out)?;
    let scope = workspace::bound(p, &plan)?;
    let r = routes(p)?;
    let (message, refs, advice) = workspace::selected_input(
        p,
        &plan,
        &None,
        &Some(args.prompt_file.clone()),
        &args.skill,
    )?;
    let limits = json!({"scope_sha256":scope,"routes_sha256":digest(&r),"prompt_sha256":sha(&message),
        "max_calls":0,"seconds":args.seconds,"max_changed_bytes":args.max_changed_bytes});
    let id = uid("job");
    ensure!(
        p.data["apps"]["tickets"].get(&id).is_none(),
        "Ticket collision."
    );
    let profile = json!({"backend":"codex","model":r["build"]["model"],"max_invocations":1,
        "max_files":plan.owner.editable.len(),"max_changed_bytes":args.max_changed_bytes});
    let mut packet = apps::packet(&plan, &id, &json!([]), &advice, &profile)?;
    packet["task"]["steps"]
        .as_array_mut()
        .context("Missing steps.")?
        .push(json!(message));
    if !refs.is_empty() {
        packet["library"] = json!(library::context(p, &refs, 8192)?);
    }
    let bytes = encoded(&packet)?;
    ensure!(
        bytes.len() <= LIMIT,
        "Selected Codex packet exceeds 256 KiB."
    );
    let used = advice
        .iter()
        .map(|a| format!("{}@{}", a["key"].as_str().unwrap_or_default(), a["version"]))
        .collect::<Vec<_>>();
    let client = args.client.inspect()?;
    let mut ticket = json!({"id":id,"state":"prepared","backend":"codex","issued":now(),
       "task":plan.owner.id,"context":apps::context(p)?,"build_route":r["build"],"client":client,
       "project_prompt":limits,"request_sha256":sha(&bytes),"public_sha256":digest(&packet),
       "expires_in":args.expires_in,"used":used,"calls_reserved":0});
    if !refs.is_empty() {
        ticket["library_keys"] = json!(refs);
        ticket["library_sha256"] = json!(digest(&packet["library"]));
    }
    let op = json!({"schema":"kryzz.codex-job/v1","id":id,"client":client,"model":r["build"]["model"],
        "state":"prepared","request_sha256":ticket["request_sha256"],"approval_sha256":approval(&ticket),
        "budget":limits,"expires_in":args.expires_in,"used":used,"references":refs,
        "model_calls":0,"automated":false,"quota_verified":false,"notice":NOTICE});
    ticket["operator"] = op.clone();
    p.data["apps"]["tickets"][&id] = ticket;
    p.save_with("codex-prepared", &id, || {
        snapshot::fresh(&dest)?;
        write_new(&dest.join("request.json"), &bytes)?;
        write_new(&dest.join("operator.json"), &encoded(&op)?)
    })?;
    Ok(op)
}

struct Job {
    plan: Plan,
    id: String,
    dest: PathBuf,
    packet: Vec<u8>,
    max_bytes: usize,
}
impl Job {
    fn checked(p: &Project, plan: &Path, job: &Path, out: &Path, expected: &str) -> Result<Self> {
        let plan = Plan::load_work(p, plan)?;
        let dest = plan.destination(p, out)?;
        let job = snapshot::local(job)?;
        snapshot::outside(&dest, &job)?;
        snapshot::check_tree(&job, &["operator.json".into(), "request.json".into()])?;
        let packet = read(&job.join("request.json"), LIMIT)?;
        let public = parse(&packet)?;
        let id = public["ticket"]
            .as_str()
            .context("Missing ticket.")?
            .to_owned();
        slug(&id)?;
        let t = &p.data["apps"]["tickets"][&id];
        ensure!(
            t["backend"] == "codex"
                && t["state"] == expected
                && t["id"] == id
                && t["calls_reserved"] == 0
                && t["request_sha256"] == sha(&packet)
                && t["operator"]["approval_sha256"] == approval(t)
                && read(&job.join("operator.json"), 65536)? == encoded(&t["operator"])?,
            "Codex handoff is missing, altered, cancelled or already used."
        );
        let max_bytes = verify_selection(p, &plan, t, &public)?;
        Ok(Self {
            plan,
            id,
            dest,
            packet,
            max_bytes,
        })
    }
}

fn epoch() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn handoff(p: &mut Project, args: &Handoff) -> Result<Value> {
    ensure!(args.allow_share && args.allow_quota && args.allow_sandbox,
        "Review the data, subscription allowance and read-only session first. Confirm all three grants.");
    let first = Job::checked(p, &args.plan, &args.job, &args.out, "prepared")?;
    let t = &p.data["apps"]["tickets"][&first.id];
    ensure!(
        t["operator"]["approval_sha256"] == args.expect,
        "Confirm the exact reviewed approval hash."
    );
    ensure!(
        args.client.executable.is_some() == (t["client"]["mode"] == "checked_cli")
            && args
                .client
                .sha256
                .as_ref()
                .is_none_or(|h| t["client"]["executable_sha256"] == h.to_ascii_lowercase())
            && args.client.inspect()? == t["client"],
        "Use the same reviewed Codex client."
    );
    let job = Job::checked(p, &args.plan, &args.job, &args.out, "prepared")?;
    ensure!(
        job.id == first.id && job.dest == first.dest,
        "Job changed during sign-in check."
    );
    let t = &mut p.data["apps"]["tickets"][&job.id];
    let start = epoch();
    let end = start
        .checked_add(t["expires_in"].as_i64().context("Invalid expiry.")?)
        .context("Invalid expiry.")?;
    let model = t["build_route"]["model"].clone();
    let receipt = json!({"schema":"kryzz.codex-handoff/v1","id":job.id,"state":"awaiting_reply",
        "model":model,"client":t["client"],"request_sha256":t["request_sha256"],"approval_sha256":args.expect,
        "issued_unix":start,"expires_unix":end,"model_calls":0,"automated":false,"quota_verified":false,
        "notice":NOTICE,"share_only":"request.json","sandbox":"read-only",
        "interactive_argv":["codex","--sandbox","read-only","--ask-for-approval","on-request",
            "--disable","shell_tool","--disable","apps","--disable","hooks","--disable","multi_agent",
            "-c","web_search=\"disabled\"","--model",model]});
    t["handoff"] = receipt.clone();
    t["state"] = json!("awaiting_reply");
    p.save_with("codex-handed-off", &job.id, || {
        snapshot::fresh(&job.dest)?;
        write_new(&job.dest.join("request.json"), &job.packet)?;
        write_new(
            &job.dest.join("reply.schema.json"),
            RESPONSE_SCHEMA.as_bytes(),
        )
    })?;
    Ok(receipt)
}

fn import(p: &mut Project, args: &Import) -> Result<Value> {
    let job = Job::checked(p, &args.plan, &args.job, &args.out, "awaiting_reply")?;
    let t = &p.data["apps"]["tickets"][&job.id];
    let h = &t["handoff"];
    let start = h["issued_unix"].as_i64().context("Missing handoff.")?;
    let end = h["expires_unix"].as_i64().context("Missing expiry.")?;
    ensure!(
        h["id"] == job.id
            && h["approval_sha256"] == approval(t)
            && h["request_sha256"] == t["request_sha256"]
            && (start..end).contains(&epoch()),
        "Handoff expired or invalid. Issue a fresh reviewed request."
    );
    let path = snapshot::local(&args.answer)?;
    snapshot::outside(&path, &p.root)?;
    let raw = read(&path, if args.events { 2 * LIMIT } else { LIMIT })?;
    ensure!(
        sha(&raw) == args.expect.to_ascii_lowercase(),
        "Confirm the reviewed raw reply file hash."
    );
    let (answer, usage) = if args.events {
        events::parse_events(&raw)?
    } else {
        (
            parse(&raw).map_err(|_| anyhow::anyhow!("Invalid Codex reply JSON."))?,
            Value::Null,
        )
    };
    let files = validate(&job.plan, &job.id, &answer, job.max_bytes)
        .map_err(|_| anyhow::anyhow!("Codex reply is invalid or outside the approved scope."))?;
    let delta = apps::diff(&job.plan, &files)?;
    let proposal = json!({"schema":"kryzz.codex-proposal/v1","ticket":job.id,"status":"unverified",
        "verified":false,"approved":false,"provider":"codex","model":t["build_route"]["model"],
        "provenance":"operator_supplied","format":if args.events{"jsonl"}else{"reply"},
        "model_calls":0,"external_calls":null,"cost_usd":null,"reported_usage":usage,
        "approval_sha256":h["approval_sha256"],"file_sha256":sha(&raw),"answer_sha256":digest(&answer),
        "candidate_sha256":digest(&files),"diff_sha256":sha(&delta),"changes":job.plan.changes(&files)});
    let confirmed = Job::checked(p, &args.plan, &args.job, &args.out, "awaiting_reply")?;
    ensure!(
        confirmed.id == job.id && confirmed.dest == job.dest && (start..end).contains(&epoch()),
        "The reviewed job changed or expired."
    );
    let t = &mut p.data["apps"]["tickets"][&job.id];
    t["state"] = json!("pending");
    t["proposal"] = proposal.clone();
    t["answer_sha256"] = proposal["answer_sha256"].clone();
    p.save_with("codex-imported", &job.id, || {
        snapshot::fresh(&job.dest)?;
        write_new(&job.dest.join("answer.json"), &encoded(&answer)?)?;
        write_new(&job.dest.join("candidate.diff"), delta.as_bytes())?;
        write_new(&job.dest.join("receipt.json"), &encoded(&proposal)?)
    })?;
    Ok(proposal)
}
