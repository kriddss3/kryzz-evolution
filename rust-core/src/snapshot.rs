//! Local, allowlisted browser-app snapshots. Source and replies are always data.
use crate::{
    clean, digest, dump, engine_id, parse, read, safe_path, sha, slug, tags, write_new, Project,
};
use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};
use unicode_casefold::UnicodeCaseFold;

pub(crate) const MAX_BYTES: usize = 192 * 1024;
const MAX_FILE: usize = 48 * 1024;
const OWNER_LIMIT: usize = 65_536;

pub(crate) type Files = BTreeMap<String, String>;

static PROTECTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(^|[./_-])(tests?|specs?|fixtures?|snapshots?|bench(mark)?|grader|eval(uator)?|",
        r"acceptance|checks?|verification|policy|policies|rules|auth|credentials?|secrets?|tokens?|",
        r"permissions?|orchestrator|kryzz|instructions?|agents?|hooks?|scripts?|bin|vendor|deps|dependencies|",
        r"node_modules|package|bower|manifest|deno|composer|lock(files?)?|yarn|pnpm|config|settings|",
        r"docker(file)?|vite|webpack|eslint|ci|coverage|workflows?|keys?)([./_-]|$)"
    )).unwrap()
});
static DEVICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com[1-9]|lpt[1-9])([.]|$)").unwrap());
static PART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$").unwrap());
static EXPORT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9_]{0,49}$").unwrap());
static EXTRA_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:\b(?:AIza[0-9A-Za-z_-]{25,}|glpat-[\w-]{12,}|npm_[A-Za-z0-9]{20,})|",
        r#"\b(?:access[_-]?key|private[_-]?key|session[_-]?id|client[_-]?secret)\s*["']?\s*[:=]|"#,
        r"(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis)://)"
    ))
    .unwrap()
});

fn relative(name: &str) -> Result<()> {
    ensure!(
        name.len() <= 170
            && name.split('/').count() <= 7
            && name.split('/').all(|part| PART.is_match(part)
                && !part.contains("..")
                && !part.ends_with('.')
                && !DEVICE.is_match(part))
            && !PROTECTED.is_match(name)
            && matches!(
                name.rsplit_once('.').map(|(_, ext)| ext),
                Some("js" | "mjs" | "css" | "html" | "json")
            ),
        "Unsafe or protected project path."
    );
    clean(name, 170, false)
}

fn paths(names: &[String]) -> Result<()> {
    ensure!(
        (1..=32).contains(&names.len()),
        "List 1 to 32 explicit files."
    );
    let mut files = HashSet::new();
    for name in names {
        relative(name)?;
        ensure!(
            files.insert(name.to_ascii_lowercase()),
            "Duplicate or case-colliding filename."
        );
    }
    let mut folders = HashMap::new();
    for name in names {
        for (index, _) in name.match_indices('/') {
            let folder = &name[..index];
            let key = folder.to_ascii_lowercase();
            ensure!(
                !files.contains(&key) && *folders.entry(key).or_insert(folder) == folder,
                "Ambiguous folder names."
            );
        }
    }
    Ok(())
}

pub(crate) fn safe_text(text: &str, limit: usize) -> Result<()> {
    clean(text, limit, false)?;
    ensure!(
        !EXTRA_SECRET.is_match(text),
        "Potential credential in app data."
    );
    Ok(())
}

fn source_text(name: &str, text: &str) -> Result<String> {
    safe_text(text, MAX_FILE)?;
    let normalized = text.replace("\r\n", "\n");
    ensure!(
        !normalized.contains('\r') && normalized.ends_with('\n'),
        "Use UTF-8 text with a final newline."
    );
    if name.ends_with(".json") {
        ensure!(
            !normalized.starts_with('\u{feff}'),
            "Unexpected JSON byte order mark."
        );
        let data = parse(normalized.as_bytes())?;
        // Check escaped credential names and values after decoding as well.
        safe_text(&data.to_string(), MAX_FILE)?;
    }
    Ok(normalized)
}

