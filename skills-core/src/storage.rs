use crate::{hash, Journal, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const MAX_BYTES: usize = 2_000_000;
const PATH_ERROR: &str =
    "Choose a private local path without links, junctions or parent traversal.";
const IO_ERROR: &str = "Skill library unavailable. Check storage and permissions.";
const INVALID: &str = "Registry is damaged or incompatible. Restore a verified private backup.";

#[cfg(windows)]
fn linked(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn linked(md: &fs::Metadata) -> bool {
    md.is_symlink()
}

pub(crate) fn verify_path(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || path.components().any(|c| matches!(c, Component::ParentDir))
        || path.to_string_lossy().starts_with("\\\\")
        || path.to_string_lossy().starts_with("//")
    {
        return Err(PATH_ERROR.into());
    }
    #[cfg(windows)]
    for part in path.components() {
        if let Component::Normal(name) = part {
            let name = name.to_string_lossy();
            if name.contains(':') || name.ends_with([' ', '.']) {
                return Err(PATH_ERROR.into());
            }
        }
    }
    for p in path.ancestors() {
        match fs::symlink_metadata(p) {
            Ok(md) => {
                if linked(&md) {
                    return Err(PATH_ERROR.into());
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    if md.is_file() && md.nlink() != 1 {
                        return Err(PATH_ERROR.into());
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(PATH_ERROR.into()),
        }
    }
    Ok(())
}
pub(crate) fn small_file(path: &Path, limit: usize) -> Result<Vec<u8>> {
    verify_path(path)?;
    let info = fs::symlink_metadata(path).map_err(|_| "Expected a small local file.")?;
    if !info.is_file() || info.len() > limit as u64 {
        return Err("Expected a small regular file.".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| IO_ERROR)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| IO_ERROR)?;
    if bytes.len() > limit {
        return Err("Input too large.".into());
    }
    Ok(bytes)
}
fn folder(p: &Path) -> Result<()> {
    verify_path(p)?;
    let mut d = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        d.mode(0o700);
    }
    d.recursive(true).create(p).map_err(|_| IO_ERROR)?;
    verify_path(p)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(p).map_err(|_| IO_ERROR)?.permissions().mode() & 0o077 != 0 {
            return Err("Use a private skill-library directory (owner only).".into());
        }
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileData {
    schema: String,
    sha256: String,
    journal: Journal,
}

/// The lock covers only local reads and the atomic write. Network and user
/// decisions always happen outside this section.
pub(crate) struct Store {
    pub inbox: PathBuf,
    path: PathBuf,
    guard: File,
}
impl Drop for Store {
    fn drop(&mut self) {
        // Release explicitly even when a concurrent child is between fork and exec.
        let _ = self.guard.unlock();
    }
}
impl Store {
    pub fn open(base: &Path) -> Result<Self> {
        let dir = base.join("skill-library");
        let inbox = dir.join("inbox");
        folder(&dir)?;
        folder(&inbox)?;
        let lock = dir.join("writer.lock");
        verify_path(&lock)?;
        if lock.exists() && !lock.is_file() {
            return Err(PATH_ERROR.into());
        }
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)
            .map_err(|_| IO_ERROR)?;
        for attempt in 0..=10 {
            match guard.try_lock() {
                Ok(()) => break,
                Err(std::fs::TryLockError::WouldBlock) if attempt < 10 => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    return Err("Library busy. Refresh and retry.".into())
                }
                Err(_) => return Err(IO_ERROR.into()),
            }
        }
        let path = dir.join("catalog-v1.json");
        verify_path(&path)?;
        Ok(Self { inbox, path, guard })
    }
    pub fn load(&self) -> Result<Option<Journal>> {
        if !self.path.try_exists().map_err(|_| IO_ERROR)? {
            return Ok(None);
        }
        let bytes = small_file(&self.path, MAX_BYTES)?;
        let f: FileData = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        let encoded = serde_json::to_vec(&f.journal).map_err(|_| INVALID)?;
        if f.schema != "kryzz.library-storage/v1" || hash(encoded) != f.sha256 {
            return Err(INVALID.into());
        }
        Ok(Some(f.journal))
    }
    pub fn save(&self, journal: &Journal) -> Result<()> {
        let data = FileData {
            schema: "kryzz.library-storage/v1".into(),
            sha256: hash(serde_json::to_vec(journal).map_err(|_| INVALID)?),
            journal: journal.clone(),
        };
        let bytes = serde_json::to_vec(&data).map_err(|_| INVALID)?;
        if bytes.len() > MAX_BYTES {
            return Err("Library size limit reached. Remove unused local references.".into());
        }
        let mut temp = tempfile::NamedTempFile::new_in(self.path.parent().ok_or(IO_ERROR)?)
            .map_err(|_| IO_ERROR)?;
        temp.write_all(&bytes).map_err(|_| IO_ERROR)?;
        temp.as_file().sync_all().map_err(|_| IO_ERROR)?;
        verify_path(&self.path)?;
        temp.persist(&self.path).map_err(|_| IO_ERROR)?;
        #[cfg(unix)]
        if let Some(dir) = self.path.parent() {
            File::open(dir)
                .and_then(|d| d.sync_all())
                .map_err(|_| IO_ERROR)?;
        }
        Ok(())
    }
}
