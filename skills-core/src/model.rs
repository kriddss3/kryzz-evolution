use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use crate::{sources::SourceStatus, Result};

pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn slug(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && !s.contains("..")
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn version(s: &str) -> Result<[u32; 3]> {
    let err = "Use a three-part numeric version such as 1.2.0.";
    let mut parts = s.split('.');
    let mut values = [0; 3];
    for n in &mut values {
        let p = parts.next().ok_or(err)?;
        *n = p.parse().map_err(|_| err)?;
        if n.to_string() != p {
            return Err(err.into());
        }
    }
    if parts.next().is_some() {
        return Err(err.into());
    }
    Ok(values)
}

pub(crate) fn newer(a: &Skill, b: &Skill) -> Result<bool> {
    Ok(version(&a.version)? > version(&b.version)?)
}

pub(crate) fn safe_text(s: &str, max: usize, multiline: bool) -> bool {
    !s.trim().is_empty() && s.len()<=max && !s.chars().any(|c|
        (c.is_control() && !(multiline && c=='\n')) || matches!(c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}'))
}

// A conservative usability check, not a sandbox or a promise of DLP.
// Documents never become prompts, commands, paths, plug-ins or environment variables.
fn sensitive(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [
        "private key-----",
        "bearer ",
        "github_pat_",
        "ghp_",
        "sk-proj-",
        "sk-ant-",
        "xoxb-",
        "password=",
        "password:",
        "api_key",
        "api-key:",
        "access_token",
        "secret_key",
        "authorization:",
        "akia",
        "gsk_",
        "hf_",
    ]
    .iter()
    .any(|v| lower.contains(v))
        || lower.split_whitespace().any(|t| {
            (t.starts_with("sk-") && t.len() > 10)
                || t.len() > 48
                    && t.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+/=-_".contains(&b))
        })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub version: String,
    pub license: String,
    pub source: String,
    pub pin: String,
    pub path: String,
    pub upstream_sha256: String,
}
impl Skill {
    pub fn sha256(&self) -> String {
        hash(serde_json::to_vec(self).expect("strings"))
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if !slug(&self.id)
            || !safe_text(&self.title, 88, false)
            || !safe_text(&self.summary, 200, false)
            || !safe_text(&self.body, 4096, true)
            || !safe_text(&self.license, 60, false)
            || !safe_text(&self.source, 96, false)
            || !safe_text(&self.pin, 96, false)
            || (!self.path.is_empty() && !safe_text(&self.path, 256, false))
        {
            return Err(
                "Invalid or oversized document. Use a short ID, title, summary and plain text."
                    .into(),
            );
        }
        version(&self.version)?;
        if !self.upstream_sha256.is_empty() && !valid_hash(&self.upstream_sha256) {
            return Err("Malformed source digest.".into());
        }
        Ok(())
    }
}

pub(crate) fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub version: String,
    pub license: String,
    pub body: String,
}
impl Draft {
    pub fn template() -> Self {
        Self{id:"example-review".into(),title:"Example review".into(),
             summary:"Replace this example with a narrow, testable purpose.".into(),
             version:"1.0.0".into(),license:"Unspecified".into(),
             body:"Use when ...\n1. State the input and boundaries.\n2. Record the evidence.\n3. Try one passing and one failing example.\nStop if the evidence is missing.".into()}
    }
    pub fn parse(bytes: &[u8], markdown: bool) -> Result<Self> {
        if bytes.len() > 12_288 {
            return Err("Keep an import under 12 KiB.".into());
        }
        if !markdown {
            return serde_json::from_slice(bytes).map_err(|_|"Use a plain skill JSON with only id, title, summary, version, license and body.".into());
        }
        // Deliberately not general YAML. No tags, includes, anchors, hooks,
        // tools, links to scripts, nested metadata or executable dependencies.
        let md = std::str::from_utf8(bytes)
            .map_err(|_| "Use UTF-8.")?
            .replace("\r\n", "\n");
        let (header, body) = md
            .strip_prefix("---\n")
            .and_then(|m| m.split_once("\n---\n"))
            .ok_or("Expected a simple SKILL.md front matter block.")?;
        let mut fields = BTreeMap::new();
        for line in header.lines() {
            let (k, v) = line
                .split_once(':')
                .ok_or("Use one plain value per header field.")?;
            if !matches!(k, "name" | "title" | "description" | "version" | "license")
                || fields
                    .insert(k, v.trim().trim_matches(['\'', '"']).to_owned())
                    .is_some()
            {
                return Err("Unsupported or duplicate metadata. Import prose only.".into());
            }
        }
        let id = fields.remove("name").ok_or("A skill name is required.")?;
        Ok(Self {
            title: fields
                .remove("title")
                .unwrap_or_else(|| id.replace('-', " ")),
            id,
            summary: fields
                .remove("description")
                .ok_or("A description is required.")?,
            license: fields
                .remove("license")
                .unwrap_or_else(|| "Unspecified".into()),
            version: fields.remove("version").unwrap_or_else(|| "1.0.0".into()),
            body: body.trim().into(),
        })
    }
    pub fn document(self) -> Result<Skill> {
        let pin = hash(serde_json::to_vec(&self).expect("strings"));
        let d = Skill {
            id: self.id,
            title: self.title,
            summary: self.summary,
            body: self.body,
            version: self.version,
            license: self.license,
            source: "Local import".into(),
            pin,
            path: String::new(),
            upstream_sha256: String::new(),
        };
        d.validate()?;
        let input = format!(
            "{} {} {} {} {}",
            d.id, d.title, d.license, d.summary, d.body
        );
        if sensitive(&input) {
            return Err("Possible credential. Remove sensitive strings before importing.".into());
        }
        Ok(d)
    }
}

#[derive(Deserialize)]
pub struct Catalog {
    pub builtins: Vec<Skill>,
    pub mit_licenses: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    pub current: Option<Skill>,
    pub previous: Option<Skill>,
    pub pending: Option<Skill>,
    pub enabled: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Journal {
    pub records: BTreeMap<String, Entry>,
    pub online: bool,
    pub checked: u64,
    pub sources: BTreeMap<String, SourceStatus>,
    pub last_scan: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Record {
    pub key: String,
    pub scope: String,
    pub document: Skill,
    pub sha256: String,
    pub state: String,
    pub enabled: bool,
    pub locked: bool,
    pub previous: Option<Skill>,
    pub pending: Option<Skill>,
    pub approval: Option<String>,
}
impl Record {
    /// A deterministic summary for human review. Always show the proposed
    /// document as well. A count alone cannot establish what the text says.
    pub fn review_summary(&self) -> Option<String> {
        let next = self.pending.as_ref()?;
        let old = &self.document;
        if self.state == "Review install" {
            return Some(format!(
                "New document   /   v{}   /   {} lines",
                next.version,
                next.body.lines().count()
            ));
        }
        let mut changed = Vec::new();
        for (name, diff) in [
            ("title", old.title != next.title),
            ("summary", old.summary != next.summary),
            ("license", old.license != next.license),
            (
                "source",
                old.source != next.source
                    || old.path != next.path
                    || old.upstream_sha256 != next.upstream_sha256,
            ),
            ("pin", old.pin != next.pin),
            ("text", old.body != next.body),
        ] {
            if diff {
                changed.push(name);
            }
        }
        if changed.is_empty() {
            changed.push("version only");
        }
        Some(format!(
            "v{} → v{}   /   Changed {}   /   {} → {} lines",
            old.version,
            next.version,
            changed.join(", "),
            old.body.lines().count(),
            next.body.lines().count()
        ))
    }

    pub(crate) fn from_entry(key: &str, entry: &Entry) -> Result<Self> {
        let d = entry
            .current
            .as_ref()
            .or(entry.pending.as_ref())
            .ok_or("Empty registry record.")?;
        let change = entry.pending.as_ref().map(|proposed| {
            // Bind approval to both sides, including the activation and pin at review time.
            hash(
                serde_json::to_vec(&(
                    "kryzz.review/v1",
                    key,
                    &entry.current,
                    entry.enabled,
                    entry.locked,
                    proposed,
                ))
                .expect("strings"),
            )
        });
        Ok(Self {
            key: key.to_string(),
            scope: key.split('/').next().unwrap().into(),
            document: d.clone(),
            sha256: d.sha256(),
            state: if entry.current.is_none() {
                "Review install"
            } else if entry.pending.is_some() {
                "Review update"
            } else if entry.enabled {
                "Enabled"
            } else {
                "Disabled"
            }
            .into(),
            enabled: entry.enabled,
            locked: entry.locked,
            previous: entry.previous.clone(),
            pending: entry.pending.clone(),
            approval: change,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub schema: &'static str,
    pub items: Vec<Record>,
    pub online: bool,
    pub checked: u64,
    pub last_scan: u64,
    pub sources: BTreeMap<String, SourceStatus>,
    pub batch: Option<String>,
    pub message: String,
    pub learned_note: String,
}

impl Snapshot {
    pub fn find(&self, key: &str) -> Result<&Record> {
        self.items
            .iter()
            .find(|r| r.key == key)
            .ok_or_else(|| "Unknown skill. Use an exact namespaced ID.".into())
    }
    pub fn updates(&self) -> impl Iterator<Item = &Record> {
        self.items.iter().filter(|r| r.state == "Review update")
    }
    pub fn selected(&self, scope: &str, query: &str) -> impl Iterator<Item = &Record> {
        let scope = scope.to_owned();
        let q = query.to_lowercase();
        self.items.iter().filter(move |row| {
            (scope == "all" || row.scope == scope)
                && (q.is_empty()
                    || [
                        &row.key,
                        &row.document.title,
                        &row.document.summary,
                        &row.document.source,
                        &row.document.license,
                        &row.document.body,
                    ]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&q)))
        })
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    List,
    Check,
    Network(bool),
    Stage(std::path::PathBuf),
    Compose(Draft),
    Approve(String),
    Set {
        key: String,
        change: Change,
        expect: String,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Enable,
    Disable,
    Pin,
    Unpin,
    Rollback,
    Dismiss,
    Remove,
}