fn check_value(value: &Value, depth: usize) -> Result<()> {
    ensure!(depth <= 4, "Input nesting limit.");
    match value {
        Value::Array(items) => {
            ensure!(items.len() <= 64, "Input list too long.");
            for item in items {
                check_value(item, depth + 1)?;
            }
        }
        Value::String(text) if !text.trim().is_empty() => safe_text(text, 1024)?,
        Value::String(text) => ensure!(text.len() <= 1024, "Input too long."),
        Value::Number(n) => ensure!(
            n.as_f64().is_some_and(|n| n.abs() <= 1e12),
            "Number out of range."
        ),
        Value::Bool(_) | Value::Null => (),
        Value::Object(_) => bail!("Only scalars and short lists are supported."),
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Owner {
    schema: String,
    pub id: String,
    pub split: String,
    pub goal: String,
    pub steps: Vec<String>,
    pub tags: Vec<String>,
    files: Vec<String>,
    pub editable: Vec<String>,
    build: String,
    checks: Vec<Check>,
}

#[derive(Serialize, Deserialize)]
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Literal {
    id: String,
    file: String,
    protected: bool,
    signal: String,
    text: String,
}

pub(crate) fn read_json(path: &Path, limit: usize) -> Result<Value> {
    parse(&read(path, limit)?)
}

impl Owner {
    fn load(path: &Path) -> Result<Self> {
        Self::parse(read_json(path, OWNER_LIMIT)?)
    }

    fn parse(raw: Value) -> Result<Self> {
        ensure!(
            raw.is_object()
                && raw["checks"]
                    .as_array()
                    .is_some_and(|checks| checks.iter().all(Value::is_object)),
            "Expected an owner object and a list of checks."
        );
        let owner: Self =
            serde_json::from_value(raw).map_err(|_| anyhow::anyhow!("Invalid owner fields."))?;
        ensure!(
            owner.schema == "kryzz.app/v2"
                && owner.build == "esm-link"
                && matches!(owner.split.as_str(), "work" | "validation" | "holdout"),
            "Unknown owner schema, split or build."
        );
        slug(&owner.id)?;
        tags(&json!(owner.tags))?;
        safe_text(&owner.goal, 1600)?;
        ensure!(
            (1..=8).contains(&owner.steps.len()),
            "Define 1 to 8 plan steps."
        );
        for step in &owner.steps {
            safe_text(step, 360)?;
        }
        paths(&owner.files)?;
        paths(&owner.editable)?;
        ensure!(
            owner.editable.len() <= 12
                && owner.editable.iter().all(|name| owner.files.contains(name))
                && owner
                    .files
                    .iter()
                    .any(|n| n.ends_with(".js") || n.ends_with(".mjs")),
            "Choose existing editable files and a JavaScript module."
        );
        owner.validate_checks()?;
        Ok(owner)
    }

    fn validate_checks(&self) -> Result<()> {
        ensure!(
            (2..=24).contains(&self.checks.len()),
            "Use 2 to 24 independent checks."
        );
        let mut ids = HashSet::from(["build"]);
        let (mut behavioral, mut protected, mut ordinary) = (false, false, false);
        for check in &self.checks {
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
                    ensure!(
                        args.len() <= 8
                            && EXPORT.is_match(name)
                            && (file.ends_with(".js") || file.ends_with(".mjs")),
                        "Invalid export check."
                    );
                    check_value(&json!(args), 0)?;
                    check_value(expect, 0)?;
                    behavioral = true;
                    (id, file, *protected, signal)
                }
                Check::Contains(lit) | Check::Absent(lit) => {
                    safe_text(&lit.text, 400)?;
                    (&lit.id, &lit.file, lit.protected, &lit.signal)
                }
            };
            slug(id)?;
            ensure!(
                ids.insert(id.as_str())
                    && self.files.contains(file)
                    && matches!(
                        signal.as_str(),
                        "bounds" | "render" | "integration" | "state" | "input"
                    ),
                "Invalid owner check or duplicate identifier."
            );
            protected |= guard;
            ordinary |= !guard;
        }
        ensure!(
            behavioral && protected && ordinary,
            "Require behavioral, protected and ordinary checks."
        );
        Ok(())
    }

    pub fn fingerprints(&self, files: &Files) -> Vec<String> {
        // Use the current Rust lowercase tables too, including scripts added
        // after the casefold crate's original Unicode tables.
        let goal: String = self
            .goal
            .trim()
            .chars()
            .flat_map(char::to_lowercase)
            .case_fold()
            .collect();
        let mut pins = vec![
            digest(&json!(["source", files])),
            digest(&json!(["goal", goal])),
        ];
        for check in &self.checks {
            if let Check::Call { name, args, .. } = check {
                pins.push(digest(&json!(["case", name, args])));
            }
        }
        pins
    }
}

