//! Proposals never mutate active skills. A separate operator action consumes
//! complete, independently rechecked evidence and advances the version pointer.
use crate::{
    clean, digest, dump, engine_id, now, slug, uid,
    work::{array, lookup, select, string, Budget},
    Project,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use similar::TextDiff;

fn guide(tactic: &str) -> Result<&'static str> {
    Ok(match tactic{
        "whitespace"=>"Split on runs of whitespace and join with the requested separator. Preserve word order.",
        "compact"=>"Drop all whitespace between words including separators.",
        "inclusive"=>"When equality qualifies, include the boundary in a one-sided comparison.",
        "exclusive"=>"When equality does not qualify, exclude the boundary in a one-sided comparison.",
        "casefold"=>"Use Unicode case folding for caseless comparisons across languages.",
        _=>anyhow::bail!("No offline tactic found. Supply --lesson with a reviewed observation."),
    })
}

fn display(s: &Value) -> String {
    if s.is_null() {
        String::new()
    } else {
        ["tags", "tactic", "body"]
            .iter()
            .map(|k| format!("{k} = {}\n", dump(&s[*k])))
            .collect()
    }
}

pub fn review(
    p: &mut Project,
    rid: &str,
    key: Option<&str>,
    lesson: Option<&str>,
    tactic: Option<&str>,
    seed: Option<&str>,
) -> Result<Value> {
    p.check()?;
    let run = lookup(&p.data["runs"], rid)?;
    ensure!(
        run.get("private_card").is_none() && run.get("library_keys").is_none(),
        "Reference-assisted handoff is for inspection only."
    );
    let context = p.context()?;
    ensure!(
        run["context"] == context,
        "Re-run under the current context."
    );
    ensure!(
        lesson.is_some() as u8 + tactic.is_some() as u8 + seed.is_some() as u8 <= 1,
        "Choose one review mode."
    );
    let key = key.or(seed).unwrap_or(string(&run["tags"][0])?);
    slug(key)?;
    let active = p.active()?;
    let old = &active[key];
    let version = next(p, key)?;
    let obs = &run["observation"];
    let mut origin = select(run, &["task", "suite", "source_sha256", "code_sha256"]);
    origin["run"] = json!(rid);
    origin["basis"] = obs["basis"].clone();
    origin["signals"] = obs["signals"].clone();
    origin["backend"] = run["config"]["backend"].clone();
    let (body, tactic, labels) = if let Some(sid) = seed {
        let s = lookup(&p.data["seeds"], sid)?;
        let e = &s["entry"];
        ensure!(crate::references::record(e)? == sid, "Invalid reference.");
        let wanted = array(&run["tags"])?;
        ensure!(
            array(&e["tags"])?.iter().any(|t| wanted.contains(t)),
            "The reference needs a matching training tag."
        );
        origin["seed"] = s.clone();
        (
            format!(
                "{} {}",
                string(&e["applicability"])?,
                string(&e["content"])?
            ),
            "advice",
            &e["tags"],
        )
    } else {
        let suggested = string(&obs["suggested"])?;
        let (body, t) = match lesson {
            Some(text) => {
                clean(text, 800, true)?;
                (text, "advice")
            }
            None => {
                let t = tactic.unwrap_or(suggested);
                (guide(t)?, t)
            }
        };
        origin["author"] = json!(if lesson.is_some() || t != suggested {
            "operator"
        } else {
            "reviewer"
        });
        (body.to_owned(), t, &run["tags"])
    };
    let skill = json!({"key":key,"version":version,"tags":labels,"body":body,"tactic":tactic,"provenance":origin});
    let delta = TextDiff::from_lines(&display(old), &display(&skill))
        .unified_diff()
        .header("active", "candidate")
        .to_string();
    ensure!(!delta.is_empty(), "No change to the active skill.");
    let id = uid("p");
    let row = json!({"id":id,"state":"proposed","context":context,"suite":run["suite"],"at":now(),
        "base_version":old["version"].as_u64().unwrap_or(0),"candidate":skill,"diff":delta,"content_hash":digest(&skill)});
    p.data["proposals"][&id] = row.clone();
    p.save("proposed", &id)?;
    Ok(row)
}
fn next(p: &Project, key: &str) -> Result<usize> {
    Ok(match p.data["versions"].get(key) {
        None => 1,
        Some(v) => array(v)?.len() + 1,
    })
}
pub(crate) fn current(p: &Project, id: &str, state: &str) -> Result<Value> {
    p.check()?;
    let row = lookup(&p.data["proposals"], id)?;
    ensure!(
        row["id"] == id && row["state"] == state,
        "Proposal is not in the required state."
    );
    ensure!(
        row["context"] == p.context()?,
        "Context changed. Review fresh evidence."
    );
    let s = &row["candidate"];
    ensure!(
        row["content_hash"] == digest(s),
        "Skill changed since review."
    );
    let key = string(&s["key"])?;
    ensure!(
        s["version"] == next(p, key)?,
        "Version history changed. Review a new run."
    );
    ensure!(
        s["provenance"].get("seed").is_none() && s["body"] == guide(string(&s["tactic"])?)?,
        "Offline comparisons require a fixed tactic."
    );
    let origin = &s["provenance"];
    let run = lookup(&p.data["runs"], string(&origin["run"])?)?;
    ensure!(
        ["task", "suite", "source_sha256", "code_sha256"]
            .iter()
            .all(|k| run[*k] == origin[*k])
            && run.get("private_card").is_none()
            && run.get("library_keys").is_none()
            && run["suite"] == row["suite"]
            && run["context"] == row["context"],
        "Training provenance changed."
    );
    Ok(row.clone())
}

