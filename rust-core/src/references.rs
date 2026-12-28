//! Offline audit of inert v0.3 JSONL references. A matching whole-file pin
//! permits inspection. Only independently valid rows become candidates.
use crate::{clean, parse, read, sha, slug, tags, Project};
use anyhow::{anyhow, bail, ensure, Context, Result};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::HashMap, path::Path, sync::LazyLock};

const BOM: &[u8] = b"\xef\xbb\xbf";
const MISSING: [&str; 9] = [
    "unknown",
    "tbd",
    "todo",
    "none",
    "n/a",
    "pending",
    "unreviewed",
    "unverified",
    "placeholder",
];

fn checksum(text: &str) -> Result<()> {
    ensure!(
        text.len() == 64
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Expected lowercase SHA-256."
    );
    Ok(())
}

fn exact(obj: &Value, names: &[&str]) -> Result<()> {
    ensure!(
        obj.as_object()
            .is_some_and(|m| m.len() == names.len() && names.iter().all(|k| m.contains_key(*k))),
        "Unexpected or missing fields."
    );
    Ok(())
}

fn prose(value: &Value, limit: usize) -> Result<&str> {
    let text = value.as_str().context("Invalid text length.")?;
    clean(text, limit, true)?;
    Ok(text)
}

fn source(s: &Value) -> Result<()> {
    match s["license"].as_str() {
        Some("LicenseRef-Original") => {
            exact(s, &["license", "original"])?;
            let original = prose(&s["original"], 220)?;
            ensure!(
                !MISSING.contains(&original.trim().to_lowercase().as_str()),
                "Unknown original provenance."
            );
        }
        Some(
            "MIT" | "Apache-2.0" | "BSD-2-Clause" | "BSD-3-Clause" | "CC0-1.0" | "CC-BY-4.0"
            | "ISC",
        ) => {
            exact(s, &["license", "url"])?;
            let url = s["url"].as_str().context("Invalid text length.")?;
            clean(url, 340, false)?;
            // Match the reference's intentionally narrow URL grammar. No
            // fetching, account lookup, URL decoding or host resolution.
            let path = url.strip_prefix("https://").context("Unsafe source URL.")?;
            ensure!(
                path.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"./_~%+-".contains(&b))
                    && path.split('/').next().is_some_and(|h| h.contains('.')),
                "Unsafe source URL."
            );
        }
        _ => bail!("Unrecognized license."),
    }
    Ok(())
}

fn audit(validation: &Value) -> Result<()> {
    static VAGUE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(?:unknown|pending|todo|unverified)\b").unwrap());
    exact(
        validation,
        &["state", "reviewer", "license_verified", "evidence"],
    )?;
    ensure!(
        validation["state"] == "reviewed" && validation["license_verified"] == true,
        "Audit incomplete."
    );
    let reviewer = validation["reviewer"]
        .as_str()
        .context("Invalid text length.")?;
    slug(reviewer)?;
    ensure!(!MISSING.contains(&reviewer), "Unknown reviewer.");
    let evidence = &validation["evidence"];
    exact(evidence, &["license", "validation"])?;
    for key in ["license", "validation"] {
        let detail = prose(&evidence[key], 360)?;
        ensure!(
            detail.trim().chars().count() >= 12 && !VAGUE.is_match(detail),
            "Insufficient audit evidence."
        );
    }
    Ok(())
}

/// Recheck record fields before using a candidate from the project ledger.
pub fn record(entry: &Value) -> Result<&str> {
    exact(
        entry,
        &[
            "id",
            "title",
            "tags",
            "applicability",
            "content",
            "content_hash",
            "source",
            "validation",
            "reference_only",
        ],
    )?;
    let id = entry["id"].as_str().context("Invalid text length.")?;
    slug(id)?;
    for key in ["title", "applicability", "content"] {
        let s = entry[key].as_str().context("Incomplete reference.")?;
        ensure!(
            !MISSING.contains(&s.trim().to_lowercase().as_str()),
            "Incomplete reference."
        );
    }
    prose(&entry["title"], 100)?;
    tags(&entry["tags"])?;
    prose(&entry["applicability"], 240)?;
    let body = prose(&entry["content"], 900)?;
    let expected = entry["content_hash"]
        .as_str()
        .context("Expected lowercase SHA-256.")?;
    checksum(expected)?;
    ensure!(sha(body) == expected, "Content hash mismatch.");
    ensure!(
        entry["reference_only"] == true,
        "Only reference-only records allowed."
    );
    source(&entry["source"])?;
    audit(&entry["validation"])?;
    Ok(id)
}

