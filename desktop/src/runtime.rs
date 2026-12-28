//! Executable pairing and explicit backend selection. No PATH search, script
//! launch or package fallback on the Rust path. The caller supplies an
//! independently verified binary digest or installs a verified joint archive.
use crate::{
    bridge::{link, Cli, Result},
    Options,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

pub const RUST_VERSION: &str = "0.3.0-rust.1";
pub const MISSING: &str = concat!(
    "Rust preview unavailable. Start with --rust-cli ABSOLUTE_PATH ",
    "and --rust-sha256 VERIFIED_DIGEST."
);
const INVALID: &str = "Rust executable failed verification. Check the path, package and SHA-256.";
const PACKAGE: &str =
    "The native package is incomplete or unverified. Restore the verified release.";
const MANIFEST: &str = "KRYZZ-RUST-RELEASE.json";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Core {
    Rust,
    Legacy,
}
impl Core {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust preview",
            Self::Legacy => "Python legacy",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Binding {
    pub path: PathBuf,
    pub sha256: String,
}
#[derive(Default, Clone, Debug)]
pub enum Runtime {
    #[default]
    Legacy,
    Rust(Result<Binding>),
}

pub fn valid_digest(v: &str) -> bool {
    v.len() == 64
        && v.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn private_path(p: &Path) -> bool {
    let s = p.to_string_lossy();
    if !p.is_absolute()
        || s.starts_with("//")
        || s.starts_with("\\\\")
        || s.chars().any(char::is_control)
        || p.components().any(|x| matches!(x, Component::ParentDir))
        || p.ancestors().any(link)
    {
        return false;
    }
    #[cfg(windows)]
    for part in p.components() {
        if let Component::Normal(v) = part {
            let name = v.to_string_lossy();
            if name.contains(':') || name.ends_with([' ', '.']) {
                return false;
            }
        }
    }
    true
}
pub(crate) fn verify_file(path: &Path, pin: &str, executable: bool) -> Result<()> {
    if !valid_digest(pin) || !private_path(path) {
        return Err(INVALID.into());
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| INVALID)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 256 * 1024 * 1024 {
        return Err(INVALID.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.mode() & 0o022 != 0 || (executable && metadata.mode() & 0o111 == 0) {
            return Err(INVALID.into());
        }
    }
    let mut f = fs::File::open(path).map_err(|_| INVALID)?;
    let mut prefix = [0u8; 4];
    f.read_exact(&mut prefix).map_err(|_| INVALID)?;
    if executable {
        #[cfg(target_os = "linux")]
        if prefix != *b"\x7FELF" {
            return Err(INVALID.into());
        }
        #[cfg(windows)]
        if &prefix[..2] != b"MZ" {
            return Err(INVALID.into());
        }
        if prefix.starts_with(b"#!") {
            return Err(INVALID.into());
        }
    }
    let mut h = Sha256::new();
    h.update(prefix);
    let n = io::copy(&mut f.take(metadata.len() - 4 + 1), &mut h).map_err(|_| INVALID)?;
    if n + 4 != metadata.len() || format!("{:x}", h.finalize()) != pin {
        return Err(INVALID.into());
    }
    Ok(())
}
impl Binding {
    pub fn new(path: PathBuf, sha256: String) -> Result<Self> {
        let name = if cfg!(windows) { "kryzz.exe" } else { "kryzz" };
        if path.file_name().is_none_or(|f| f != name)
            || !valid_digest(&sha256)
            || !private_path(&path)
        {
            return Err(INVALID.into());
        }
        Ok(Self { path, sha256 })
    }
    pub fn checked(&self) -> Result<&Path> {
        verify_file(&self.path, &self.sha256, true)?;
        Ok(&self.path)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    schema: String,
    target: String,
    version: String,
    sha256: BTreeMap<String, String>,
}
fn packaged(exe: &Path) -> Result<Binding> {
    let base = exe.parent().and_then(Path::parent).ok_or(PACKAGE)?;
    let file = base.join(MANIFEST);
    if !private_path(&file) || !file.is_file() || exe != base.join("bin/kryzz-desktop.exe") {
        return Err(PACKAGE.into());
    }
    let mut bytes = Vec::new();
    fs::File::open(&file)
        .and_then(|f| f.take(16385).read_to_end(&mut bytes))
        .map_err(|_| PACKAGE)?;
    if bytes.len() > 16384 {
        return Err(PACKAGE.into());
    }
    let p: Package = serde_json::from_slice(&bytes).map_err(|_| PACKAGE)?;
    // Windows uses the two signed-off binaries. Skills are linked into each.
    // The native-engine companion runs only on Linux.
    let paths = [
        "bin/kryzz.exe",
        "bin/kryzz-desktop.exe",
        "bin/kryzz-desktop.pair.json",
        "notices/LICENSE",
        "notices/THIRD-PARTY-NOTICES.txt",
    ];
    if p.schema != "kryzz.rust.windows/v2"
        || p.target != "x86_64-pc-windows"
        || p.version != env!("CARGO_PKG_VERSION")
        || p.version != crate::job::RUST_RELEASE
        || p.sha256.len() != paths.len()
    {
        return Err(PACKAGE.into());
    }
    for name in paths {
        verify_file(
            &base.join(name),
            p.sha256.get(name).ok_or(PACKAGE)?,
            name.ends_with(".exe"),
        )?;
    }
    let reviewed = crate::paired::direct()?;
    if reviewed.path != base.join("bin/kryzz.exe") || reviewed.sha256 != p.sha256["bin/kryzz.exe"] {
        return Err(PACKAGE.into());
    }
    Ok(reviewed)
}

/// Remember the configured pair while switching between two independent homes.
/// An explicit Rust selection with no working pair stays visibly blocked.
pub struct Cores {
    native: Result<Binding>,
    rust_home: PathBuf,
    legacy_root: Option<PathBuf>,
    pub primary: Core,
    pub packaged: bool,
}
impl Cores {
    pub fn from_options(o: &Options) -> Self {
        let exe = env::current_exe().ok();
        let packaged_here = exe
            .as_deref()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .is_some_and(|base| base.join(MANIFEST).symlink_metadata().is_ok());
        let default = if packaged_here
            || o.rust_cli.is_some()
            || o.rust_sha256.is_some()
            || o.rust_home.is_some()
        {
            Core::Rust
        } else {
            Core::Legacy
        };
        let native = match (&o.rust_cli, &o.rust_sha256) {
            (path, digest) if packaged_here => {
                packaged(exe.as_deref().unwrap()).and_then(|binding| {
                    if path.as_ref().is_some_and(|p| *p != binding.path)
                        || digest.as_ref().is_some_and(|pin| *pin != binding.sha256)
                    {
                        return Err("A paired installation accepts only its own CLI.".into());
                    }
                    Ok(binding)
                })
            }
            (Some(path), Some(digest)) if !packaged_here => {
                Binding::new(path.clone(), digest.clone())
            }
            _ => Err(MISSING.into()),
        };
        let rust_home = o
            .rust_home
            .clone()
            .or_else(|| env::home_dir().map(|p| p.join(".kryzz-native")))
            .unwrap_or_default();
        Self {
            native,
            rust_home,
            legacy_root: o.root.clone(),
            primary: if packaged_here {
                Core::Rust
            } else {
                o.core.unwrap_or(default)
            },
            packaged: packaged_here,
        }
    }
    pub fn select(&self, core: Core, project: String) -> Cli {
        match core {
            Core::Legacy if !self.packaged => Cli::new(self.legacy_root.clone(), project),
            _ => Cli {
                home: self.rust_home.clone(),
                project,
                root: None,
                runtime: Runtime::Rust(self.native.clone()),
            },
        }
    }
    pub fn paired(&self) -> bool {
        self.native.is_ok()
    }
}
impl Cli {
    pub fn core(&self) -> Core {
        match self.runtime {
            Runtime::Rust(_) => Core::Rust,
            Runtime::Legacy => Core::Legacy,
        }
    }
    pub fn is_native(&self) -> bool {
        self.core() == Core::Rust
    }
    pub fn binding(&self) -> Result<&Binding> {
        match &self.runtime {
            Runtime::Rust(b) => b.as_ref().map_err(Clone::clone),
            _ => Err(MISSING.into()),
        }
    }
    pub fn check_separation(&self) -> Result<()> {
        if !private_path(&self.home) {
            return Err("Choose an absolute local state directory without redirects.".into());
        }
        let folder = self.home.join(format!("project-{}", self.project));
        if self.is_native() {
            let b = self.binding()?;
            if b.path.starts_with(&self.home)
                || b.path.parent().is_none_or(|p| self.home.starts_with(p))
            {
                return Err(
                    "Keep the native state directory separate from the executable directory."
                        .into(),
                );
            }
            if [
                "state.sqlite",
                "state.sqlite-wal",
                "state.sqlite-shm",
                "state.sqlite-journal",
            ]
            .iter()
            .any(|f| folder.join(f).symlink_metadata().is_ok())
            {
                return Err("This is a legacy project. Select a separate native project.".into());
            }
        } else if ["native-state.json", "native.lock"]
            .iter()
            .any(|f| folder.join(f).symlink_metadata().is_ok())
        {
            return Err("This is a native project. Select a separate legacy project.".into());
        }
        Ok(())
    }
}