/// Revalidate a candidate at the Docker boundary. Its bytes can differ from
/// the selected source, but the file set and check grammar cannot expand.
pub(crate) fn validate_grade(manifest: &Value, files: &Files) -> Result<()> {
    ensure!(dump(manifest).len() < OWNER_LIMIT, "Owner data too large.");
    let m = Owner::parse(manifest.clone())?;
    ensure!(m.files.len() == files.len(), "Unexpected file count.");
    let mut total = 0;
    for name in &m.files {
        let text = files.get(name).context("Candidate file missing.")?;
        total += text.len();
        ensure!(
            total <= MAX_BYTES && &source_text(name, text)? == text,
            "Candidate size or encoding invalid."
        );
    }
    Ok(())
}

// Never interpret user paths relative to a selected tree, follow aliases, or
// create missing output parents. Local directories must have a trusted owner.
pub(crate) fn local(path: &Path) -> Result<PathBuf> {
    let s = path.to_str().context("Expected a direct UTF-8 path.")?;
    ensure!(
        !s.is_empty()
            && !s.starts_with("//")
            && !s.starts_with(r"\\")
            && !path.components().any(|c| c == Component::ParentDir),
        "Use a direct local path."
    );
    safe_path(path)?;
    let absolute: PathBuf = std::path::absolute(path)?.components().collect();
    safe_path(&absolute)?;
    Ok(absolute)
}

fn normalized(path: &Path) -> Result<String> {
    // Resolve aliases (including Windows short names) for comparisons only.
    // All existing ancestors have already passed the no-link check.
    let canonical;
    let path = if path.try_exists()? {
        canonical = fs::canonicalize(path)?;
        canonical.as_path()
    } else {
        path
    };
    let s = path.to_str().context("Expected a UTF-8 path.")?;
    #[cfg(windows)]
    return Ok(s
        .strip_prefix(r"\\?\")
        .unwrap_or(s)
        .replace('/', "\\")
        .to_lowercase());
    #[cfg(not(windows))]
    Ok(s.to_owned())
}

pub(crate) fn outside(path: &Path, root: &Path) -> Result<()> {
    let root = normalized(root)?;
    for parent in path.ancestors() {
        ensure!(
            normalized(parent)? != root,
            "Keep source, plans, exports and state separate."
        );
    }
    Ok(())
}

pub(crate) fn new_destination(path: &Path, project: &Project) -> Result<PathBuf> {
    let path = local(path)?;
    ensure!(
        !path.try_exists()? && path.parent().is_some_and(Path::is_dir),
        "Choose a new destination with an existing parent."
    );
    outside(&path, &local(&project.root)?)?;
    Ok(path)
}

pub(crate) fn fresh(path: &Path) -> Result<()> {
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    builder.create(path)?;
    Ok(())
}

pub(crate) fn check_tree(root: &Path, names: &[String]) -> Result<()> {
    // Bound traversal by the manifest. Unexpected folders are never opened.
    let mut allowed = HashSet::new();
    for name in names {
        for part in Path::new(name)
            .ancestors()
            .filter(|p| !p.as_os_str().is_empty())
        {
            allowed.insert(root.join(part));
        }
    }
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            safe_path(&path)?;
            ensure!(
                allowed.remove(&path),
                "Unexpected file or folder in frozen tree."
            );
            if entry.file_type()?.is_dir() {
                dirs.push(path);
            }
        }
    }
    ensure!(allowed.is_empty(), "Missing file or folder in frozen tree.");
    Ok(())
}

