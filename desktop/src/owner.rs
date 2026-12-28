//! Local preflight for an owner-selected, trusted web app folder.
//! No implicit file discovery on freeze. The CLI owns grading and approval.
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    fs::{self, File, Metadata, OpenOptions},
    io::Read,
    path::{Component, Path},
};

pub type Res<T> = Result<T, String>;

const FILE_BYTES: usize = 48 * 1024;
const TOTAL_BYTES: usize = 192 * 1024;
const OWNER_BYTES: usize = 65_536;
const TEXT_BYTES: usize = 2 * 1024 * 1024;
const PATH: &str = "Choose a direct local path without links or parent traversal.";
const IO: &str = "Could not open this local file or folder. Check its permissions.";
const CHANGED: &str = "The selected file changed. Reload it and review the selection.";
const SCOPE: &str =
    "Select an unprotected .js, .mjs, .css, .html or .json path inside the source folder.";
const INVALID: &str = "Use a complete kryzz.app/v2 owner object with only the documented fields.";
const SENSITIVE: &str = "Possible credential in the selected data. Remove it before continuing.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

fn device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_lowercase();
    matches!(
        stem.as_str(),
        "con" | "conin$" | "conout$" | "prn" | "nul" | "aux"
    ) || ((stem.starts_with("com") || stem.starts_with("lpt"))
        && stem.chars().count() == 4
        && (cfg!(windows)
            || stem.ends_with(['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'])))
}

fn redirected(m: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    m.is_symlink()
}

pub(crate) fn controls(s: &str) -> bool {
    s.chars().any(|c| (c.is_control() && !matches!(c, '\n' | '\r' | '\t')) ||
        matches!(c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2060}'..='\u{206f}'))
}

fn local(path: &Path) -> Res<Metadata> {
    let raw = path.to_str().ok_or(PATH)?;
    if path
        .components()
        .any(|s| s.as_os_str().eq_ignore_ascii_case(".kryzz-evolution"))
    {
        return Err(
            "Keep legacy state separate. Select an ordinary source or export folder.".into(),
        );
    }
    if !path.is_absolute() || raw.starts_with("//") || raw.starts_with(r"\\") {
        return Err(PATH.into());
    }
    let mut prefix = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir | Component::CurDir => return Err(PATH.into()),
            Component::Normal(s) => {
                let name = s.to_str().ok_or(PATH)?;
                if name.contains([':', '\\'])
                    || name.ends_with([' ', '.'])
                    || name.chars().any(char::is_control)
                    || controls(name)
                    || device(name)
                {
                    return Err(PATH.into());
                }
            }
            #[cfg(windows)]
            Component::Prefix(p) => {
                if !matches!(p.kind(), std::path::Prefix::Disk(_)) {
                    return Err(PATH.into());
                }
                prefix.push(part);
                continue;
            }
            _ => {}
        }
        prefix.push(part);
        // Check each ancestor before asking the OS to descend into it.
        let info = prefix.symlink_metadata().map_err(|_| IO)?;
        if redirected(&info) || (prefix != path && !info.is_dir()) {
            return Err(PATH.into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let mode = info.mode();
            let sticky_ancestor = prefix != path && info.is_dir() && mode & 0o1000 != 0;
            if mode & 0o022 != 0 && !sticky_ancestor {
                return Err("Use a trusted location without group or public write access.".into());
            }
        }
        if prefix == path {
            return Ok(info);
        }
    }
    Err(PATH.into())
}

pub fn directory(path: &Path) -> Res<()> {
    if !local(path)?.is_dir() {
        return Err("Choose a local directory.".into());
    }
    Ok(())
}

fn handle(path: &Path) -> Res<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT, with read sharing only.
        options.custom_flags(0x0020_0000).share_mode(1);
    }
    options.open(path).map_err(|_| IO.into())
}

