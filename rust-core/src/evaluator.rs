//! Offline verification of a deliberately narrow set of function shapes.
//! Candidate text is input to a bounded parser. No general-purpose interpreter,
//! host tools, files, network or environment are available to a candidate.
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use unicode_casefold::UnicodeCaseFold;

macro_rules! pattern {
    ($s:literal) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($s).expect("static pattern"));
        &*RE
    }};
}
use pattern;

mod model;
mod patch;
mod text;
use model::Model;
pub use patch::{excerpt, patch, patch_against};

const UNSUPPORTED: &str = "Unsupported offline function shape.";

fn identifier(s: &str) -> Result<()> {
    let keywords = "False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield";
    ensure!(
        pattern!(r"^[A-Za-z][A-Za-z0-9_]{0,47}$").is_match(s)
            && !keywords.split_whitespace().any(|k| k == s),
        "Invalid identifier."
    );
    Ok(())
}

/// Function name, then positional parameters. The whole body must be supported.
pub fn signature(source: &str) -> Result<Vec<String>> {
    Ok(Model::parse(source)?.signature())
}

/// Canonical comparison key for split-leakage checks.
pub fn normalized(source: &str) -> Result<String> {
    Model::parse(source)?.render()
}

pub fn generate(backend: &str, source: &str, tactics: &[&str]) -> Result<String> {
    let mut model = Model::parse(source)?;
    model.rewrite(backend, tactics)?;
    model.render()
}

fn compatible<'a>(task: &Value, code: &'a str) -> Result<Model<'a>> {
    let candidate = Model::parse(code)?;
    ensure!(
        candidate.signature() == signature(task["source"].as_str().context(UNSUPPORTED)?)?,
        "Changed function signature."
    );
    Ok(candidate)
}

fn cases(task: &Value) -> Result<&[Value]> {
    let checks = task["checks"].as_array().context("Expected checks.")?;
    ensure!((1..=20).contains(&checks.len()), "Invalid check count.");
    Ok(checks)
}

/// Answers never enter the transformation. A malformed candidate yields no score.
pub fn check(task: &Value, code: &str) -> Result<Vec<bool>> {
    let candidate = compatible(task, code)?;
    cases(task)?
        .iter()
        .map(|case| {
            let args = case["args"]
                .as_array()
                .context("Expected positional inputs.")?;
            let expected = case.get("expect").context("Expected a trusted answer.")?;
            // Compare JSON spellings to distinguish true, 1, 1.0 and signed zero.
            Ok(crate::dump(&candidate.result(args)?) == crate::dump(expected))
        })
        .collect()
}

/// Reduce verified training checks to categories. No input values enter a receipt.
pub fn observation(task: &Value, code: &str, checks: &[bool]) -> Result<Value> {
    compatible(task, code)?;
    let cases = cases(task)?;
    ensure!(cases.len() == checks.len(), "Incomplete checks.");
    let success = checks.iter().all(|&ok| ok);
    let mut signals = BTreeSet::new();
    let mut tactic = "advice";
    for (case, &ok) in cases.iter().zip(checks) {
        if !success && ok {
            continue;
        }
        let args = case["args"]
            .as_array()
            .context("Expected positional inputs.")?;
        for arg in args {
            if let Some(s) = arg.as_str() {
                if pattern!(r"\s\s|[\t\n]").is_match(s) {
                    signals.insert("whitespace-runs");
                }
                if s.to_lowercase() != s.case_fold().collect::<String>() {
                    signals.insert("unicode-case");
                }
            }
            if arg == "" || arg.is_null() || arg.as_array().is_some_and(Vec::is_empty) {
                signals.insert("empty");
            }
            if let Some(n) = arg.as_f64() {
                if n < 0.0 {
                    signals.insert("negative");
                } else if n == 0.0 {
                    signals.insert("zero");
                }
            }
        }
        if let [a, b] = args.as_slice() {
            let equal = a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| x == y);
            if let Some(expected) = case["expect"].as_bool().filter(|_| equal) {
                signals.insert("equality");
                tactic = if expected { "inclusive" } else { "exclusive" };
            }
        }
    }
    let source = task["source"].as_str().context(UNSUPPORTED)?;
    if source.contains(".replace(")
        && (signals.contains("whitespace-runs")
            || (success && code.contains(".split()") && code.contains(".join(")))
    {
        tactic = "whitespace";
    } else if signals.contains("unicode-case")
        || (success && code.contains(".casefold()") && source.contains(".lower()"))
    {
        tactic = "casefold";
    }
    Ok(
        json!({"basis":if success { "verified-success" } else { "failed-checks" },
        "signals":signals,"suggested":tactic}),
    )
}
