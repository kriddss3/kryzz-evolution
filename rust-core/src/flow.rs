//! Manual v0.4 cycles. Each externally observable transition is committed
//! independently. The timeline is a projection, never a raw provider log.
use crate::{
    apps, container, digest, engine, now, providers, slug,
    snapshot::{self, Plan, Reply},
    uid,
    work::{array, string},
    Project,
};
use anyhow::{ensure, Context, Result};
use clap::Args;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub const BLOCKED:&str="Native OpenCode and Parallel are blocked until the separate engine and sandbox contract are verified. No model or search call was made.";

#[derive(Args)]
pub struct Cycle {
    plan: PathBuf,
    #[arg(long)]
    out: PathBuf,
    /// Reply for a current app handoff ticket, required for a manual route.
    #[arg(long)]
    answer: Option<PathBuf>,
    #[arg(long, default_value_t = 1)]
    max_calls: u8,
    /// Reserved for the separate native engine. Execution is blocked.
    #[arg(long)]
    steps: Option<u8>,
    #[arg(long)]
    allow_native: bool,
    #[arg(long)]
    allow_live: bool,
    #[arg(long)]
    allow_spend: bool,
    #[arg(long)]
    references: Option<PathBuf>,
    #[arg(long)]
    share_references: bool,
}

fn emit(p: &mut Project, id: &str, stage: &str, verdict: Option<&Value>) -> Result<()> {
    let cycle = &mut p.data["apps"]["cycles"][id];
    cycle["state"] = json!(stage);
    let events = cycle["events"]
        .as_array_mut()
        .context("Missing cycle events.")?;
    ensure!(events.len() < 64, "Cycle event limit reached.");
    let mut e = json!({"seq":events.len()+1,"at":now(),"kind":"stage","stage":stage,"agent":stage,"parent_id":null});
    if let Some(row) = verdict {
        e["kind"] = json!("verdict");
        e["passed"] = row["passed"].clone();
        e["checks"] = row["checks"].clone();
        e["diff_sha256"] = row["diff"].clone();
    }
    events.push(e);
    p.save(&format!("cycle-{stage}"), id)
}

/// Poll only the fields defined for the offline subset. Reject unexpected
/// metadata even for a checksummed ledger before sending it to a viewer.
pub fn stream(p: &Project, cycle: Option<&str>, after: usize) -> Result<Value> {
    let cycles = &p.data["apps"]["cycles"];
    let id = cycle
        .or_else(|| {
            p.data["audit"].as_array()?.iter().rev().find_map(|e| {
                let id = e["ref"].as_str()?;
                cycles.get(id).map(|_| id)
            })
        })
        .context("No recorded cycle.")?;
    slug(id)?;
    let c = &cycles[id];
    ensure!(c["id"] == id, "No recorded cycle for this selection.");
    let cap = c["call_cap"]
        .as_u64()
        .filter(|n| *n <= 3)
        .context("Invalid cycle limit.")?;
    let plan = engine::plan(&c["routes"], cap as u8)?;
    ensure!(
        plan.invocations.is_empty()
            && c["attempts"] == 0
            && c["step_cap"].is_null()
            && c["fixture"] == false,
        "Unknown event source."
    );
    let events = array(&c["events"])?;
    ensure!(
        events.len() <= 64 && events.last().is_some_and(|e| e["stage"] == c["state"]),
        "Missing or excessive events."
    );
    let mut output = vec![];
    for (index, e) in events.iter().enumerate() {
        let stage = string(&e["stage"])?;
        ensure!(
            e["seq"] == index + 1
                && matches!(stage, "checking" | "complete" | "blocked")
                && e["agent"] == stage
                && e["parent_id"].is_null(),
            "Invalid stage event."
        );
        let at = string(&e["at"])?;
        time::OffsetDateTime::parse(at, &time::format_description::well_known::Rfc3339)
            .context("Invalid event timestamp.")?;
        let mut safe = json!({"at":at,"seq":index+1,"kind":"stage","stage":stage,"agent":stage,"parent_id":null});
        if e["kind"] == "verdict" {
            let checks = e["checks"].as_object().context("Missing verdict map.")?;
            ensure!(
                stage == "checking"
                    && e["passed"].is_boolean()
                    && !checks.is_empty()
                    && checks
                        .iter()
                        .all(|(k, v)| slug(k).is_ok() && v.is_boolean()),
                "Malformed verdict."
            );
            let hash = string(&e["diff_sha256"])?;
            ensure!(
                hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
                "Invalid diff checksum."
            );
            safe["kind"] = json!("verdict");
            safe["checks"] = e["checks"].clone();
            safe["passed"] = e["passed"].clone();
            safe["diff_sha256"] = json!(hash);
        }
        ensure!(safe == *e, "Unexpected event field.");
        if index >= after {
            output.push(safe);
        }
    }
    for field in ["proposal", "run"] {
        if !c[field].is_null() {
            slug(string(&c[field])?)?;
        }
    }
    Ok(
        json!({"schema":"kryzz.events/v1","cycle":id,"state":c["state"],"fixture":false,
        "routes":c["routes"],"events":output,"cursor":events.len(),"attempts":0,
        "call_cap":cap,"step_cap":null,"proposal":c["proposal"],"run":c["run"]}),
    )
}