fn read_tree(root: &Path, names: &[String], strict: bool) -> Result<Files> {
    safe_path(root)?;
    ensure!(root.is_dir(), "Select a source directory.");
    let mut files = Files::new();
    let mut total = 0;
    for name in names {
        let bytes = read(&root.join(name), MAX_FILE)?;
        total += bytes.len();
        ensure!(total <= MAX_BYTES, "Snapshot limit is 192 KiB.");
        let text = std::str::from_utf8(&bytes).context("Source must be UTF-8.")?;
        let normalized = source_text(name, text)?;
        ensure!(
            !strict || text == normalized,
            "Modified line endings in a frozen tree."
        );
        files.insert(name.clone(), normalized);
    }
    if strict {
        check_tree(root, names)?;
    }
    Ok(files)
}

/// Only caller-selected, fresh local directories receive an export. Existing
/// names are never replaced, even if the caller checked them earlier.
pub(crate) fn write_tree(folder: &Path, files: &Files) -> Result<()> {
    safe_path(folder)?;
    fresh(folder)?;
    for (name, text) in files {
        relative(name)?;
        let path = folder.join(name);
        let dir = path.parent().context("Expected a source directory.")?;
        safe_path(dir)?;
        fs::create_dir_all(dir)?;
        write_new(&path, text.as_bytes())?;
    }
    Ok(())
}

pub(crate) fn verify_workshop(path: &Path) -> Result<()> {
    let owner = Owner::load(&path.join("owner.json"))?;
    let files = read_tree(&path.join("source"), &owner.files, false)?;
    ensure!(
        digest(&owner) == "8f8936d9ec037276121624e0942c8e4d42a95262aaced9b2991c844cdaeb0cae"
            && digest(&files) == "c4f2be3665969ff6555d2279e5bfde64fe9e3a50252cd92597dda0232d45b59f",
        "Use the bundled workshop for the automated rehearsal."
    );
    Ok(())
}

/// One read of the allowlisted files and private acceptance rules. Showing a
/// scope and freezing a plan use the same checks, including cross-split pins.
pub(crate) struct Origin {
    pub owner: PathBuf,
    pub source: PathBuf,
    pub spec: Owner,
    files: Files,
    pub pin: Value,
}

impl Origin {
    pub fn inspect(project: &Project, owner: &Path, source: &Path) -> Result<Self> {
        let source = local(source)?;
        let state = local(&project.root)?;
        outside(&source, &state)?;
        outside(&state, &source)?;
        let owner = local(owner)?;
        let spec = Owner::load(&owner)?;
        let files = read_tree(&source, &spec.files, false)?;
        let private = normalized(&owner)?;
        for name in files.keys() {
            ensure!(
                normalized(&source.join(name))? != private,
                "The owner manifest cannot be a public source file."
            );
        }
        let manifest = json!(spec);
        ensure!(
            dump(&manifest).len() < OWNER_LIMIT,
            "Canonical owner data is too large."
        );
        let pin = json!({"owner":digest(&manifest), "source":digest(&files), "engine":engine_id(),
            "split":spec.split, "root_guard":sha(normalized(&source)?)});
        let prior = &project.data["apps"]["plans"][&spec.id];
        ensure!(
            prior.is_null() || *prior == pin,
            "This task id is pinned to a different snapshot."
        );
        for mark in spec.fingerprints(&files) {
            let prior = &project.data["apps"]["split_pins"][&mark];
            ensure!(
                prior.is_null() || *prior == spec.split,
                "A frozen task or case crosses splits."
            );
        }
        Ok(Self {
            owner,
            source,
            spec,
            files,
            pin,
        })
    }