// Preserve the exact file and line bytes for hashing, including non-UTF-8 records.
// A single leading UTF-8 BOM belongs to the file, not the first row.
fn lines(raw: &[u8]) -> Result<Vec<&[u8]>> {
    let mut rest = raw.strip_prefix(BOM).unwrap_or(raw);
    let mut rows = Vec::new();
    while !rest.is_empty() {
        ensure!(rows.len() < 1000, "Expected 1 to 1000 JSONL records.");
        let len = rest
            .iter()
            .position(|b| matches!(b, b'\r' | b'\n'))
            .unwrap_or(rest.len());
        rows.push(&rest[..len]);
        rest = &rest[len..];
        rest = rest.strip_prefix(b"\r").unwrap_or(rest);
        rest = rest.strip_prefix(b"\n").unwrap_or(rest);
    }
    ensure!(!rows.is_empty(), "Expected 1 to 1000 JSONL records.");
    Ok(rows)
}

fn parse_row(bytes: &[u8]) -> Result<Value> {
    ensure!(bytes.len() <= 8192, "Record too large.");
    ensure!(std::str::from_utf8(bytes).is_ok(), "Invalid record.");
    ensure!(!bytes.starts_with(BOM), "Invalid JSON.");
    // Never interpolate the offending input or a parser diagnostic into the ledger.
    parse(bytes).map_err(|err| {
        if err.root_cause().to_string().starts_with("duplicate key") {
            anyhow!("Duplicate JSON key.")
        } else {
            anyhow!("Invalid JSON.")
        }
    })
}

pub fn ingest(project: &mut Project, file: &Path, pin: Option<&str>) -> Result<Value> {
    project.check()?;
    let raw = read(file, 4_000_000)?;
    let manifest = sha(&raw);
    if let Some(pin) = pin {
        checksum(pin)?;
    }
    let trusted = pin == Some(&manifest);
    let rows = lines(&raw)?;
    let mut counts = HashMap::new();
    if trusted {
        // Count IDs even on rows that fail subsequent review. Never accept
        // the first occurrence of a duplicate just because it arrived first.
        for row in &rows {
            if let Ok(entry) = parse_row(row) {
                if let Some(id) = entry["id"].as_str() {
                    *counts.entry(id.to_owned()).or_insert(0usize) += 1;
                }
            }
        }
    }
    let mut candidates = Vec::new();
    let mut quarantined = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let hash = sha(row);
        let check = || -> Result<(String, Value)> {
            ensure!(trusted, "Missing or mismatched independent audit pin.");
            let entry = parse_row(row)?;
            let id = record(&entry)?;
            ensure!(counts.get(id) == Some(&1), "Duplicate seed id.");
            let previous = &project.data["seeds"][id];
            ensure!(
                previous.is_null() || previous["line_hash"] == hash,
                "Conflicting seed id."
            );
            Ok((id.to_owned(), entry))
        };
        match check() {
            Ok((id, entry)) => {
                project.data["seeds"][&id] = json!({
                    "entry":entry, "line_hash":hash, "manifest":manifest, "state":"reference-candidate"
                });
                candidates.push(id);
                project.data["quarantine"]
                    .as_object_mut()
                    .context("Invalid quarantine.")?
                    .remove(&hash);
            }
            Err(error) => {
                let issue = json!({"line":index+1, "reason":error.to_string(), "sha256":hash});
                project.data["quarantine"][&hash] = issue.clone();
                quarantined.push(issue);
            }
        }
    }
    project.save("seed-audit", &manifest)?;
    Ok(
        json!({"sha256":manifest,"pinned":trusted,"candidates":candidates,"quarantined":quarantined}),
    )
}