fn regular(path: &Path, file: &File, before: &Metadata) -> Res<()> {
    let info = file.metadata().map_err(|_| IO)?;
    if !info.is_file()
        || redirected(&info)
        || before.len() != info.len()
        || before.modified().ok() != info.modified().ok()
    {
        return Err(CHANGED.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = path; // Windows also checks the file identity via a second handle.
        if before.nlink() != 1
            || info.nlink() != 1
            || info.dev() != before.dev()
            || info.ino() != before.ino()
        {
            return Err(PATH.into());
        }
    }
    #[cfg(windows)]
    {
        use winapi_util::file::information;
        let a = information(file).map_err(|_| IO)?;
        let b = information(&handle(path)?).map_err(|_| IO)?;
        if a.number_of_links() != 1
            || b.number_of_links() != 1
            || a.file_index() != b.file_index()
            || a.volume_serial_number() != b.volume_serial_number()
        {
            return Err(PATH.into());
        }
    }
    Ok(())
}

/// Protocol documents may contain credential *names* and usage fields. Keep
/// these bytes internal until the caller has validated their exact structure.
pub(crate) fn metadata(path: &Path, limit: usize) -> Res<Value> {
    parse(&bounded(path, limit)?)
}
pub(crate) fn bounded(path: &Path, limit: usize) -> Res<String> {
    let limit = limit.min(TEXT_BYTES);
    let before = local(path)?;
    if !before.is_file() || before.len() > limit as u64 {
        return Err(format!("Choose a regular file of at most {limit} bytes."));
    }
    let file = handle(path)?;
    regular(path, &file, &before)?;
    let mut text = String::new();
    (&file)
        .take(limit as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Choose readable UTF-8 text.")?;
    regular(path, &file, &local(path)?)?;
    if text.len() as u64 != before.len()
        || text.len() > limit
        || before.modified().ok() != file.metadata().map_err(|_| IO)?.modified().ok()
    {
        return Err(CHANGED.into());
    }
    if controls(&text) {
        return Err("Remove unsafe control characters from the text.".into());
    }
    Ok(text)
}

const BLOCKED: &[&str] = &[
    "test",
    "tests",
    "spec",
    "specs",
    "fixture",
    "fixtures",
    "snapshot",
    "snapshots",
    "bench",
    "benchmark",
    "grader",
    "eval",
    "evaluator",
    "acceptance",
    "check",
    "checks",
    "verification",
    "policy",
    "policies",
    "rules",
    "auth",
    "credential",
    "credentials",
    "secret",
    "secrets",
    "token",
    "tokens",
    "permission",
    "permissions",
    "orchestrator",
    "kryzz",
    "instruction",
    "instructions",
    "agent",
    "agents",
    "hook",
    "hooks",
    "script",
    "scripts",
    "bin",
    "vendor",
    "deps",
    "dependencies",
    "package",
    "bower",
    "manifest",
    "deno",
    "composer",
    "lock",
    "lockfile",
    "lockfiles",
    "yarn",
    "pnpm",
    "config",
    "settings",
    "docker",
    "dockerfile",
    "vite",
    "webpack",
    "eslint",
    "ci",
    "coverage",
    "workflow",
    "workflows",
    "key",
    "keys",
];

fn part(name: &str) -> bool {
    if !(1..=64).contains(&name.len())
        || !name.as_bytes()[0].is_ascii_alphanumeric()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        || name.contains("..")
        || name.ends_with('.')
        || device(name)
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !lower
        .split(['.', '-', '_'])
        .any(|token| BLOCKED.contains(&token))
        && !format!(".{}.", lower.replace(['-', '_'], ".")).contains(".node.modules.")
}

fn relative(name: &str) -> Res<()> {
    if name.len() > 170
        || name.split('/').count() > 7
        || !name.split('/').all(part)
        || !matches!(
            name.rsplit_once('.').map(|(_, ext)| ext),
            Some("js" | "mjs" | "html" | "css" | "json")
        )
    {
        return Err(SCOPE.into());
    }
    clean(name, 170)
}

/// List names only. No recursive traversal or file content reads.
pub fn browse(folder: &Path) -> Res<Vec<Entry>> {
    directory(folder)?;
    let mut result = Vec::new();
    for (index, entry) in fs::read_dir(folder).map_err(|_| IO)?.enumerate() {
        if index >= 4096 {
            return Err("Too many entries. Choose a narrower source folder.".into());
        }
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !part(&name) || clean(&name, 64).is_err() {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        if redirected(&meta) {
            continue;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.mode() & 0o022 != 0 || (meta.is_file() && meta.nlink() != 1) {
                continue;
            }
        }
        if !meta.is_dir()
            && (!meta.is_file() || meta.len() > FILE_BYTES as u64 || relative(&name).is_err())
        {
            continue;
        }
        #[cfg(windows)]
        if meta.is_file()
            && handle(&path)
                .and_then(|f| regular(&path, &f, &meta))
                .is_err()
        {
            continue;
        }
        result.push(Entry {
            name,
            dir: meta.is_dir(),
        });
    }
    result.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.cmp(&b.name)));
    Ok(result)
}

// Preview guard for obvious credentials, including JSON-decoded fields. The
// native checker applies its own policy to the actual snapshot and reply.
pub(crate) fn sensitive(text: &str, strict: bool) -> bool {
    let lower = text.to_ascii_lowercase();
    if (lower.contains("-----begin ") && lower.contains("private key"))
        || [
            "postgres://",
            "postgresql://",
            "mysql://",
            "mongodb://",
            "mongodb+srv://",
            "redis://",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return true;
    }
    for chunk in lower.split_whitespace() {
        if let Some((_, rest)) = chunk.split_once("://") {
            if let Some((auth, _)) = rest.split('/').next().unwrap_or("").split_once('@') {
                if auth.contains(':') {
                    return true;
                }
            }
        }
    }
    let mut prev = "";
    for word in lower.split_whitespace() {
        if matches!(prev, "bearer" | "basic")
            && word
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || b"+/_.=-".contains(b))
                .count()
                >= 5
        {
            return true;
        }
        prev = word
            .rsplit(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or("");
    }
    let dotted = lower.contains('.');
    for token in
        lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-' && c != '=')
    {
        if token.len() < 11 {
            continue;
        }
        let report_hash =
            !strict && token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
        if !report_hash && token.len() >= 45 {
            return true;
        }
        if token.starts_with("eyj") && dotted {
            return true;
        }
        for (prefix, len) in [
            ("sk-", 8),
            ("rk-", 8),
            ("pk-", 8),
            ("github_pat_", 8),
            ("ghp_", 8),
            ("gho_", 8),
            ("ghu_", 8),
            ("ghs_", 8),
            ("ghr_", 8),
            ("xoxb-", 8),
            ("xoxp-", 8),
            ("xoxa-", 8),
            ("xoxr-", 8),
            ("xoxs-", 8),
            ("akia", 8),
            ("asia", 8),
            ("gsk_", 12),
            ("csk-", 12),
            ("xai-", 12),
            ("nvapi-", 12),
            ("aiza", 12),
            ("hf_", 12),
            ("fw_", 12),
            ("tgp_", 12),
            ("sk_live_", 12),
            ("glpat-", 12),
            ("npm_", 20),
        ] {
            let needs_boundary = matches!(
                prefix,
                "sk-"
                    | "rk-"
                    | "pk-"
                    | "gsk_"
                    | "csk-"
                    | "xai-"
                    | "nvapi-"
                    | "aiza"
                    | "hf_"
                    | "fw_"
                    | "tgp_"
                    | "sk_live_"
            );
            if token.match_indices(prefix).any(|(i, _)| {
                (!needs_boundary || i == 0 || !token.as_bytes()[i - 1].is_ascii_alphanumeric())
                    && token.len() >= i + prefix.len() + len
            }) {
                return true;
            }
        }
    }
    // Limit each backward scan so hostile punctuation cannot induce a quadratic walk.
    for (i, _) in lower
        .match_indices(['=', ':'])
        .chain(lower.match_indices(" is "))
    {
        let left = lower[..i]
            .trim_end_matches(|c: char| c.is_ascii_whitespace() || matches!(c, '"' | '\'' | '\\'));
        let name: String = left
            .chars()
            .rev()
            .take(96)
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if name.ends_with("pass")
            || [
                "apikey",
                "password",
                "passwd",
                "credential",
                "secret",
                "auth",
                "token",
                "cookie",
                "accesskey",
                "privatekey",
                "sessionid",
                "clientsecret",
            ]
            .iter()
            .any(|k| {
                name.contains(k)
                    && (strict
                        || !matches!(
                            name.as_str(),
                            "tokens"
                                | "inputtokens"
                                | "outputtokens"
                                | "cachedinputtokens"
                                | "cachewriteinputtokens"
                                | "reasoningoutputtokens"
                                | "maxtokens"
                                | "modeltokens"
                                | "skilltokens"
                        ))
            })
        {
            return true;
        }
    }
    false
}

fn clean(text: &str, limit: usize) -> Res<()> {
    if text.trim().is_empty() || text.len() > limit || controls(text) {
        return Err(format!(
            "Choose nonempty text of at most {limit} UTF-8 bytes without control characters."
        ));
    }
    if sensitive(text, true) {
        return Err(SENSITIVE.into());
    }
    Ok(())
}

/// An owner goal can contain code or currency examples that are forbidden
/// in an extra project direction. Do not silently rewrite the operator's task.
/// The CLI repeats its full checks including its command and policy filters.
pub fn direction(text: &str) -> Res<()> {
    clean(text, 1600)?;
    if let Some(mark) = text.chars().find(|c| "`$<>|;&{}\\".contains(*c)) {
        return Err(format!("The CLI rejects {mark} in a task prompt. Use plain words and leave any exact example in the owner goal or constraints."));
    }
    if text.contains("://") || text.chars().any(char::is_control) {
        return Err("Describe the change in one line without URLs or commands.".into());
    }
    Ok(())
}

/// Read a bounded local text artifact. Reports may contain full SHA-256 digests.
pub fn read_text(path: &Path, limit: usize) -> Res<String> {
    let text = bounded(path, limit)?;
    if sensitive(&text, false) {
        return Err(SENSITIVE.into());
    }
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        let decoded = parse(&text)?;
        if sensitive(&decoded.to_string(), false) {
            return Err(SENSITIVE.into());
        }
    }
    Ok(text)
}