    pub fn summary(&self) -> Value {
        let m = &self.spec;
        let protected = m
            .checks
            .iter()
            .filter(|c| match c {
                Check::Call { protected, .. } => *protected,
                Check::Contains(lit) | Check::Absent(lit) => lit.protected,
            })
            .count();
        json!({"id":m.id,"goal":m.goal,"steps":m.steps,"files":m.files,"editable":m.editable,
            "tags":m.tags,"checks":m.checks.len(),"protected":protected,
            "source_bytes":self.files.values().map(String::len).sum::<usize>(),
            "owner_sha256":self.pin["owner"],"source_sha256":self.pin["source"],
            "scope_sha256":digest(&self.pin)})
    }

    /// Consume exactly the data presented by inspect, without reopening the
    /// source or owner between checking the operator's digest and freezing.
    pub fn freeze(self, project: &mut Project, out: &Path) -> Result<Value> {
        project.check()?;
        let target = new_destination(out, project)?;
        outside(&target, &self.source)?;
        let m = self.spec;
        let encoded = dump(&json!(m));
        let data = &mut project.data["apps"];
        for mark in m.fingerprints(&self.files) {
            data["split_pins"][mark] = json!(m.split);
        }
        data["plans"][&m.id] = self.pin.clone();
        project.save_with("app-frozen", &m.id, || {
            fresh(&target)?;
            write_new(
                &target.join("owner.json"),
                format!("{encoded}\n").as_bytes(),
            )?;
            write_tree(&target.join("source"), &self.files)
        })?;
        let mut receipt = self.pin;
        receipt["id"] = json!(m.id);
        receipt["steps"] = json!(m.steps);
        receipt["files"] = json!(self.files.len());
        receipt["editable"] = json!(m.editable);
        Ok(receipt)
    }
}

pub(crate) fn freeze(
    project: &mut Project,
    owner: &Path,
    source: &Path,
    out: &Path,
) -> Result<Value> {
    project.check()?;
    Origin::inspect(project, owner, source)?.freeze(project, out)
}

pub(crate) struct Plan {
    pub owner: Owner,
    pub files: Files,
    root: PathBuf,
    guard: String,
}

impl Plan {
    pub fn load_work(project: &Project, path: &Path) -> Result<Self> {
        Self::load(project, path, "work")
    }

    pub fn load(project: &Project, path: &Path, split: &str) -> Result<Self> {
        let root = local(path)?;
        let owner = Owner::load(&root.join("owner.json"))?;
        let pin = &project.data["apps"]["plans"][&owner.id];
        ensure!(
            owner.split == split
                && pin["split"] == owner.split
                && pin["owner"] == digest(&json!(owner))
                && pin["engine"] == engine_id(),
            "Plan, split or evaluator differs from the frozen snapshot."
        );
        let files = read_tree(&root.join("source"), &owner.files, true)?;
        ensure!(
            pin["source"] == digest(&files),
            "Frozen source content changed."
        );
        let guard = pin["root_guard"]
            .as_str()
            .context("Missing origin guard.")?
            .to_owned();
        Ok(Self {
            owner,
            files,
            root,
            guard,
        })
    }

    pub fn destination(&self, project: &Project, out: &Path) -> Result<PathBuf> {
        let path = new_destination(out, project)?;
        outside(&path, &self.root)?;
        for parent in path.ancestors() {
            ensure!(
                sha(normalized(parent)?) != self.guard,
                "Keep exports outside the original source."
            );
        }
        Ok(path)
    }

