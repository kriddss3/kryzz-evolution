//! Paired comparisons. A failed check is a veto, even with a net gain.
//! Persist the holdout burn before looking at its first result.
use crate::{
    digest,
    learning::current,
    sha,
    suite::{mark, Suite},
    work::{array, assess, request, string, Budget},
    Project,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{collections::HashSet, path::Path};

const SPLITS: [&str; 3] = ["train", "validation", "holdout"];

pub(crate) fn shape(t: &Value) -> Value {
    json!({"split":t["split"],"protected":t["protected"],"task":digest(t),
        "checks":t["checks"].as_array().unwrap().len(),"source":sha(t["source"].as_str().unwrap())})
}
pub(crate) fn seal(row: &Value) -> String {
    digest(&json!([
        row["evidence"],
        row["config"],
        row["trusted_sha256"]
    ]))
}
fn arm_checks(row: &Value) -> Result<Vec<bool>> {
    let checks: Vec<bool> = serde_json::from_value(row["checks"].clone())?;
    ensure!(
        !checks.is_empty() && row["passed"] == checks.iter().all(|v| *v),
        "Incomplete or inconsistent checks."
    );
    Ok(checks)
}

pub fn pair_stats(pairs: &[Value]) -> Result<Value> {
    ensure!(!pairs.is_empty(), "Missing comparisons.");
    let (mut old, mut new, mut gained) = (0, 0, 0);
    let (mut wins, mut regressions, mut lost, mut failures) = (vec![], vec![], vec![], vec![]);
    for pair in pairs {
        let left = arm_checks(&pair["old"])?;
        let right = arm_checks(&pair["new"])?;
        ensure!(left.len() == right.len(), "Mismatched arm lengths.");
        let task = string(&pair["task"])?;
        let a = pair["old"]["passed"] == true;
        let b = pair["new"]["passed"] == true;
        old += i32::from(a);
        new += i32::from(b);
        if b && !a {
            wins.push(task)
        }
        if a && !b {
            regressions.push(task)
        }
        if pair["protected"].as_bool().context("Missing protection.")? && !b {
            failures.push(task)
        }
        for (i, (before, after)) in left.into_iter().zip(right).enumerate() {
            if before && !after {
                lost.push(json!([task, i]))
            }
            if after && !before {
                gained += 1
            }
        }
    }
    let safe = lost.is_empty() && regressions.is_empty() && failures.is_empty();
    Ok(
        json!({"tasks":pairs.len(),"old_pass":old,"new_pass":new,"wins":wins,
        "regressions":regressions,"lost_checks":lost,"protected_failures":failures,
        "gained_checks":gained,"safe":safe,"improved":safe && new>old}),
    )
}
fn totals(pairs: &[Value]) -> Result<Value> {
    let mut result = json!({});
    for side in ["old", "new"] {
        for k in [
            "input_tokens",
            "cached_input_tokens",
            "output_tokens",
            "cost_usd",
            "prompt_bytes",
            "output_bytes",
            "generate_ms",
            "check_ms",
        ] {
            let mut total = 0.0;
            for pair in pairs {
                let value = pair[side]["metrics"][k]
                    .as_f64()
                    .context("Missing offline metrics.")?;
                ensure!(value >= 0.0, "Negative usage.");
                total += value;
            }
            result[side][k] = if k.ends_with("_ms") {
                json!((total * 1000.0).round() / 1000.0)
            } else {
                json!(total as u64)
            };
        }
    }
    Ok(result)
}
fn order(i: usize) -> [&'static str; 2] {
    if i.is_multiple_of(2) {
        ["old", "new"]
    } else {
        ["new", "old"]
    }
}
fn label(i: usize, split: &str, t: &Value) -> Result<String> {
    Ok(if split == "holdout" {
        format!("blind-{}", i + 1)
    } else {
        string(&t["id"])?.to_owned()
    })
}
fn evaluate(
    p: &Project,
    split: &str,
    tasks: &[&Value],
    b: &mut Budget,
    old: &Value,
    new: &Value,
) -> Result<Value> {
    let mut pairs = Vec::new();
    let config = digest(&b.config);
    for (i, t) in tasks.iter().copied().enumerate() {
        let mut pair = json!({"task":label(i,split,t)?,"protected":t["protected"],"config_sha256":config,
             "task_sha256":digest(t),"order":order(i)});
        for side in order(i) {
            let pool = if side == "old" { old } else { new };
            pair[side] = assess(p, t, b, pool, &p.data["notes"], None, &[])?.0;
        }
        pairs.push(pair);
    }
    Ok(json!({"summary":pair_stats(&pairs)?,"metrics":totals(&pairs)?,"pairs":pairs}))
}
fn passes(report: &Value, s: &Value, split: &str) -> Result<bool> {
    let pairs = array(&report["pairs"])?;
    let stats = pair_stats(pairs)?;
    ensure!(
        stats == report["summary"],
        "Measured summary does not match pairs."
    );
    let rule = if split == "train" { "safe" } else { "improved" };
    if stats[rule] != true {
        return Ok(false);
    }
    let ident = format!("{}@{}", string(&s["key"])?, s["version"]);
    let mut source_passed = false;
    for pair in pairs {
        if pair["new"]["passed"] == true {
            if pair["task"] == s["provenance"]["task"] {
                source_passed = true
            }
            if pair["old"]["passed"] == false
                && !array(&pair["new"]["used"])?.iter().any(|v| v == &ident)
            {
                return Ok(false);
            }
        }
    }
    Ok(split != "train" || source_passed)
}

pub(crate) fn verify(row: &Value, trust: &Value, shapes: &Value, b: &Budget) -> Result<()> {
    let shapes = array(shapes)?;
    ensure!(shapes.len() * 2 <= b.limits.calls, "Incomplete budget.");
    let config = digest(&b.config);
    for split in SPLITS {
        let report = &row["evidence"][split];
        let pairs = array(&report["pairs"])?;
        let expected: Vec<_> = shapes.iter().filter(|t| t["split"] == split).collect();
        ensure!(
            expected.len() == pairs.len()
                && passes(report, &row["candidate"], split)?
                && report["metrics"] == totals(pairs)?,
            "Paired gate no longer holds."
        );
        for (i, (pair, t)) in pairs.iter().zip(expected).enumerate() {
            ensure!(
                pair["task_sha256"] == t["task"]
                    && pair["protected"] == t["protected"]
                    && pair["config_sha256"] == config
                    && pair["order"] == json!(order(i)),
                "Mismatched pair metadata."
            );
            if split == "train" {
                ensure!(pair["task"] == trust["train"][i], "Training task changed.")
            }
            if split == "holdout" {
                ensure!(
                    pair["task"] == format!("blind-{}", i + 1),
                    "Unexpected final label."
                )
            }
            for side in ["old", "new"] {
                let arm = &pair[side];
                ensure!(
                    arm["source_sha256"] == t["source"]
                        && array(&arm["checks"])?.len()
                            == t["checks"].as_u64().context("Missing checks.")? as usize,
                    "Pair does not match pinned task."
                );
            }
        }
    }
    Ok(())
}

fn required_tasks(p: &Project, old: &Value, suite: &Suite) -> Result<Vec<String>> {
    let mut final_inputs = vec![];
    for split in ["validation", "holdout"] {
        let tasks = suite.split(split);
        ensure!(
            tasks.iter().any(|t| t["protected"] == true)
                && tasks.iter().any(|t| t["protected"] == false),
            "Each evaluation split needs a protected and an ordinary task."
        );
    }
    for t in suite.split("holdout") {
        for c in array(&t["checks"])? {
            final_inputs.push(mark(&c["args"]))
        }
    }
    let spent = array(&p.data["spent"])?;
    ensure!(
        !final_inputs.iter().any(|fp| spent.iter().any(|v| v == fp)),
        "Holdout input already consumed."
    );
    let present: HashSet<_> = suite
        .split("validation")
        .into_iter()
        .filter(|t| t["protected"] == true)
        .map(digest)
        .collect();
    for active in old.as_object().context("Invalid active skills.")?.values() {
        let source = &p.data["proposals"][string(&active["promotion"])?];
        for pair in array(&source["evidence"]["validation"]["pairs"])? {
            ensure!(
                pair["protected"] == false || present.contains(string(&pair["task_sha256"])?),
                "Carry forward protected validation tasks from active skill versions."
            );
        }
    }
    Ok(final_inputs)
}
fn record(p: &mut Project, row: &Value, event: &str) -> Result<()> {
    let id = string(&row["id"])?;
    p.data["proposals"][id] = row.clone();
    p.save(event, id)
}
pub fn compare(
    p: &mut Project,
    path: &Path,
    id: &str,
    b: &mut Budget,
    pilot: bool,
) -> Result<Value> {
    ensure!(
        b.backend != "manual",
        "Manual arms cannot establish matched settings."
    );
    let mut row = current(p, id, "proposed")?;
    let suite = Suite::register(p, path, false)?;
    ensure!(
        row["suite"] == suite.id && p.data["suites"][&suite.id]["holdout"] == "sealed",
        "Wrong or spent suite."
    );
    let old = p.active()?;
    let mut new = old.clone();
    let s = row["candidate"].clone();
    let key = string(&s["key"])?;
    new[key] = s.clone();
    let validation = suite.split("validation");
    let final_inputs = if pilot {
        ensure!(row.get("pilot").is_none(), "This pilot was already opened.");
        ensure!(
            (1..=4).contains(&validation.len())
                && validation.iter().any(|t| t["protected"] == true),
            "A pilot needs 1 to 4 validation tasks including a protected task."
        );
        b.check(p, 2 * validation.len())?;
        Vec::new()
    } else {
        b.check(p, 2 * suite.tasks.len())?;
        required_tasks(p, &old, &suite)?
    };
    for split in SPLITS {
        if pilot && split != "validation" {
            continue;
        }
        let mut matched = false;
        for t in suite.split(split) {
            let eligible = pilot
                || if split == "train" {
                    t["id"] == s["provenance"]["task"]
                } else {
                    t["protected"] == false
                };
            let (refs, _) = request(t, &new, &p.data["notes"], b)?;
            matched |= eligible && refs.iter().any(|r| r["key"] == key);
        }
        ensure!(
            matched,
            "No matching candidate within the context budget for every required split."
        );
    }
    if pilot {
        row["pilot"] =
            json!({"id":id,"state":"pilot-incomplete","config":b.config,"suite":suite.pin});
        record(p, &row, "pilot-opened")?;
        row["pilot"]["evidence"]["validation"] =
            evaluate(p, "validation", &validation, b, &old, &new)?;
        row["pilot"]["state"] = json!("pilot-only");
        record(p, &row, "pilot-finished")?;
        return Ok(row["pilot"].take());
    }
    row["state"] = json!("evaluating");
    row["config"] = b.config.clone();
    row["evidence"] = json!({});
    row["trusted_sha256"] = json!(suite.pin);
    record(p, &row, "evaluation-started")?;
    for split in SPLITS {
        b.check(p, 0)?;
        if split == "holdout" {
            p.data["suites"][&suite.id]["holdout"] = json!("spent");
            p.data["spent"]
                .as_array_mut()
                .context("Invalid spent data.")?
                .extend(final_inputs.iter().map(|s| json!(s)));
            p.save("holdout-opened", id)?;
        }
        let report = evaluate(p, split, &suite.split(split), b, &old, &new)?;
        let enough = passes(&report, &s, split)?;
        row["evidence"][split] = report;
        if split == "train" {
            row["training_ok"] = json!(enough)
        } else if !enough || row["training_ok"] != true {
            row["state"] = json!("rejected");
            row["reason"] = json!(if !enough {
                format!("{split} gate")
            } else {
                "training gate".to_owned()
            });
            record(p, &row, "gate-rejected")?;
            return Ok(row);
        }
        record(p, &row, &format!("scored-{split}"))?;
    }
    b.check(p, 0)?;
    row["evidence_hash"] = json!(seal(&row));
    row["state"] = json!("eligible");
    record(p, &row, "eligible")?;
    Ok(row)
}