// serde_json::Value alone would retain just the last occurrence of a key.
struct Strict(Value);
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Unique;
        impl<'de> Visitor<'de> for Unique {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON with unique keys")
            }
            fn visit_unit<E>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Strict, E> {
                serde_json::Number::from_f64(v)
                    .map(|n| Strict(Value::Number(n)))
                    .ok_or_else(|| de::Error::custom("nonfinite"))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
                let mut values = Vec::new();
                while let Some(Strict(item)) = seq.next_element()? {
                    values.push(item);
                }
                Ok(Strict(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
                let mut fields = serde_json::Map::new();
                while let Some(name) = map.next_key::<String>()? {
                    if fields.contains_key(&name) {
                        return Err(de::Error::custom("duplicate field"));
                    }
                    fields.insert(name, map.next_value::<Strict>()?.0);
                }
                Ok(Strict(Value::Object(fields)))
            }
        }
        d.deserialize_any(Unique)
    }
}

pub fn parse(text: &str) -> Res<Value> {
    if text.len() > TEXT_BYTES {
        return Err("JSON is too large to inspect.".into());
    }
    serde_json::from_str::<Strict>(text.strip_prefix('\u{feff}').unwrap_or(text))
        .map(|v| v.0)
        .map_err(|e| {
            format!(
                "Invalid or duplicate-key JSON at line {}, column {}.",
                e.line(),
                e.column()
            )
        })
}