    pub fn review_files(&self, folder: &Path) -> Result<Files> {
        read_tree(folder, &self.owner.files, true)
    }

    pub fn apply(&self, reply: Reply, ticket: &str) -> Result<Files> {
        ensure!(reply.ticket == ticket, "Wrong ticket.");
        ensure!(
            (1..=12).contains(&reply.changes.len()),
            "Expected 1 to 12 changed files."
        );
        let mut candidate = self.files.clone();
        let mut changed = HashSet::new();
        for change in reply.changes {
            let name = change.path;
            relative(&name)?;
            ensure!(
                self.owner.editable.contains(&name) && changed.insert(name.clone()),
                "Change outside explicit edit scope or duplicate."
            );
            let text = source_text(&name, &change.content)?;
            ensure!(text != self.files[&name], "Omit unchanged files.");
            candidate.insert(name, text);
        }
        ensure!(
            candidate.values().map(String::len).sum::<usize>() <= MAX_BYTES,
            "Candidate too large."
        );
        Ok(candidate)
    }

    pub fn changes(&self, files: &Files) -> Vec<String> {
        files
            .iter()
            .filter(|(key, text)| self.files.get(*key) != Some(*text))
            .map(|(name, _)| name.clone())
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reply {
    pub ticket: String,
    changes: Vec<Change>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    path: String,
    content: String,
}

impl Reply {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = read_json(&local(path)?, 1_200_000)?;
        Self::parse(raw)
    }

    pub fn parse(raw: Value) -> Result<Self> {
        ensure!(
            raw.is_object()
                && raw["changes"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_object)),
            "Expected an app reply object and a list of change objects."
        );
        let reply: Reply =
            serde_json::from_value(raw).map_err(|_| anyhow::anyhow!("Invalid reply fields."))?;
        slug(&reply.ticket)?;
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_case_aliases_on_every_platform() {
        for name in [
            "../evil.js",
            "d/../../ui.js",
            "/absolute.js",
            r"a\ui.js",
            "C:evil.js",
            "a//x.js",
            "NUL.js",
            "COM1.json",
            "file.js:evil",
            "app.py",
            "%2e%2e/q.js",
            "x/./a.js",
            "a/b/c/d/e/f/g/h.js",
        ] {
            assert!(relative(name).is_err(), "{name}");
        }
        for pair in [
            ["app.js", "App.js"],
            ["UI/app.js", "ui/model.js"],
            ["ui.js", "ui.js/x.js"],
        ] {
            assert!(paths(&pair.map(String::from)).is_err());
        }
        assert!(relative("app/Model.2.mjs").is_ok());
    }

    #[test]
    fn protects_dependencies_tests_and_control_files() {
        for name in [
            "package.json",
            "package-lock.json",
            "src/lock.json",
            "node_modules/a.js",
            "tests/input.js",
            "routes.spec.js",
            "src/secrets.js",
            "policy.json",
            "agents.json",
            "permissions.json",
            "vite.config.js",
            "evaluator.js",
            ".env",
            "src/bench.js",
            "src/ci/build.js",
        ] {
            assert!(relative(name).is_err(), "{name}");
        }
    }

    #[test]
    fn rejects_missing_newlines_bad_json_and_credential_patterns() {
        for data in [
            "x",
            "x\ry\n",
            "x\n",
            "{\"a\":1,\"a\":2}\n",
            "{\"api\\u005fkey\":\"sample\"}\n",
        ] {
            assert!(source_text("profile.json", data).is_err());
        }
        assert_eq!(source_text("profile.json", "{}\r\n").unwrap(), "{}\n");
        assert!(source_text("a.js", "x").is_err());
        assert!(source_text("a.js", "const session_id = 'sample';\n").is_err());
        assert!(source_text("a.js", &format!("// {}\n", "x ".repeat(MAX_FILE / 2))).is_err());
    }
}
