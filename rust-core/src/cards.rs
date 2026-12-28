//! Only the exact, public v0.3 single-card synthetic fixture is recognized.
//! Nothing is embedded or fetched. Both file and decoded map must match.
use crate::{clean, digest, dump, parse, read, sha, Project};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::path::Path;
pub const PIN: &str = "ba27852e3bde4cf5fe7969abee9bf6c1c4f25d78ce73d76d742d41052f62a3d2";
const MAP: &str = "8a33b0960b391e873b83ac09e4d6a0237b3cc0fa2a5f0f5dd35f4945372c499e";
const SCOPE: &str = "Synthetic schema fixture. No measured benefit or license grant.";
const SIZE: usize = 1149;

pub fn records(p: &Project) -> Result<&Value> {
    let pack = &p.data["gamekit"];
    ensure!(
        pack["sha256"] == PIN && pack["records_sha256"] == MAP && digest(&pack["records"]) == MAP,
        "Import the pinned example pack first."
    );
    Ok(&pack["records"])
}
pub fn overview(p: &Project) -> Result<Value> {
    let count = if p.data.get("gamekit").is_some() {
        records(p)?;
        1
    } else {
        0
    };
    Ok(
        json!({"scope":"synthetic-reviewed","skills":count,"records":count,"references":0,
        "documentation_only":0,"manifest_sha256":(count==1).then_some(PIN)}),
    )
}
pub fn ingest(p: &mut Project, path: &Path) -> Result<Value> {
    p.check()?;
    let raw = read(path, 4_000_000)?;
    let key = sha(&raw);
    if key != PIN || raw.len() != SIZE {
        let lines = raw.split_inclusive(|c| *c == b'\n').count();
        let r = json!({"state":"quarantined","sha256":key,"reason":"Whole-file audit pin mismatch.","imported":0,"lines":lines});
        if p.data["quarantine"].get(&key).is_none() {
            p.data["quarantine"][&key] = r.clone();
            p.save("gamekit-quarantine", &key)?;
        }
        return Ok(r);
    }
    let c = parse(&raw)?;
    let id = c["id"].as_str().context("Invalid card.")?;
    let map = json!({id:c});
    ensure!(digest(&map) == MAP, "Unexpected card contents.");
    let pack = json!({"sha256":PIN,"bytes":SIZE,"records":map,"records_sha256":MAP});
    let new = p.data.get("gamekit").is_none();
    if new {
        p.data["gamekit"] = pack;
        p.save("gamekit-reviewed", PIN)?;
    } else {
        ensure!(p.data["gamekit"] == pack, "Stored pack differs.")
    }
    let mut result = overview(p)?;
    result["state"] = json!(if new { "reviewed" } else { "unchanged" });
    result["imported"] = json!(usize::from(new));
    result["bytes"] = json!(SIZE);
    Ok(result)
}
fn hits<'a>(c: &'a Value, query: &str) -> Result<Vec<&'a str>> {
    let lower = query.to_ascii_lowercase();
    let words: Vec<_> = lower.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let mut matched: Vec<_> = c["tags"]
        .as_array()
        .context("Missing tags.")?
        .iter()
        .filter_map(Value::as_str)
        .filter(|t| words.contains(t))
        .collect();
    matched.sort();
    Ok(matched)
}
pub fn search(p: &Project, query: &str, cap: usize) -> Result<Value> {
    ensure!(cap <= 2000, "Invalid context budget.");
    clean(query, 512, false)?;
    let mut out = vec![];
    for (key, c) in records(p)?.as_object().context("Invalid card pack.")? {
        let matched = hits(c, query)?;
        if matched.is_empty() && !key.eq_ignore_ascii_case(query.trim()) {
            continue;
        }
        let mut view = json!({"matched_tags":matched});
        for k in [
            "id",
            "kind",
            "title",
            "applicability",
            "content",
            "limits",
            "license",
            "validation_method",
        ] {
            view[k] = c[k].clone()
        }
        out.push(view);
        if dump(&out).len() > cap {
            out.pop();
        }
    }
    let n = if out.is_empty() { 0 } else { dump(&out).len() };
    Ok(json!({"scope":"synthetic-reviewed","usage":SCOPE,"matches":out,"reference_bytes":n}))
}
pub fn brief(p: &Project, key: &str, tags: &Value, cap: usize) -> Result<Value> {
    let c = &records(p)?[key];
    ensure!(
        c["kind"] == "skill" && !hits(c, &dump(tags))?.is_empty(),
        "Select a relevant reviewed skill."
    );
    let body = [
        SCOPE,
        c["title"].as_str().unwrap(),
        c["applicability"].as_str().unwrap(),
        c["content"].as_str().unwrap(),
        "Limits.",
        c["limits"].as_str().unwrap(),
        c["provenance"]["license_scope"].as_str().unwrap(),
    ]
    .join(" ");
    let advice = json!({"key":format!("gamekit/{key}"),"version":1,"tags":tags,"body":body,"tactic":"advice"});
    ensure!(
        dump(&[&advice]).len() <= cap,
        "Increase skill context for the complete card and limits."
    );
    Ok(advice)
}
