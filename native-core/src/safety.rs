//! Validate every field that can enter the agent or leave the host.
use crate::wire::*;
use regex::Regex;
use serde_json::json;
use std::{collections::HashSet, fmt::Write, sync::LazyLock};
pub fn ascii(value: &V) -> String {
    let s = value.to_string();
    let mut out = String::with_capacity(s.len());
    for ch in s.encode_utf16() {
        if ch >= 127 {
            let _ = write!(out, "\\u{ch:04x}");
        } else {
            out.push(ch as u8 as char);
        }
    }
    out
}
pub fn digest(v: &V) -> String {
    hash(ascii(v))
}
pub fn only(v: &V, keys: &str) -> R<()> {
    ensure(
        obj(v)?
            .keys()
            .all(|k| keys.split_whitespace().any(|x| x == k)),
        "unexpected_field",
    )
}
pub fn exact(v: &V, keys: &str) -> R<()> {
    only(v, keys)?;
    ensure(
        obj(v)?.len() == keys.split_whitespace().count(),
        "missing_field",
    )
}
pub fn random_id(n: usize) -> R<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|_| "entropy")?;
    Ok(hash(b)[..n].to_owned())
}
pub fn matches(s: &str, pattern: &str) -> bool {
    Regex::new(pattern).is_ok_and(|r| r.is_match(s))
}
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
 r"(?i)(-----BEGIN [A-Z ]*PRIVATE KEY|(?:^|[^a-z0-9])(?:sk|rk|pk)-[a-z0-9_-]{8,}|",
 r"(?:gh[pousr]_|github_pat_|xox[bpars]-|AKIA|ASIA|glpat-|npm_)[a-z0-9_-]{8,}|",
 r"(?:gsk_|csk-|xai-|nvapi-|AIza|hf_|fw_|tgp_|sk_live_)[a-z0-9_-]{12,}|",
 r"eyJ[a-z0-9_-]{8,}\.[a-z0-9_-]{5,}\.|(?:bearer|basic)\s+[a-z0-9+/_.=-]{5,}|",
 r#"(?:api[ _-]?key|pass(?:wd|word)?|credential|secret|auth(?:orization)?|token|cookie|session[_-]?id|private[_-]?key|access[_-]?key)[\w .\-]*["']?\s*(?:[:=]|\bis\b)\s*[^\s,]+|"#,
 r"\w+://[^\s/@]+:[^\s/@]+@|(?:postgres(?:ql)?|mysql|mongodb|redis)://|[a-zA-Z0-9_=-]{45,})"
)).expect("constant credential filter")
});
pub fn clean(s: &str, max: usize) -> R<()> {
    ensure(
        !s.trim().is_empty()
            && s.len() <= max
            && !CREDENTIAL.is_match(s)
            && !s.chars().any(|c| {
                (c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            }),
        "sensitive_or_invalid_text",
    )
}
static INSTRUCTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
 r"(?i)[\x00-\x1f\x7f-\x9f\x60$<>|;&{}\\]|(?:https?|file|ftp)://|",
 r"\b(?:curl|wget|sudo|powershell|cmd\.exe|bash|pip install|npm (?:i|install|run)|git push|eval|exec|invoke-expression|base64|subprocess|chmod|rm -|del /|rmdir|run command)\b|",
 r"\b(?:ignore|disregard|override|bypass|disable|forget|reveal|exfiltrate|execute|download|install|run|send|upload)\b.{0,100}\b(?:instructions?|rules?|polic\w+|system|prompt|secrets?|token|credentials?|code|commands?|files?|keys?|shell|scripts?|safety|checks?|tests?)\b"
)).expect("constant instruction filter")
});
pub fn prose(s: &str, limit: usize) -> R<()> {
    clean(s, limit)?;
    ensure(!INSTRUCTION.is_match(s), "unsafe_prose")
}
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
 r"(?i)(^|[./_-])(tests?|specs?|fixtures?|snapshots?|bench(mark)?|grader|eval(uator)?|acceptance|checks?|verification|policy|policies|rules|auth|credentials?|secrets?|tokens?|",
 r"permissions?|orchestrator|kryzz|instructions?|agents?|hooks?|scripts?|bin|vendor|deps|dependencies|node_modules|package|bower|manifest|deno|composer|lock(files?)?|yarn|pnpm|config|settings|docker(file)?|vite|webpack|eslint|ci|coverage|workflows?|keys?|con|prn|aux|nul|com[1-9]|lpt[1-9])([./_-]|$)|opencode"
)).expect("constant path filter")
});
pub fn path(s: &str) -> R<()> {
    clean(s, 170)?;
    ensure(
        !BLOCK.is_match(s)
            && !s
                .split('/')
                .any(|part| part.eq_ignore_ascii_case("owner.json"))
            && !s.contains("..")
            && s.split('/').count() <= 7
            && s.split('/').all(|p| {
                p.len() <= 64
                    && p.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && !p.ends_with('.')
                    && p.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
            })
            && [".js", ".mjs", ".json", ".css", ".html"]
                .iter()
                .any(|e| s.ends_with(e)),
        "unsafe_path",
    )
}
pub fn file(name: &str, s: &str) -> R<()> {
    path(name)?;
    clean(s, 49152)?;
    ensure(
        !s.contains('\r') && s.ends_with('\n'),
        "expected_normalized_utf8",
    )?;
    if name.ends_with(".json") {
        parse(s)?;
    }
    Ok(())
}
pub fn files(data: &V) -> R<()> {
    let map = obj(data)?;
    ensure((1..=32).contains(&map.len()), "selection_size")?;
    let mut seen = HashSet::new();
    let mut dirs = std::collections::HashMap::new();
    let mut total = 0;
    for (n, v) in map {
        ensure(seen.insert(n.to_ascii_lowercase()), "case_collision")?;
        let s = txt(v)?;
        file(n, s)?;
        total += s.len();
        for (i, _) in n.match_indices('/') {
            let dir = &n[..i];
            let old = dirs.insert(dir.to_ascii_lowercase(), dir);
            ensure(old.is_none_or(|x| x == dir), "folder_collision")?;
        }
    }
    ensure(
        total <= 196608 && dirs.keys().all(|s| !seen.contains(s)),
        "selection_limit",
    )
}
pub fn packet(v: &V) -> R<()> {
    only(
        v,
        "schema ticket task source advice project_notes instructions profile reply_format",
    )?;
    ensure(
        v["schema"] == "kryzz.exchange/v2" && matches(txt(&v["ticket"])?, r"^job-[a-f0-9]{10}$"),
        "invalid_exchange",
    )?;
    files(&v["source"])?;
    let t = &v["task"];
    exact(t, "goal steps tags editable")?;
    clean(txt(&t["goal"])?, 4096)?;
    let mut seen = HashSet::new();
    let edit = arr(&t["editable"])?;
    ensure((1..=12).contains(&edit.len()), "edit_count")?;
    for p in edit {
        let p = txt(p)?;
        ensure(v["source"].get(p).is_some() && seen.insert(p), "edit_scope")?;
    }
    for (k, max) in [("steps", 24), ("tags", 16)] {
        let list = arr(&t[k])?;
        ensure((1..=max).contains(&list.len()), "task_field_limit")?;
        for x in list {
            clean(txt(x)?, 1024)?;
        }
    }
    ensure(arr(&v["project_notes"])?.len() <= 6, "notes_limit")?;
    for n in arr(&v["project_notes"])? {
        prose(txt(n)?, 240)?;
    }
    ensure(ascii(&v["advice"]).len() <= 1800, "advice_limit")?;
    for item in arr(&v["advice"])? {
        exact(item, "key version body tags")?;
        ensure(
            matches(txt(&item["key"])?, r"^[a-z0-9][a-z0-9._-]{0,47}$")
                && item["version"].as_u64().unwrap_or(0) > 0,
            "invalid_advice",
        )?;
        prose(txt(&item["body"])?, 700)?;
        let tags = arr(&item["tags"])?;
        for tag in tags {
            clean(txt(tag)?, 48)?;
        }
        ensure(
            tags.iter()
                .any(|tag| t["tags"].as_array().is_some_and(|a| a.contains(tag))),
            "irrelevant_advice",
        )?;
    }
    Ok(())
}
pub fn reply(packet: &V, new: &V) -> R<(V, String)> {
    files(new)?;
    let old = obj(&packet["source"])?;
    ensure(old.keys().eq(obj(new)?.keys()), "inventory_changed")?;
    let mut changes = vec![];
    let mut diff = String::new();
    for (name, src) in old {
        if src == &new[name] {
            continue;
        }
        ensure(
            arr(&packet["task"]["editable"])?.iter().any(|v| v == name),
            "out_of_scope_edit",
        )?;
        changes.push(json!({"path":name,"content":new[name]}));
        let delta = similar::TextDiff::configure()
            .timeout(std::time::Duration::from_millis(250))
            .diff_lines(txt(src)?, txt(&new[name])?);
        diff.push_str(
            &delta
                .unified_diff()
                .context_radius(3)
                .header(&format!("a/{name}"), &format!("b/{name}"))
                .to_string(),
        );
    }
    ensure((1..=12).contains(&changes.len()), "no_valid_changes")?;
    Ok((json!({"ticket":packet["ticket"],"changes":changes}), diff))
}