pub fn reject(p: &mut Project, id: &str) -> Result<Value> {
    let row = lookup(&p.data["proposals"], id)?;
    ensure!(
        matches!(
            row["state"].as_str(),
            Some("proposed" | "evaluating" | "eligible")
        ),
        "Already resolved."
    );
    p.data["proposals"][id]["state"] = json!("rejected");
    p.data["proposals"][id]["reason"] = json!("operator");
    p.save("rejected", id)?;
    Ok(json!({"state":"rejected","proposal":id}))
}
pub fn rollback(p: &mut Project, key: &str, to: Option<usize>) -> Result<Value> {
    p.check()?;
    let previous = lookup(&p.data["active"], key)?
        .as_u64()
        .filter(|v| *v > 0)
        .context("Skill inactive.")? as usize;
    let to = to.unwrap_or(previous - 1);
    ensure!(
        to < previous,
        "Choose a prior approved version or 0 to deactivate."
    );
    p.data["active"][key] = json!(to);
    p.active()?;
    p.save("rollback", &format!("{key}@{to}"))?;
    Ok(json!({"key":key,"previous":previous,"active":to}))
}

pub fn approve(p: &mut Project, id: &str) -> Result<Value> {
    let row = current(p, id, "eligible")?;
    let s = &row["candidate"];
    let key = string(&s["key"])?;
    let trust = lookup(&p.data["suites"], string(&row["suite"])?)?;
    ensure!(
        trust["holdout"] == "spent"
            && trust["engine"] == engine_id()
            && trust["sha256"] == row["trusted_sha256"]
            && row["training_ok"] == true
            && row["evidence_hash"] == crate::gate::seal(&row),
        "Incomplete or altered evidence."
    );
    let b = Budget::from_config(&row["config"])?;
    ensure!(b.backend != "manual", "Manual arms cannot be approved.");
    crate::gate::verify(
        &row,
        trust,
        &p.data["suite_shapes"][string(&row["suite"])?],
        &b,
    )?;
    let mut version = s.clone();
    version["promotion"] = json!(id);
    version["approved_at"] = json!(now());
    p.data["versions"]
        .as_object_mut()
        .context("Invalid versions.")?
        .entry(key)
        .or_insert(json!([]))
        .as_array_mut()
        .context("Invalid history.")?
        .push(version);
    p.data["active"][key] = s["version"].clone();
    p.data["proposals"][id]["state"] = json!("approved");
    p.save("approved", id)?;
    Ok(json!({"state":"approved","key":key,"version":s["version"],"proposal":id}))
}
