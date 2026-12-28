//! Each save compares the revision under a short exclusive lock and atomically
//! replaces the native ledger. The independent STOP marker is checked per arm.
use crate::{
    clean, digest, engine_id, now, parse, private_file, read, regular, safe_path, sha, slug,
    write_new,
};
use anyhow::{ensure, Context, Result};
use fs2::FileExt;
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

const LIMIT: usize = 32_000_000;
const STATE: &str = "native-state.json";
const SCHEMA: &str = "kryzz.native/v1";

pub struct Project {
    pub name: String,
    pub root: PathBuf,
    pub data: Value,
    revision: u64,
}

fn empty() -> Value {
    json!({"schema":1,"suites":{},"runs":{},"proposals":{},"active":{},"versions":{},
        "notes":[],"seeds":{},"quarantine":{},"tickets":{},"split_ids":{},"spent":[],"audit":[]})
}
fn load(root: &Path, name: &str) -> Result<(u64, Value)> {
    let path = root.join(STATE);
    safe_path(&path)?;
    if !path.try_exists()? {
        return Ok((0, empty()));
    }
    let mut env = parse(&read(&path, LIMIT)?)?;
    ensure!(
        env["schema"] == SCHEMA && env["project"] == name,
        "Incompatible project ledger."
    );
    let revision = env["rev"]
        .as_u64()
        .filter(|n| *n > 0)
        .context("Invalid revision.")?;
    let checksum = env
        .as_object_mut()
        .unwrap()
        .remove("sha256")
        .context("Missing ledger digest.")?;
    ensure!(checksum == digest(&env), "Ledger checksum mismatch.");
    let d = env["data"].take();
    ensure!(
        d["schema"] == 1
            && d["audit"]
                .as_array()
                .is_some_and(|a| a.len() as u64 == revision),
        "Invalid ledger."
    );
    for (field, expected) in empty().as_object().unwrap() {
        ensure!(
            expected.is_array() == d[field].is_array()
                && expected.is_object() == d[field].is_object(),
            "Invalid ledger fields."
        );
    }
    Ok((revision, d))
}

const LEGACY: &str = ".kryzz-evolution";
const NATIVE: &str = ".kryzz-native";

pub(crate) fn legacy_path(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case(LEGACY))
}

pub fn home(base: Option<&Path>) -> Result<PathBuf> {
    // An inherited legacy default must not divert a normal startup or the
    // shared skill registry into a previous installation's state.
    let base = base
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("KRYZZ_HOME")
                .map(PathBuf::from)
                .filter(|p| !legacy_path(p))
        })
        .or_else(|| std::env::home_dir().map(|p| p.join(NATIVE)))
        .context("Set a private state root with --home.")?;
    safe_path(&base)?;
    let path = std::path::absolute(base)?;
    safe_path(&path)?;
    Ok(path)
}

/// A narrow installation hint. No enumeration, SQLite access or migration.
pub fn storage(base: &Path) -> Value {
    let user = std::env::home_dir();
    let legacy = user.as_ref().map(|d| d.join(LEGACY));
    let present = match legacy.as_ref().map(|d| d.symlink_metadata()) {
        Some(Ok(m)) if m.is_dir() && !m.is_symlink() => "directory_present",
        Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => "default_directory_not_found",
        _ => "unknown",
    };
    let default = user.as_ref().is_some_and(|d| d.join(NATIVE) == base);
    json!({"schema":"kryzz.storage/v1","native_home":if default {NATIVE}else{"custom"},
        "legacy_home":LEGACY,"legacy_state":present,"sqlite_migration":false,
        "live_coding":false,"manual_projects":true})
}