fn selected(root: &Path, name: &str, total: &mut usize) -> Res<String> {
    relative(name)?;
    let raw = bounded(&root.join(name), FILE_BYTES)?;
    *total += raw.len();
    if *total > TOTAL_BYTES {
        return Err("The selected files exceed 192 KiB.".into());
    }
    normalized(name, &raw)
}

fn normalized(name: &str, raw: &str) -> Res<String> {
    clean(raw, FILE_BYTES)?;
    let text = raw.replace("\r\n", "\n");
    if text.contains('\r') || !text.ends_with('\n') {
        return Err("Use UTF-8 source with LF or CRLF and a final newline.".into());
    }
    if name.ends_with(".json") {
        if text.starts_with('\u{feff}') {
            return Err("Remove the byte-order mark from the JSON source.".into());
        }
        let data = parse(&text)?;
        if data["schema"] == "kryzz.app/v2" {
            return Err("Keep private owner checks outside the selected source files.".into());
        }
        clean(&data.to_string(), FILE_BYTES)?;
    }
    Ok(text)
}

pub fn source(root: &Path, relative: &str) -> Res<String> {
    directory(root)?;
    selected(root, relative, &mut 0)
}

/// Check a pasted answer before writing it to private job storage. The caller
/// must bind it to the current ticket, and the CLI checks the editable subset.
pub fn reply(text: &str) -> Res<Value> {
    const BAD: &str =
        "Use the issued ticket and 1–12 changes, each with only path and full content.";
    if text.len() > 1_200_000 {
        return Err("The manual reply exceeds 1,200,000 bytes.".into());
    }
    let raw = parse(text)?;
    if raw.as_object().is_none_or(|m| m.len() != 2) {
        return Err(BAD.into());
    }
    slug(raw["ticket"].as_str().ok_or(BAD)?)?;
    let changes = raw["changes"]
        .as_array()
        .filter(|a| (1..=12).contains(&a.len()))
        .ok_or(BAD)?;
    let mut names = Vec::new();
    let mut size = 0;
    for item in changes {
        if item.as_object().is_none_or(|m| m.len() != 2) {
            return Err(BAD.into());
        }
        let name = item["path"].as_str().ok_or(BAD)?;
        relative(name)?;
        names.push(name.to_owned());
        size += normalized(name, item["content"].as_str().ok_or(BAD)?)?.len();
        if size > TOTAL_BYTES {
            return Err("The replacement files exceed 192 KiB.".into());
        }
    }
    paths(&names, 12)?;
    Ok(raw)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    schema: String,
    id: String,
    split: String,
    goal: String,
    steps: Vec<String>,
    tags: Vec<String>,
    files: Vec<String>,
    editable: Vec<String>,
    build: String,
    checks: Vec<Check>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Check {
    Call {
        id: String,
        file: String,
        protected: bool,
        signal: String,
        name: String,
        args: Vec<Value>,
        expect: Value,
    },
    Contains(Literal),
    Absent(Literal),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Literal {
    id: String,
    file: String,
    protected: bool,
    signal: String,
    text: String,
}

fn slug(id: &str) -> Res<()> {
    if !(1..=48).contains(&id.len())
        || !id.as_bytes()[0].is_ascii_alphanumeric()
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        || id.ends_with('.')
        || id.contains("..")
    {
        return Err("Use short lowercase IDs and tags without spaces or path segments.".into());
    }
    clean(id, 48)
}

fn paths(names: &[String], max: usize) -> Res<()> {
    if !(1..=max).contains(&names.len()) {
        return Err(format!("Choose 1 to {max} distinct paths."));
    }
    let mut files = HashSet::new();
    for path in names {
        relative(path)?;
        if !files.insert(path.to_ascii_lowercase()) {
            return Err("Duplicate or case-colliding file names.".into());
        }
    }
    let mut folders = BTreeMap::new();
    for path in names {
        for (i, _) in path.match_indices('/') {
            let folder = &path[..i];
            let folded = folder.to_ascii_lowercase();
            if files.contains(&folded)
                || folders
                    .insert(folded, folder)
                    .is_some_and(|previous| previous != folder)
            {
                return Err("Use consistent folder names without file or case collisions.".into());
            }
        }
    }
    Ok(())
}

fn scalar_or_list(v: &Value, depth: usize) -> Res<()> {
    match v {
        Value::Null | Value::Bool(_) => Ok(()),
        Value::Number(n) if n.as_f64().is_some_and(|x| x.abs() <= 1e12) => Ok(()),
        Value::String(s) if s.len() <= 1024 && s.trim().is_empty() && !controls(s) => Ok(()),
        Value::String(s) => clean(s, 1024),
        Value::Array(a) if depth < 4 && a.len() <= 64 => a
            .iter()
            .try_for_each(|item| scalar_or_list(item, depth + 1)),
        _ => Err("Checks allow bounded scalar values and lists up to four levels deep.".into()),
    }
}

fn validate(raw: &Value) -> Res<Owner> {
    if !raw.is_object()
        || !raw["checks"]
            .as_array()
            .is_some_and(|a| a.iter().all(Value::is_object))
    {
        return Err(INVALID.into());
    }
    // Native manifests are canonical compact ASCII JSON plus one newline.
    let size: usize = raw
        .to_string()
        .encode_utf16()
        .map(|u| if u < 127 { 1 } else { 6 })
        .sum();
    if size >= OWNER_BYTES {
        return Err("Use less than 64 KiB of canonical owner data.".into());
    }
    let owner: Owner = serde_json::from_value(raw.clone()).map_err(|_| INVALID)?;
    if owner.schema != "kryzz.app/v2"
        || owner.build != "esm-link"
        || !matches!(owner.split.as_str(), "work" | "validation" | "holdout")
    {
        return Err(INVALID.into());
    }
    slug(&owner.id)?;
    clean(&owner.goal, 1600)?;
    if !(1..=8).contains(&owner.steps.len()) || !(1..=10).contains(&owner.tags.len()) {
        return Err("Provide 1–8 steps and 1–10 tags.".into());
    }
    for step in &owner.steps {
        clean(step, 360)?;
    }
    for tag in &owner.tags {
        slug(tag)?;
    }
    paths(&owner.files, 32)?;
    paths(&owner.editable, 12)?;
    let module = |file: &str| file.ends_with(".js") || file.ends_with(".mjs");
    if !owner.files.iter().any(|s| module(s))
        || !owner.editable.iter().all(|name| owner.files.contains(name))
    {
        return Err("Include a JavaScript module. Every editable path must be selected.".into());
    }
    if !(2..=24).contains(&owner.checks.len()) {
        return Err("Provide 2–24 owner checks.".into());
    }
    let mut ids = HashSet::from(["build"]);
    let (mut call, mut protected, mut ordinary) = (false, false, false);
    for check in &owner.checks {
        let (id, file, guard, signal) = match check {
            Check::Call {
                id,
                file,
                protected,
                signal,
                name,
                args,
                expect,
            } => {
                if !module(file)
                    || args.len() > 8
                    || !(1..=50).contains(&name.len())
                    || !name.as_bytes()[0].is_ascii_alphabetic()
                    || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(
                        "Call checks require a JavaScript export name and up to eight arguments."
                            .into(),
                    );
                }
                for arg in args {
                    scalar_or_list(arg, 1)?;
                }
                scalar_or_list(expect, 0)?;
                call = true;
                (id, file, *protected, signal)
            }
            Check::Contains(lit) | Check::Absent(lit) => {
                clean(&lit.text, 400)?;
                (&lit.id, &lit.file, lit.protected, &lit.signal)
            }
        };
        slug(id)?;
        if !ids.insert(id.as_str())
            || !owner.files.contains(file)
            || !matches!(
                signal.as_str(),
                "bounds" | "render" | "integration" | "state" | "input"
            )
        {
            return Err("Each check needs a distinct ID other than build, a selected path and a valid signal.".into());
        }
        protected |= guard;
        ordinary |= !guard;
    }
    if !call || !protected || !ordinary {
        return Err(
            "Owner checks must include a call, a protected case and an ordinary case.".into(),
        );
    }
    Ok(owner)
}

pub fn manifest(path: &Path) -> Res<Value> {
    let data = parse(&bounded(path, OWNER_BYTES)?)?;
    validate(&data)?;
    Ok(data)
}

/// Capture only the explicit owner scope. Keep the confirmed owner and map
/// together. Repeat this operation and compare both before planning or approval.
pub fn freeze(root: &Path, owner: &Value) -> Res<BTreeMap<String, String>> {
    directory(root)?;
    let owner = validate(owner)?;
    let mut total = 0;
    let mut files = BTreeMap::new();
    for file in owner.files {
        let contents = selected(root, &file, &mut total)?;
        files.insert(file, contents);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::TempDir;

    fn sample() -> Value {
        json!({"schema":"kryzz.app/v2","id":"board","split":"work","goal":"Show the current selection.",
        "steps":["Read the selected index."],"tags":["board"],"files":["src/view.mjs","style.css"],
        "editable":["src/view.mjs"],"build":"esm-link","checks":[
            {"id":"selection","file":"src/view.mjs","kind":"call","name":"pick","args":[[1,2],1],
             "expect":2,"signal":"state","protected":false},
            {"id":"preserve","file":"style.css","kind":"contains","text":"display",
             "signal":"render","protected":true}
        ]})
    }

    fn fixture() -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(
            root.join("src/view.mjs"),
            "export function pick(a,i){return a[i];}\r\n",
        )
        .unwrap();
        fs::write(root.join("style.css"), "body { display: block; }\n").unwrap();
        dir
    }

    #[test]
    fn browse_is_shallow_and_freeze_reads_only_named_text() {
        let dir = fixture();
        let root = dir.path();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
        fs::write(root.join("ignored.txt"), [0xff]).unwrap();
        fs::write(root.join("unselected.js"), [0xff]).unwrap();
        let top = browse(root).unwrap();
        assert_eq!(
            top.iter().map(|e| (&*e.name, e.dir)).collect::<Vec<_>>(),
            [
                ("src", true),
                ("style.css", false),
                ("unselected.js", false)
            ]
        );
        assert_eq!(browse(&root.join("src")).unwrap()[0].name, "view.mjs");
        assert!(source(root, "unselected.js").is_err());
        let confirmed = freeze(root, &sample()).unwrap();
        assert_eq!(confirmed.len(), 2);
        assert_eq!(
            confirmed["src/view.mjs"],
            "export function pick(a,i){return a[i];}\n"
        );
        assert_eq!(source(root, "style.css").unwrap(), confirmed["style.css"]);
        fs::write(root.join("unselected.js"), "ignored\n").unwrap();
        assert_eq!(confirmed, freeze(root, &sample()).unwrap());
        // A read-only dependency is part of the confirmation too.
        fs::write(root.join("style.css"), "body { display: flex; }\n").unwrap();
        assert_ne!(confirmed, freeze(root, &sample()).unwrap());
        fs::remove_file(root.join("src/view.mjs")).unwrap();
        assert!(freeze(root, &sample()).is_err());
    }

    #[test]
    fn owner_loader_rejects_ambiguous_json_and_keeps_private_checks_out_of_source() {
        let dir = fixture();
        let owner = dir.path().join("Owner plan.txt");
        let mut data = sample();
        for split in ["work", "validation", "holdout"] {
            data["split"] = json!(split);
            fs::write(&owner, format!("\u{feff}{}", data)).unwrap();
            assert_eq!(manifest(&owner).unwrap(), data);
        }
        for bad in [
            r#"{"nested":[{"a":1,"\u0061":2}]}"#,
            "1e9999",
            "{} {}",
            "[NaN]",
            "{",
        ] {
            assert!(parse(bad).is_err());
        }
        let duplicate = data.to_string().replacen('{', r#"{"goal":"ignored","#, 1);
        fs::write(&owner, duplicate).unwrap();
        assert!(manifest(&owner).is_err());
        fs::write(&owner, " ".repeat(OWNER_BYTES + 1)).unwrap();
        assert!(manifest(&owner).is_err());
        fs::write(dir.path().join("private.json"), format!("{data}\n")).unwrap();
        assert!(source(dir.path(), "private.json").is_err());
    }

    #[test]
    fn typed_check_schema_is_strict_and_never_supplies_missing_expectations() {
        let mut absent = sample();
        absent["checks"][1]["kind"] = json!("absent");
        assert!(validate(&absent).is_ok());
        for (ptr, value) in [
            ("/schema", json!("kryzz.app/v1")),
            ("/build", json!("other")),
            ("/id", json!("../private")),
            ("/goal", json!("x ".repeat(810))),
            ("/tags", json!([])),
            ("/steps", json!([])),
            ("/checks/0/file", json!("style.css")),
            ("/checks/0/name", json!("bad.name")),
            ("/checks/0/args", json!([1, 2, 3, 4, 5, 6, 7, 8, 9])),
            ("/checks/0/args", json!([[[[[1]]]]])),
            ("/checks/0/expect", json!({"x":1})),
            ("/checks/0/expect", json!(1.01e12)),
            ("/checks/1/id", json!("build")),
            ("/checks/1/id", json!("selection")),
            ("/checks/1/kind", json!("execute")),
            ("/checks/1/protected", json!(false)),
            ("/checks/1/signal", json!("other")),
            ("/checks/1/file", json!("missing.js")),
            ("/checks/1/text", json!("  ")),
            ("/checks", json!([])),
            ("/editable", json!(["missing.js"])),
            ("/editable", json!([])),
        ] {
            let mut raw = sample();
            *raw.pointer_mut(ptr).unwrap() = value;
            assert!(validate(&raw).is_err(), "{ptr}");
        }
        for ptr in ["", "/checks/0", "/checks/1"] {
            let mut raw = sample();
            raw.pointer_mut(ptr).unwrap()["unknown"] = json!(true);
            assert!(validate(&raw).is_err());
        }
        let mut missing = sample();
        missing["checks"][0]
            .as_object_mut()
            .unwrap()
            .remove("expect");
        assert!(validate(&missing).is_err());
        missing["checks"][0]["expect"] = Value::Null;
        assert!(validate(&missing).is_ok());
    }

    #[test]
    fn protected_paths_devices_aliases_and_ambiguous_scope_are_rejected() {
        for bad in [
            "../x.js",
            "C:port.js",
            r"a\file.js",
            "a//b.js",
            "a/.../file.js",
            "a./b.js",
            "a/./b.js",
            "/a.js",
            "aux.html",
            "NUL.js",
            "COM1.js",
            "a/b/c/d/e/f/g/h.js",
            "x.js:stream",
            "x.js.py",
            ".env",
            "node_modules/util.js",
            "src/vite.config.js",
            "x.test.js",
            "AGENTS.json",
            "hidden/.file.css",
            "src/keys.json",
            "package-lock.json",
            "src/test/a.mjs",
            "a/evaluator.js",
            "src/scripts/entry.js",
            "test-fixture.html",
        ] {
            assert!(relative(bad).is_err(), "{bad}");
        }
        assert!(relative("src/Model.2.mjs").is_ok());
        for pair in [
            ["a.js", "A.js"],
            ["src/a.js", "Src/b.js"],
            ["ui.js", "ui.js/x.js"],
        ] {
            assert!(paths(&pair.map(String::from), 32).is_err());
        }
        assert!(paths(&vec!["one.js".into(); 33], 32).is_err());
        assert!(paths(&vec!["one.js".into(); 13], 12).is_err());
        assert!(directory(Path::new(".")).is_err());
        assert!(directory(Path::new("//host/share")).is_err());
    }

    #[test]
    fn credentials_controls_and_malformed_files_do_not_reach_preview() {
        let dir = fixture();
        let root = dir.path();
        let file = root.join("data.json");
        for text in [
            r#"{"api\u005fkey":"example"}"#,
            r#"{"a":1,"a":2}"#,
            r#"{"session_id":"sample"}"#,
        ] {
            fs::write(&file, format!("{text}\n")).unwrap();
            assert!(source(root, "data.json").is_err());
            assert!(read_text(&file, FILE_BYTES).is_err());
        }
        for text in [
            "missing final LF",
            "a\rb\n",
            "text\u{202e}\n",
            "bad\0\n",
            " \n",
            "const session_id = 'sample';\n",
            "password: synthetic-example\n",
            "// Bearer synthetic\n",
            "const endpoint = 'redis://local';\n",
        ] {
            fs::write(root.join("note.js"), text).unwrap();
            let error = source(root, "note.js").unwrap_err();
            assert!(!error.contains("synthetic"));
        }
        let mut data = sample();
        data["checks"][0]["args"] = json!(["password: synthetic-example"]);
        assert!(validate(&data).is_err());
    }

    #[test]
    fn byte_limits_use_raw_source_before_crlf_normalization() {
        let dir = fixture();
        let root = dir.path();
        let path = root.join("style.css");
        let body = "x \r\n".repeat(FILE_BYTES / 4);
        fs::write(&path, &body).unwrap();
        assert_eq!(source(root, "style.css").unwrap().len(), FILE_BYTES * 3 / 4);
        let mut owner = sample();
        for id in 1..=3 {
            let name = format!("a{id}.css");
            fs::write(root.join(&name), &body).unwrap();
            owner["files"].as_array_mut().unwrap().push(json!(name));
        }
        assert!(freeze(root, &owner).unwrap_err().contains("192"));
        fs::write(&path, format!("{body}\n")).unwrap();
        assert!(source(root, "style.css").is_err());
        assert!(read_text(&path, FILE_BYTES).is_err());
    }

    #[test]
    fn local_reports_and_diffs_allow_hashes_but_preserve_byte_limits() {
        let dir = fixture();
        let digest = "f".repeat(64);
        for (name, text) in [
            (
                "report.json",
                json!({"diff":digest,"source":digest,"status":"checked"}).to_string(),
            ),
            (
                "request.json",
                json!({"ticket":"r-01","input_tokens":0,"source":{"file.js":"a\n"}}).to_string(),
            ),
            (
                "candidate.diff",
                "--- a/a.js\n+++ b/a.js\n-a\n+b\n".to_owned(),
            ),
        ] {
            let path = dir.path().join(name);
            fs::write(&path, &text).unwrap();
            assert_eq!(read_text(&path, text.len()).unwrap(), text);
            assert!(read_text(&path, text.len() - 1).is_err());
        }
    }

    #[test]
    fn pasted_replies_are_screened_before_storage() {
        let data = json!({"ticket":"job-1234567890","changes":[
            {"path":"task-manager.js","content":"export function pick(x) { return x; }\n"}
        ]});
        assert_eq!(reply(&data.to_string()).unwrap(), data);
        let mut extra = data.clone();
        extra["changes"][0]["extra"] = json!(true);
        assert!(reply(&extra.to_string()).is_err());
        let mut extra = data.clone();
        extra["unknown"] = json!(true);
        assert!(reply(&extra.to_string()).is_err());
        let mut duplicate = data.clone();
        duplicate["changes"]
            .as_array_mut()
            .unwrap()
            .push(data["changes"][0].clone());
        assert!(reply(&duplicate.to_string()).is_err());
        for (path, body) in [
            ("../outside.js", "source\n"),
            ("tests/check.js", "source\n"),
            ("capacity.js", "const password = 'sample';\n"),
            ("capacity.js", "missing newline"),
            ("data.json", "{\"api\\u005fkey\":\"example\"}\n"),
        ] {
            let input = json!({"ticket":"job-1234567890","changes":[{"path":path,"content":body}]});
            assert!(reply(&input.to_string()).is_err(), "{path}");
        }
        assert!(reply(&" ".repeat(1_200_001)).is_err());
    }

    #[test]
    fn hardlinks_are_not_listed_or_read() {
        let dir = fixture();
        let root = dir.path();
        fs::hard_link(root.join("style.css"), root.join("alias.css")).unwrap();
        assert!(read_text(&root.join("alias.css"), FILE_BYTES).is_err());
        assert!(freeze(root, &sample()).is_err());
        assert!(browse(root).unwrap().iter().all(|e| e.dir));
    }

    #[cfg(unix)]
    #[test]
    fn links_in_parents_and_files_and_world_writable_folders_are_rejected() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = fixture();
        let root = dir.path();
        symlink(root.join("src"), root.join("alias")).unwrap();
        symlink(root.join("style.css"), root.join("link.css")).unwrap();
        assert!(source(root, "alias/view.mjs").is_err());
        assert!(source(root, "link.css").is_err());
        assert!(directory(&root.join("alias")).is_err());
        assert!(browse(root)
            .unwrap()
            .iter()
            .all(|e| e.name != "alias" && e.name != "link.css"));
        fs::set_permissions(root.join("src"), fs::Permissions::from_mode(0o777)).unwrap();
        assert!(freeze(root, &sample()).is_err());
    }
}
