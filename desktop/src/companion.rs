//! The only supported companion calls in this release. All go through the
//! verified Rust CLI. No code path passes credentials or permits a live call.
use crate::{
    job::Session,
    owner::{self, Res},
    runtime::valid_digest,
};
use serde_json::Value;
use std::path::PathBuf;
pub const ENGINE: &str = "3828f7fca0df840babdd94fdb1bf87a33202f660c1ecd8156ecff1c04625e9ba";
pub const WORKER: &str = "06fd677641797354ef724adadf256a4917c7cab38f7f102ae9d58800c40ce5b5";
const INVALID: &str = "The companion did not return a verified offline result.";
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub executable: PathBuf,
    pub image: String,
}
impl Diagnostic {
    pub fn inspect(self, s: &Session) -> Res<Vec<String>> {
        if !crate::paired::discover(&s.scope.engine.binding, &s.scope.storage)?.companion {
            return Err("Companion checks require a supported Linux installation.".into());
        }
        let exe = self.executable.to_str().ok_or(INVALID)?;
        crate::runtime::verify_file(&self.executable, ENGINE, true)?;
        let catalog = s.simple(&["native", "catalog", "--executable", exe])?;
        let ids: Vec<_> = catalog["build"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect();
        if catalog["schema"] != "kryzz.native-catalog/v1"
            || catalog["automatic_fallback"] != false
            || catalog["account"] != "direct_api_only"
            || ids != ["deepseek", "openai", "groq"]
        {
            return Err(INVALID.into());
        }
        let mut result = vec![
            "Companion 0.4.0   /   Direct API catalog".to_string(),
            ids.join("   /   "),
        ];
        if self.image.is_empty() {
            let (_, bytes) = s.invoke(
                &["native", "replay", "--events", "--executable", exe],
                || false,
            )?;
            let lines = std::str::from_utf8(&bytes)
                .map_err(|_| INVALID)?
                .lines()
                .map(owner::parse)
                .collect::<Res<Vec<Value>>>()?;
            result.extend(replay(&lines)?);
        } else {
            if !self.image.strip_prefix("sha256:").is_some_and(valid_digest) {
                return Err("Choose an immutable local builder image ID.".into());
            }
            let probe = s.simple(&[
                "native",
                "probe",
                "--image",
                &self.image,
                "--worker-sha256",
                WORKER,
                "--executable",
                exe,
            ])?;
            if probe["schema"] != "kryzz.native-probe/v1"
                || probe["image"] != self.image
                || probe["worker"] != WORKER
                || !probe["live_supported"].is_boolean()
            {
                return Err(INVALID.into());
            }
            result.push(format!(
                "{}   /   Sandbox live support = {}",
                probe["cli"].as_str().ok_or(INVALID)?,
                probe["live_supported"]
            ));
        }
        result.push("Core live coding unavailable   /   Zero calls".into());
        Ok(result)
    }
}
fn replay(rows: &[Value]) -> Res<Vec<String>> {
    let (final_row, events) = rows.split_last().ok_or(INVALID)?;
    let feed = &final_row["feed"];
    if events.len() != 7
        || final_row["schema"] != "kryzz.native-replay/v1"
        || final_row["engine_sha256"] != ENGINE
        || final_row["fixture"] != true
        || final_row["status"] != "simulated_protocol"
        || final_row["approved"] != false
        || final_row["calls"] != 0
        || feed["fixture"] != true
        || feed["cursor"] != events.len()
        || feed["events"]
            .as_array()
            .is_none_or(|v| v.len() != events.len())
    {
        return Err(INVALID.into());
    }
    let mut kinds = vec![];
    for (i, row) in events.iter().enumerate() {
        if row["schema"] != "kryzz.events/v1"
            || row["cursor"] != i + 1
            || row["fixture"] != true
            || row["attempts"] != 0
            || row["call_cap"] != 0
            || row["routes"] != feed["routes"]
            || row["cycle"] != feed["cycle"]
            || row["events"].as_array().is_none_or(|v| v.len() != 1)
            || row["events"][0] != feed["events"][i]
            || row["events"][0]["seq"] != i + 1
        {
            return Err(INVALID.into());
        }
        kinds.push(row["events"][0]["kind"].as_str().ok_or(INVALID)?);
    }
    if kinds
        != [
            "stage", "request", "response", "tool", "request", "response", "stage",
        ]
    {
        return Err(INVALID.into());
    }
    Ok(vec![
        "Offline fixture   /   7 reconciled events".into(),
        kinds.join(" > "),
    ])
}
