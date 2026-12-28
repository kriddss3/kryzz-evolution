//! A matched manual experiment reserves blind cases at export and burns the
//! entire trial before the first verdict. No external generation is invoked.
use crate::{
    apps, clean, container, digest, dump, slug,
    snapshot::{self, Plan, Reply, MAX_BYTES},
    work::{array, string},
    write_new, Project,
};
use anyhow::{ensure, Context, Result};
use clap::{Args, Subcommand};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Subcommand)]
pub enum ExchangeCmd {
    /// Reserve validation and holdout cases. Write four independent, blind packets.
    Pair {
        proposal: String,
        validation: PathBuf,
        holdout: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Seal all four answers, then evaluate them once in the pinned sandbox.
    Score(ScoreArgs),
    /// Activate a lesson backed by current, attested paired improvements.
    Promote { proposal: String },
    /// Close an unpromoted lesson without activating it.
    Reject { proposal: String },
    /// Restore the preceding app lesson version, or disable version one.
    Revert { key: String },
}

#[derive(Args)]
pub struct ScoreArgs {
    pair: String,
    validation: PathBuf,
    holdout: PathBuf,
    answers: PathBuf,
    /// The operator confirms the same model, settings, budget and fresh sessions.
    #[arg(long, requires = "model")]
    attest_matched: bool,
    #[arg(long)]
    model: Option<String>,
}

pub fn dispatch(p: &mut Project, cmd: &ExchangeCmd) -> Result<Value> {
    p.check()?;
    match cmd {
        ExchangeCmd::Pair {
            proposal,
            validation,
            holdout,
            out,
        } => prepare(p, proposal, validation, holdout, out),
        ExchangeCmd::Score(args) => score(p, args),
        ExchangeCmd::Promote { proposal } => promote(p, proposal),
        ExchangeCmd::Reject { proposal } => {
            slug(proposal)?;
            let row = &mut p.data["apps"]["proposals"][proposal];
            ensure!(
                matches!(
                    row["state"].as_str(),
                    Some("proposed" | "eligible" | "measured-only")
                ),
                "Not a pending lesson."
            );
            row["state"] = json!("rejected");
            p.save("app-rejected", proposal)?;
            Ok(json!({"state":"rejected","id":proposal}))
        }
        ExchangeCmd::Revert { key } => {
            slug(key)?;
            apps::active(p)?;
            let value = p.data["apps"]["active"][key]
                .as_u64()
                .filter(|i| *i > 0)
                .context("Skill already disabled.")?
                - 1;
            p.data["apps"]["active"][key] = json!(value);
            apps::active(p)?;
            p.save("app-skill-reverted", key)?;
            Ok(json!({"key":key,"version":value}))
        }
    }
}

fn profile() -> Value {
    json!({"backend":"manual","provider":"Codex cloud thread","model":"same pinned model on all four",
        "effort":"same reasoning setting","max_invocations":1,"max_files":12,"max_changed_bytes":MAX_BYTES,
        "tools":"none","wall_seconds":300,"response_token_limit":6000})
}

fn proposal(p: &Project, id: &str, state: &str) -> Result<Value> {
    slug(id)?;
    if id == "sample" && state == "proposed" {
        return Ok(
            json!({"key":"quantity","version":1,"tags":["quantity","browser"],"body":apps::guide("bounds")?}),
        );
    }
    let app = &p.data["apps"];
    let row = &app["proposals"][id];
    ensure!(
        row["state"] == state
            && row["context"] == apps::context(p)?
            && row["skill_hash"] == digest(&row["skill"]),
        "Proposal closed, changed or stale."
    );
    verify_origin(p, row)?;
    Ok(row["skill"].clone())
}

fn verify_origin(p: &Project, row: &Value) -> Result<()> {
    let app = &p.data["apps"];
    let run = &app["runs"][string(&row["run"])?];
    let ticket = &app["tickets"][string(&run["ticket"])?];
    ensure!(
        run["id"] == row["run"]
            && run["context"] == row["context"]
            && run["runtime"] == container::runtime(p)?
            && run["worker"] == p.data["app_runtime"]["worker"]
            && ticket["state"] == "checked"
            && ticket["task"] == run["task"]
            && ticket["from_project"].is_null()
            && ticket.get("library_keys").is_none()
            && ticket["cycle"] == row["cycle"]
            && run["card"].is_null()
            && run["from_project"].is_null()
            && run["library_keys"].is_null(),
        "Use an independent checked work run."
    );
    if !row["cycle"].is_null() {
        let cycle = &app["cycles"][string(&row["cycle"])?];
        ensure!(
            cycle["run"] == row["run"]
                && cycle["state"] == "complete"
                && row["routing_sha256"] == digest(&cycle["proof"]),
            "Changed routing evidence."
        );
    }
    Ok(())
}

struct Trial {
    plans: [Plan; 2],
    claims: BTreeSet<String>,
    packets: BTreeMap<String, Value>,
    receipt: Value,
}
impl Trial {
    /// Derive the blind assignments again at scoring time. Even the file
    /// names must come from frozen inputs, never from a reply or ledger key.
    fn build(p: &Project, pid: &str, validation: &Path, holdout: &Path) -> Result<Self> {
        let skill = proposal(p, pid, "proposed")?;
        let baseline = if pid == "sample" {
            json!({})
        } else {
            apps::active(p)?
        };
        let notes = if pid == "sample" {
            json!([])
        } else {
            p.data["notes"].clone()
        };
        let mut candidate = baseline.clone();
        candidate[string(&skill["key"])?] = skill.clone();
        let plans = [
            Plan::load(p, validation, "validation")?,
            Plan::load(p, holdout, "holdout")?,
        ];
        let mut claims = BTreeSet::new();
        let mut packets = BTreeMap::new();
        let mut mapping = json!({});
        let profile = profile();
        for plan in &plans {
            let owner = &plan.owner;
            let marks = owner.fingerprints(&plan.files);
            ensure!(
                marks.iter().all(|k| !claims.contains(k)),
                "The blind tasks must be independent."
            );
            claims.extend(marks);
            let old = apps::pick(&baseline, &owner.tags)?;
            let new = apps::pick(&candidate, &owner.tags)?;
            ensure!(
                new.contains(&skill) && old != new,
                "Candidate must match both blind tasks within budget."
            );
            for (arm, hints) in [("baseline", old), ("candidate", new)] {
                let hash = digest(&json!([
                    plan.files,
                    owner.goal,
                    owner.steps,
                    hints,
                    notes,
                    profile
                ]));
                let ticket = format!("job-{}", &hash[..16]);
                let packet = apps::packet(plan, &ticket, &notes, &hints, &profile)?;
                mapping[&ticket] = json!({"arm":arm,"split":owner.split,"manifest":digest(owner),
                    "source":digest(&plan.files),"request":digest(&packet)});
                packets.insert(ticket, packet);
            }
        }
        ensure!(packets.len() == 4, "Use two distinct tasks.");
        let id = format!("pair-{}", &digest(&mapping)[..12]);
        let receipt = json!({"id":id,"proposal":pid,"skill":digest(&skill),"state":"awaiting",
            "mapping":mapping,"profile":profile,"context":apps::context(p)?});
        Ok(Self {
            plans,
            claims,
            packets,
            receipt,
        })
    }
}

fn prepare(
    p: &mut Project,
    pid: &str,
    validation: &Path,
    holdout: &Path,
    out: &Path,
) -> Result<Value> {
    let trial = Trial::build(p, pid, validation, holdout)?;
    let target = trial.plans[0].destination(p, out)?;
    trial.plans[1].destination(p, out)?;
    let id = string(&trial.receipt["id"])?;
    let app = &mut p.data["apps"];
    ensure!(
        app["pairs"].get(id).is_none()
            && trial.claims.iter().all(|k| app["spent"].get(k).is_none()),
        "These tasks or cases are already reserved."
    );
    for mark in &trial.claims {
        app["spent"][mark] = json!(id);
    }
    app["pairs"][id] = trial.receipt.clone();
    p.save_with("blind-tasks-reserved", id, || {
        snapshot::fresh(&target)?;
        for (key, packet) in &trial.packets {
            write_new(
                &target.join(format!("{key}.json")),
                format!("{}\n", dump(packet)).as_bytes(),
            )?;
        }
        Ok(())
    })?;
    Ok(
        json!({"id":id,"state":"awaiting","packets":trial.packets.keys().collect::<Vec<_>>(),"profile":profile()}),
    )
}

fn compare(manifest: &Value, arms: &Value) -> Result<Value> {
    let a = &arms["baseline"];
    let b = &arms["candidate"];
    let mut lost = vec![];
    let mut gained = vec![];
    let mut protected = vec![];
    let checks = array(&manifest["checks"])?;
    for (id, guard) in std::iter::once(("build", false)).chain(
        checks
            .iter()
            .map(|c| (c["id"].as_str().unwrap_or(""), c["protected"] == true)),
    ) {
        let before = a["checks"][id]
            .as_bool()
            .context("Missing baseline result.")?;
        let after = b["checks"][id]
            .as_bool()
            .context("Missing candidate result.")?;
        if before && !after {
            lost.push(id);
        }
        if !before && after {
            gained.push(id);
        }
        if guard && !after {
            protected.push(id);
        }
    }
    let improved = a["passed"] == false
        && b["passed"] == true
        && !gained.is_empty()
        && lost.is_empty()
        && protected.is_empty();
    Ok(
        json!({"arms":arms,"gained":gained,"lost":lost,"protected_failures":protected,"improved":improved}),
    )
}

fn score(p: &mut Project, args: &ScoreArgs) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(180);
    let key = &args.pair;
    slug(key)?;
    let pair = &p.data["apps"]["pairs"][key];
    ensure!(
        pair["state"] == "awaiting",
        "Pair unavailable or already consumed."
    );
    let pid = string(&pair["proposal"])?.to_owned();
    let trial = Trial::build(p, &pid, &args.validation, &args.holdout)?;
    ensure!(
        pair == &trial.receipt
            && trial
                .claims
                .iter()
                .all(|k| p.data["apps"]["spent"][k] == *key),
        "Wrong blind tasks, stale context or missing reservations."
    );
    let model = if args.attest_matched {
        let model = args
            .model
            .as_deref()
            .context("Record the common verified model label.")?;
        clean(model, 60, true)?;
        Some(model)
    } else {
        None
    };
    let directory = snapshot::local(&args.answers)?;
    let files = trial
        .packets
        .keys()
        .map(|ticket| format!("{ticket}.json"))
        .collect::<Vec<_>>();
    snapshot::check_tree(&directory, &files)?;
    let mut frozen = BTreeMap::new();
    let mut hashes = json!({});
    for ticket in trial.packets.keys() {
        let index = usize::from(pair["mapping"][ticket]["split"] == "holdout");
        let reply = Reply::load(&directory.join(format!("{ticket}.json")))?;
        let tree = trial.plans[index].apply(reply, ticket)?;
        hashes[ticket] = json!(digest(&tree));
        frozen.insert(ticket, tree);
    }
    let image = container::runtime(p)?;
    p.check()?;
    container::probe(&image, deadline)?;
    p.check()?;
    let pair = &mut p.data["apps"]["pairs"][key];
    pair["state"] = json!("incomplete");
    pair["answers"] = hashes;
    pair["runtime"] = json!(image);
    pair["operator_attested"] = json!(args.attest_matched);
    pair["model_label"] = json!(model);
    pair["external_usage"] = json!({"tokens":null,"cost_usd":null,"generation_ms":null});
    // A STOP, timeout, crash or rejected observation beyond this boundary
    // leaves the trial consumed. No scores exist before this commit.
    p.save("blind-responses-sealed", key)?;
    let mut results = json!({});
    let mut improved = true;
    for plan in &trial.plans {
        let manifest = json!(plan.owner);
        let mut arms = json!({});
        for (ticket, tree) in &frozen {
            let meta = &trial.receipt["mapping"][*ticket];
            if meta["split"] == plan.owner.split {
                p.check()?;
                arms[string(&meta["arm"])?] = container::grade(p, &manifest, tree, deadline)?;
            }
        }
        let summary = compare(&manifest, &arms)?;
        improved &= summary["improved"] == true;
        results[&plan.owner.split] = summary;
    }
    let state = if !args.attest_matched || pid == "sample" {
        "measured-only"
    } else if improved {
        "eligible"
    } else {
        "rejected"
    };
    ensure!(Instant::now() < deadline, "Evaluation deadline reached.");
    let pair = &mut p.data["apps"]["pairs"][key];
    pair["state"] = json!(state);
    pair["results"] = results.clone();
    pair["evidence_sha256"] = json!(digest(pair));
    if pid != "sample" {
        let row = &mut p.data["apps"]["proposals"][&pid];
        row["state"] = json!(state);
        row["pair"] = json!(key);
    }
    p.save("app-pair-scored", key)?;
    Ok(
        json!({"id":key,"state":state,"results":results,"operator_attested":args.attest_matched,"model":model}),
    )
}

