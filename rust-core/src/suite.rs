use crate::{clean, digest, engine_id, evaluator, parse, read, sha, slug, tags, Project};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema: String,
    id: String,
    tasks: Vec<Task>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Task {
    id: String,
    group: String,
    split: String,
    protected: bool,
    tags: Vec<String>,
    goal: String,
    source: String,
    checks: Vec<Check>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Check {
    args: Vec<Value>,
    expect: Value,
}

pub struct Suite {
    pub id: String,
    pub pin: String,
    pub tasks: Vec<Value>,
}

fn bounded(v: &Value, depth: usize) -> Result<()> {
    ensure!(depth <= 4, "Input nesting limit.");
    match v {
        Value::Array(a) => {
            ensure!(a.len() <= 64, "Input list too long.");
            for child in a {
                bounded(child, depth + 1)?;
            }
        }
        Value::String(s) => {
            ensure!(s.len() <= 1024, "Input too long.");
            if !s.trim().is_empty() {
                clean(s, 1024, false)?
            }
        }
        Value::Number(n) => ensure!(
            n.as_f64().is_some_and(|n| n.abs() <= 1e12),
            "Number out of range."
        ),
        Value::Object(_) => anyhow::bail!("Only scalars or short lists supported."),
        _ => {}
    }
    Ok(())
}
pub fn mark(args: &Value) -> String {
    digest(&json!(["args", args]))
}

impl Suite {
    pub fn register(p: &mut Project, path: &Path, create: bool) -> Result<Self> {
        let bytes = read(path, 512_000)?;
        let pin = sha(&bytes);
        let raw = parse(&bytes)?;
        ensure!(
            raw.is_object()
                && raw["tasks"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().all(|r| r.is_object()
                        && r["checks"]
                            .as_array()
                            .is_some_and(|checks| checks.iter().all(Value::is_object)))),
            "Suites, tasks and checks must be objects."
        );
        let doc: Document = serde_json::from_value(raw).context("Unexpected suite fields.")?;
        ensure!(
            doc.schema == "kryzz.tasks/v1" && (1..=24).contains(&doc.tasks.len()),
            "Expected 1 to 24 tasks in kryzz.tasks/v1."
        );
        let id = doc.id;
        slug(&id)?;
        let mut ids = HashSet::new();
        let mut marks = BTreeMap::new();
        let mut tasks = Vec::new();
        let mut train = Vec::new();
        for mut t in doc.tasks {
            slug(&t.id)?;
            slug(&t.group)?;
            ensure!(ids.insert(t.id.clone()), "Duplicate task id.");
            ensure!(
                matches!(t.split.as_str(), "train" | "validation" | "holdout"),
                "Invalid task split."
            );
            if t.split == "train" {
                train.push(t.id.clone())
            }
            t.tags = tags(&json!(t.tags))?;
            clean(&t.goal, 1024, false)?;
            clean(&t.source, 4096, false)?;
            let sig = evaluator::signature(&t.source)?;
            ensure!(
                (1..=20).contains(&t.checks.len()),
                "Supply 1 to 20 checks per task."
            );
            let mut fingerprints = vec![
                digest(&json!(["group", t.group])),
                digest(&json!(["id", t.id])),
                digest(&json!(["source", evaluator::normalized(&t.source)?])),
                digest(&json!(["goal", t.goal.trim().to_lowercase()])),
            ];
            let mut inputs = HashSet::new();
            for c in &t.checks {
                ensure!(c.args.len() + 1 == sig.len(), "Check arity mismatch.");
                let args = json!(c.args);
                bounded(&args, 0)?;
                bounded(&c.expect, 0)?;
                let fp = mark(&args);
                ensure!(inputs.insert(fp.clone()), "Repeated input within a task.");
                fingerprints.push(fp);
            }
            for fp in fingerprints {
                ensure!(
                    marks.entry(fp.clone()).or_insert_with(|| t.split.clone()) == &t.split
                        && p.data["split_ids"].get(&fp).is_none_or(|s| s == &t.split),
                    "Split leakage. Use independent tasks and inputs."
                );
            }
            tasks.push(json!(t));
        }
        let engine = engine_id();
        if let Some(row) = p.data["suites"].get(&id) {
            ensure!(
                row["sha256"] == pin && row["engine"] == engine,
                "Suite or evaluator changed. Restore the pinned bytes and runtime."
            );
        } else {
            ensure!(create, "Register the trusted suite first with task.");
            p.check()?;
            for (fp, split) in marks {
                p.data["split_ids"][fp] = json!(split)
            }
            p.data["suites"][&id] =
                json!({"sha256":pin,"engine":engine,"train":train,"holdout":"sealed"});
            p.data["suite_shapes"][&id] =
                json!(tasks.iter().map(crate::gate::shape).collect::<Vec<_>>());
            p.save("registered", &id)?;
        }
        Ok(Self { id, pin, tasks })
    }
    pub fn split(&self, name: &str) -> Vec<&Value> {
        self.tasks.iter().filter(|t| t["split"] == name).collect()
    }
    pub fn training(&self, key: &str) -> Result<&Value> {
        self.tasks
            .iter()
            .find(|t| t["split"] == "train" && t["id"] == key)
            .context("Only registered training tasks can be run.")
    }
}