pub fn cycle(p: &mut Project, args: &Cycle) -> Result<Value> {
    p.check()?;
    let routes = providers::routes(p)?;
    let planned = engine::plan_with_steps(&routes, args.max_calls, args.steps)?;
    ensure!(
        planned.invocations.is_empty()
            && !args.allow_native
            && !args.allow_live
            && !args.allow_spend
            && args.references.is_none()
            && !args.share_references,
        BLOCKED
    );
    let answer = args
        .answer
        .as_deref()
        .context("Use app handoff, then supply --answer.")?;
    let plan = Plan::load_work(p, &args.plan)?;
    let target = plan.destination(p, &args.out)?;
    let deadline = Instant::now() + Duration::from_secs(180);
    container::probe(&container::runtime(p)?, deadline)?;
    p.check()?;
    let id = uid("cycle");
    ensure!(
        p.data["apps"]["cycles"].get(&id).is_none(),
        "Cycle ID collision."
    );
    let initial = json!({"id":id,"task":plan.owner.id,"routes":routes,"proof":{},"started":now(),
        "state":"starting","call_cap":args.max_calls,"planned":0,"attempts":0,"events":[],
        "fixture":false,"step_cap":null});
    snapshot::fresh(&target)?;
    p.data["apps"]["cycles"][&id] = initial.clone();
    let result = (|| -> Result<Value> {
        let reply = Reply::load(answer)?;
        let ticket = reply.ticket.clone();
        let row = &p.data["apps"]["tickets"][&ticket];
        ensure!(row["manual_route"]==routes["build"] && row["backend"]=="manual" && row["state"]=="pending"
            && row["task"]==plan.owner.id && row["card"].is_null() && row["from_project"].is_null()
            && row["library_keys"].is_null() && row.get("project_prompt").is_none() && row["cycle"].is_null() && row["context"]==apps::context(p)?,
            "Use an independent app handoff with the current route. Check reference-assisted replies with app check.");
        let pin = digest(&reply);
        plan.apply(reply, &ticket)?;
        let tr = &mut p.data["apps"]["tickets"][&ticket];
        tr["cycle"] = json!(id);
        tr["cycle_answer_sha256"] = json!(pin);
        let c = &mut p.data["apps"]["cycles"][&id];
        c["ticket"] = json!(ticket);
        c["proof"]["build"] = json!({"route":routes["build"],"calls":0,"external_usage":null});
        emit(p, &id, "checking", None)?;
        let run = apps::check_bound(
            p,
            &args.plan,
            answer,
            &target.join("review"),
            deadline,
            Some(&ticket),
        )?;
        let c = &mut p.data["apps"]["cycles"][&id];
        c["run"] = run["id"].clone();
        c["passed"] = run["passed"].clone();
        emit(p, &id, "checking", Some(&run))?;
        let lesson = apps::guide(string(&run["signals"][0])?)?;
        let c = &mut p.data["apps"]["cycles"][&id];
        for role in ["critic", "reviewer"] {
            c["proof"][role] = json!({"route":routes[role],"calls":0});
        }
        c["observation"] = json!(lesson);
        ensure!(Instant::now() < deadline, "Cycle deadline reached.");
        let proposal = if apps::active(p)?[string(&run["tags"][0])?]["body"] == lesson {
            Value::Null
        } else {
            let rec = apps::propose(p, string(&run["id"])?, Some(lesson))?;
            let pid = string(&rec["id"])?;
            p.data["apps"]["proposals"][pid]["origin"] = json!("routed-review");
            json!(pid)
        };
        let c = &mut p.data["apps"]["cycles"][&id];
        c["proposal"] = proposal;
        c["finished"] = json!(now());
        emit(p, &id, "complete", None)?;
        Ok(p.data["apps"]["cycles"][&id].clone())
    })();
    if result.is_err() {
        // Never commit speculative in-memory changes from a failed review
        // export. Reload the last durable checkpoint before recording a block.
        let mut current = Project::open(p.root.parent().context("Missing home.")?, &p.name)?;
        let app = &mut current.data["apps"];
        let c = &mut app["cycles"][&id];
        if c.is_null() {
            *c = initial;
        }
        ensure!(c["state"] != "complete", "Cycle already complete.");
        let failed = c["state"].clone();
        c["failed_at"] = failed;
        c["finished"] = json!(now());
        if let Some(key) = c["ticket"].as_str().map(str::to_owned) {
            let t = &mut app["tickets"][key];
            if t["state"] == "pending" && t["cycle"] == id {
                let r = t.as_object_mut().context("Malformed ticket.")?;
                r.remove("cycle");
                r.remove("cycle_answer_sha256");
            }
        }
        emit(&mut current, &id, "blocked", None)?;
        *p = current;
    }
    result
}