fn verify_arms(summary: &Value, image: &str) -> Result<()> {
    let a = &summary["arms"]["baseline"];
    let b = &summary["arms"]["candidate"];
    let checks = a["checks"]
        .as_object()
        .context("Missing baseline results.")?;
    let gains = checks
        .iter()
        .filter(|(_, v)| **v == false)
        .map(|(id, _)| json!(id))
        .collect::<Vec<_>>();
    ensure!(
        summary["improved"] == true
            && !gains.is_empty()
            && array(&summary["lost"])?.is_empty()
            && array(&summary["protected_failures"])?.is_empty()
            && array(&summary["gained"])?.len() == gains.len()
            && gains.iter().all(|id| summary["gained"]
                .as_array()
                .is_some_and(|rows| rows.contains(id)))
            && a["passed"] == false
            && b["passed"] == true
            && a["runtime"] == image
            && b["runtime"] == image
            && a["worker"] == b["worker"]
            && a["worker"].is_string()
            && b["checks"]
                .as_object()
                .is_some_and(|r| r.len() == checks.len())
            && checks
                .iter()
                .all(|(k, v)| v.is_boolean() && b["checks"][k] == true),
        "Missing matched evidence or protected regression."
    );
    Ok(())
}

/// Revalidate a historical decision without using the *current* context.
/// A successful promotion itself changes the active-skill context hash.
pub(crate) fn verify_evidence(p: &Project, pid: &str) -> Result<()> {
    let app = &p.data["apps"];
    let row = &app["proposals"][pid];
    verify_origin(p, row)?;
    let id = string(&row["pair"])?;
    let mut pair = app["pairs"][id].clone();
    let checksum = pair
        .as_object_mut()
        .and_then(|o| o.remove("evidence_sha256"))
        .context("Missing evidence.")?;
    let image = container::runtime(p)?;
    ensure!(
        pair["id"] == id
            && pair["proposal"] == pid
            && pair["state"] == "eligible"
            && pair["operator_attested"] == true
            && pair["skill"] == digest(&row["skill"])
            && pair["skill"] == row["skill_hash"]
            && pair["context"] == row["context"]
            && pair["runtime"] == image
            && checksum == digest(&pair)
            && pair["answers"].as_object().is_some_and(|m| m.len() == 4)
            && pair["profile"] == profile(),
        "Stale or mismatched evidence."
    );
    ensure!(
        id == format!("pair-{}", &digest(&pair["mapping"])[..12])
            && pair["mapping"]
                .as_object()
                .is_some_and(|o| o.len() == 4 && o.keys().all(|k| pair["answers"][k].is_string())),
        "Invalid paired task mapping."
    );
    for split in ["validation", "holdout"] {
        verify_arms(&pair["results"][split], &image)?;
        for arm in ["baseline", "candidate"] {
            ensure!(
                pair["results"][split]["arms"][arm]["worker"] == p.data["app_runtime"]["worker"],
                "Worker pin differs from paired evidence."
            );
        }
    }
    Ok(())
}