impl Project {
    pub fn open(base: &Path, name: &str) -> Result<Self> {
        Self::open_inner(base, name, true)?.context("Cannot open project.")
    }
    /// Inspect the authoritative native ledger without creating a project, a
    /// lock, or a legacy database. Missing state is distinct from corrupt state.
    pub fn open_read(base: &Path, name: &str) -> Result<Option<Self>> {
        Self::open_inner(base, name, false)
    }
    fn open_inner(base: &Path, name: &str, create: bool) -> Result<Option<Self>> {
        slug(name)?;
        let root = base.join(format!("project-{name}"));
        safe_path(&root)?;
        for name in [
            "state.sqlite",
            "state.sqlite-wal",
            "state.sqlite-shm",
            "state.sqlite-journal",
        ] {
            let p = root.join(name);
            safe_path(&p)?;
            ensure!(
                !p.try_exists()?,
                "Use a fresh native project, separate from Python state."
            );
        }
        if create {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.recursive(true).create(&root)?;
        } else if !root.try_exists()? {
            return Ok(None);
        }
        safe_path(&root)?;
        ensure!(root.is_dir(), "Invalid project directory.");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                root.metadata()?.mode() & 0o077 == 0,
                "Choose a private project directory (mode 700)."
            );
        }
        let (revision, data) = load(&root, name)?;
        if !create && revision == 0 {
            return Ok(None);
        }
        let p = Self {
            name: name.to_owned(),
            root,
            data,
            revision,
        };
        p.stopped()?;
        Ok(Some(p))
    }
    pub fn fresh(&self) -> bool {
        self.revision == 0
    }
    fn lock(&self) -> Result<File> {
        let path = self.root.join("native.lock");
        safe_path(&path)?;
        ensure!(!path.try_exists()? || path.is_file(), "Invalid lock file.");
        let file = private_file()
            .read(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        regular(&file, 0)?;
        FileExt::try_lock_exclusive(&file).context("State busy. Reload and inspect.")?;
        Ok(file)
    }
    pub fn save(&mut self, event: &str, id: &str) -> Result<()> {
        self.save_with(event, id, || Ok(()))
    }
    /// Publish an isolated, create-only review export while holding the
    /// revision lock. On export error the previous ledger remains authoritative.
    pub(crate) fn save_with(
        &mut self,
        event: &str,
        id: &str,
        before_commit: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let _lock = self.lock()?;
        self.check()?;
        ensure!(
            load(&self.root, &self.name)?.0 == self.revision,
            "State changed concurrently. Reload and inspect."
        );
        let next = self.revision.checked_add(1).context("Revision overflow.")?;
        let mut env = json!({"schema":SCHEMA,"project":self.name,"rev":next,"data":self.data});
        env["data"]["audit"]
            .as_array_mut()
            .context("Invalid ledger.")?
            .push(json!({"at":now(),"event":event,"ref":id}));
        env["sha256"] = json!(digest(&env));
        let encoded = serde_json::to_vec(&env)?;
        ensure!(encoded.len() <= LIMIT, "Project ledger full.");
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
        tmp.write_all(&encoded)?;
        tmp.as_file().sync_all()?;
        self.check()?;
        before_commit()?;
        tmp.persist(self.root.join(STATE))
            .context("Unable to save native state.")?;
        #[cfg(unix)]
        File::open(&self.root)?.sync_all()?;
        self.data = env["data"].take();
        self.revision = next;
        Ok(())
    }
    pub fn stopped(&self) -> Result<bool> {
        let path = self.root.join("STOP");
        safe_path(&path)?;
        if !path.try_exists()? {
            return Ok(false);
        }
        read(&path, 0)?;
        Ok(true)
    }
    pub fn set_stop(&self, stop: bool) -> Result<Value> {
        let _lock = self.lock()?;
        let path = self.root.join("STOP");
        match (stop, self.stopped()?) {
            (true, false) => write_new(&path, b"")?,
            (false, true) => fs::remove_file(path)?,
            _ => {}
        }
        Ok(json!({"stopped":self.stopped()?}))
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.stopped()?,
            "Stopped. Inspect status and use resume when ready."
        );
        Ok(())
    }
    pub fn remember(&mut self, note: &str) -> Result<Value> {
        self.check()?;
        clean(note, 240, true)?;
        let notes = self.data["notes"]
            .as_array_mut()
            .context("Invalid notes.")?;
        ensure!(
            notes.len() < 6 && !notes.iter().any(|n| n == note),
            "Duplicate note or memory full. Use forget."
        );
        notes.push(json!(note));
        self.save("remember", &sha(note))?;
        Ok(json!({"notes":self.data["notes"]}))
    }
    pub fn forget(&mut self, index: usize) -> Result<Value> {
        self.check()?;
        let notes = self.data["notes"]
            .as_array_mut()
            .context("Invalid notes.")?;
        ensure!((1..=notes.len()).contains(&index), "Invalid note position.");
        let old = notes.remove(index - 1);
        self.save("forgot", &sha(old.as_str().context("Invalid note.")?))?;
        Ok(json!({"notes":self.data["notes"]}))
    }
    pub fn active(&self) -> Result<Value> {
        let mut active = json!({});
        for (key, i) in self.data["active"]
            .as_object()
            .context("Invalid active skills.")?
        {
            let version = i.as_u64().context("Invalid version.")? as usize;
            if version == 0 {
                continue;
            }
            let skill = &self.data["versions"][key][version - 1];
            let pid = skill["promotion"].as_str().context("Missing promotion.")?;
            let proposal = &self.data["proposals"][pid];
            let mut expected = proposal["candidate"].clone();
            ensure!(
                proposal["state"] == "approved"
                    && expected["key"] == *key
                    && expected["version"] == version
                    && proposal["content_hash"] == digest(&expected),
                "Invalid approved version."
            );
            expected["promotion"] = json!(pid);
            expected["approved_at"] = skill["approved_at"].clone();
            ensure!(&expected == skill, "Altered skill.");
            active[key] = skill.clone();
        }
        Ok(active)
    }
    pub fn context(&self) -> Result<String> {
        Ok(digest(&json!([
            self.active()?,
            self.data["notes"],
            engine_id()
        ])))
    }
}