fn promote(p: &mut Project, pid: &str) -> Result<Value> {
    let mut skill = proposal(p, pid, "eligible")?;
    verify_evidence(p, pid)?;
    let row = &p.data["apps"]["proposals"][pid];
    let id = string(&row["pair"])?;
    let key = string(&skill["key"])?.to_owned();
    slug(&key)?;
    skill["proposal"] = json!(pid);
    skill["provenance"] = row["run"].clone();
    skill["evidence"] = json!(id);
    let app = &mut p.data["apps"];
    let versions = &mut app["versions"][&key];
    if versions.is_null() {
        *versions = json!([]);
    }
    let history = versions.as_array_mut().context("Invalid app history.")?;
    ensure!(
        skill["version"] == history.len() + 1,
        "Stale lesson version."
    );
    history.push(skill.clone());
    app["active"][&key] = skill["version"].clone();
    app["proposals"][pid]["state"] = json!("promoted");
    apps::active(p)?;
    p.save("app-skill-promoted", pid)?;
    Ok(skill)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn improvement_needs_gains_and_no_protected_loss() {
        let m = json!({"checks":[{"id":"new","protected":false},{"id":"prior","protected":true}]});
        let mut arms = json!({"baseline":{"runtime":"image","worker":"pin","passed":false,"checks":{"build":true,"prior":true,"new":false}},
            "candidate":{"runtime":"image","worker":"pin","passed":true,"checks":{"build":true,"prior":true,"new":true}}});
        let win = compare(&m, &arms).unwrap();
        verify_arms(&win, "image").unwrap();
        assert!(verify_arms(&win, "other").is_err());
        arms["candidate"]["checks"]["prior"] = json!(false);
        let lost = compare(&m, &arms).unwrap();
        assert_eq!(lost["protected_failures"], json!(["prior"]));
        assert_eq!(lost["lost"], json!(["prior"]));
        assert_eq!(lost["improved"], false);
        assert!(verify_arms(&lost, "image").is_err());
    }
}
