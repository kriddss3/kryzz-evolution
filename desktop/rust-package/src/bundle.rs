use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const RELEASE: &str = "KRYZZ-RUST-RELEASE.json";
pub const APP: &str = "KryzzEvolutionRust";
pub const OWNER: &str = ".kryzz-rust-managed";
pub const SETUP: &str = "kryzz-rust-setup.exe";
#[cfg(feature = "project-pair")]
pub const FILES: [&str; 5] = [
    "bin/kryzz.exe",
    "bin/kryzz-desktop.exe",
    "bin/kryzz-desktop.pair.json",
    "notices/LICENSE",
    "notices/THIRD-PARTY-NOTICES.txt",
];
#[cfg(feature = "project-pair")]
const SCHEMA: &str = "kryzz.rust.windows/v2";
#[cfg(not(feature = "project-pair"))]
const SCHEMA: &str = "kryzz.rust.windows/v1";
#[cfg(not(feature = "project-pair"))]
pub const FILES: [&str; 6] = [
    "bin/kryzz.exe",
    "bin/kryzz-native-engine.exe",
    "bin/kryzz-skills.exe",
    "bin/kryzz-desktop.exe",
    "notices/LICENSE",
    "notices/THIRD-PARTY-NOTICES.txt",
];
const REVIEWED: &str = include_str!("../reviewed-releases.txt");
const LICENSE_SHA: &str = "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4";

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
pub fn clean(path: &Path) -> Result<fs::Metadata> {
    let info = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return Err("Reparse point in release or destination".into());
        }
    }
    if info.is_symlink() || !(info.is_file() || info.is_dir()) {
        return Err("Unsafe file type".into());
    }
    Ok(info)
}
pub fn directory(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Use an absolute local path without parent traversal".into());
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        match path.components().next() {
            Some(Component::Prefix(p))
                if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) => {}
            _ => return Err("Use a local drive".into()),
        }
    }
    for p in path.ancestors() {
        if !clean(p)?.is_dir() {
            return Err("Invalid directory".into());
        }
    }
    Ok(())
}
pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let info = clean(path)?;
    if !info.is_file() || info.len() == 0 || info.len() > limit {
        return Err("Expected a bounded regular file".into());
    }
    Ok(fs::read(path)?)
}
pub fn pe(data: &[u8], subsystem: u16) -> Result<()> {
    let invalid = "Expected an AMD64 PE32+ executable of the correct subsystem";
    if data.len() < 256 || !data.starts_with(b"MZ") {
        return Err(invalid.into());
    }
    let off = u32::from_le_bytes(data[60..64].try_into()?) as usize;
    let p = data.get(off..).filter(|p| p.len() >= 96).ok_or(invalid)?;
    let word = |i| u16::from_le_bytes([p[i], p[i + 1]]);
    if !p.starts_with(b"PE\0\0")
        || word(4) != 0x8664
        || word(6) == 0
        || word(22) & 0x2002 != 2
        || word(24) != 0x20b
        || p[40..44] == [0; 4]
        || word(92) != subsystem
    {
        return Err(invalid.into());
    }
    Ok(())
}

// A restricted SemVer subset. Numeric prerelease parts compare numerically.
#[derive(Eq, PartialEq, Ord, PartialOrd)]
pub struct Version([u32; 3], bool, Vec<Part>);
#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum Part {
    Number(u32),
    Text(String),
}
pub fn parse_version(input: &str) -> Result<Version> {
    let invalid = "Invalid version. Use MAJOR.MINOR.PATCH or add a dotted lowercase prerelease.";
    if input.len() > 64 {
        return Err(invalid.into());
    }
    let (main, pre) = input
        .split_once('-')
        .map_or((input, None), |(a, b)| (a, Some(b)));
    let number = |s: &str| -> Result<u32> {
        if s.is_empty()
            || (s.starts_with('0') && s.len() > 1)
            || !s.bytes().all(|x| x.is_ascii_digit())
        {
            return Err(invalid.into());
        }
        Ok(s.parse()?)
    };
    let n = main.split('.').map(number).collect::<Result<Vec<_>>>()?;
    let mut parts = Vec::new();
    if let Some(pre) = pre {
        for s in pre.split('.') {
            if s.is_empty()
                || !s
                    .bytes()
                    .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit())
            {
                return Err(invalid.into());
            }
            parts.push(if s.bytes().all(|x| x.is_ascii_digit()) {
                Part::Number(number(s)?)
            } else {
                Part::Text(s.into())
            });
        }
    }
    Ok(Version(
        n.try_into().map_err(|_| invalid)?,
        pre.is_none(),
        parts,
    ))
}

#[derive(Copy, Clone, PartialEq)]
pub enum Layout {
    Input,
    Portable,
    Managed,
}
fn entries(path: &Path, expected: &[&str]) -> Result<()> {
    directory(path)?;
    let mut remaining: BTreeSet<_> = expected.iter().copied().collect();
    for item in fs::read_dir(path)? {
        let name = item?.file_name();
        if !remaining.remove(name.to_str().ok_or("Invalid release name")?) {
            return Err("Unexpected item. Preserve local changes before continuing.".into());
        }
    }
    if let Some(missing) = remaining.first() {
        return Err(format!("Missing release component {missing}").into());
    }
    Ok(())
}
pub fn inventory(root: &Path, version: &str, layout: Layout) -> Result<Vec<u8>> {
    parse_version(version)?;
    let mut dirs = vec!["bin", "notices"];
    if layout != Layout::Input {
        dirs.push(RELEASE);
    }
    if layout == Layout::Managed {
        dirs.push(OWNER);
    }
    entries(root, &dirs)?;
    for dir in ["bin", "notices"] {
        let prefix = format!("{dir}/");
        entries(
            &root.join(dir),
            &FILES
                .iter()
                .filter_map(|s| s.strip_prefix(&prefix))
                .collect::<Vec<_>>(),
        )?;
    }
    let mut hashes = BTreeMap::new();
    let mut binaries = BTreeSet::new();
    for name in FILES {
        let data = read(&root.join(name), 128 * 1024 * 1024)?;
        let hash = digest(&data);
        if name.ends_with(".exe") {
            pe(&data, if name.ends_with("-desktop.exe") { 2 } else { 3 })?;
            if !binaries.insert(hash.clone()) {
                return Err("Executables must be distinct builds".into());
            }
        } else if name.ends_with(".pair.json") {
            // Require the same final bytes and version that the sibling launcher will check.
            let binding = serde_json::json!({"schema":"kryzz.desktop-pair/v1","cli_version":version,
                "desktop_version":version,"cli_sha256":hashes["bin/kryzz.exe"],
                "desktop_sha256":hashes["bin/kryzz-desktop.exe"]});
            let expected = format!("{}\n", serde_json::to_string_pretty(&binding)?);
            if data != expected.as_bytes() {
                return Err("Missing or inconsistent desktop pair binding".into());
            }
        } else if name.ends_with("LICENSE") {
            if hash != LICENSE_SHA {
                return Err("Expected the reviewed Apache 2.0 LICENSE bytes".into());
            }
        } else if std::str::from_utf8(&data)?.trim().len() < 1024 || data.contains(&0) {
            return Err("Missing reviewed third-party notice text".into());
        }
        hashes.insert(name, hash);
    }
    let doc = serde_json::json!({"schema":SCHEMA,"target":"x86_64-pc-windows","version":version,"sha256":hashes});
    let mut result = serde_json::to_vec_pretty(&doc)?;
    result.push(b'\n');
    Ok(result)
}
pub struct Bundle {
    pub version: String,
    pub manifest: Vec<u8>,
    pub owns_path: bool,
}
impl Bundle {
    pub fn pin(&self) -> String {
        digest(&self.manifest)
    }
    fn marker(&self, owned: bool) -> String {
        format!("v1 {} {owned}\n", self.pin())
    }
}
pub fn verify(root: &Path, managed: bool) -> Result<Bundle> {
    directory(root)?;
    let manifest = read(&root.join(RELEASE), 4096)?;
    let doc: serde_json::Value = serde_json::from_slice(&manifest)?;
    let version = doc["version"]
        .as_str()
        .ok_or("Incomplete release")?
        .to_owned();
    let layout = if managed {
        Layout::Managed
    } else {
        Layout::Portable
    };
    if manifest != inventory(root, &version, layout)? {
        return Err("Unknown, noncanonical or modified release".into());
    }
    let mut bundle = Bundle {
        version,
        manifest,
        owns_path: false,
    };
    if managed {
        let bytes = read(&root.join(OWNER), 128)?;
        if bytes == bundle.marker(true).as_bytes() {
            bundle.owns_path = true;
        } else if bytes != bundle.marker(false).as_bytes() {
            return Err("Unexpected managed installation marker".into());
        }
    }
    Ok(bundle)
}
pub fn authorize(bundle: &Bundle, list: &str) -> Result<()> {
    if bundle.version == "0.3.0-rust.1" {
        return Err(
            "Blocked. The first Rust preview lacks native desktop launch and library routing."
                .into(),
        );
    }
    let exact = format!("{} {}", bundle.version, bundle.pin());
    if !list.lines().any(|line| line == exact) {
        return Err(
            "No reviewed GUI and CLI pairing for this payload. See reviewed-releases.txt.".into(),
        );
    }
    Ok(())
}
pub fn approved(root: &Path) -> Result<Bundle> {
    let bundle = verify(root, false)?;
    authorize(&bundle, REVIEWED)?;
    Ok(bundle)
}

// Fixed names only. No manifest-supplied paths are used to read, write or delete files.
pub fn stage(source: &Path, root: &Path, bundle: &Bundle, managed: Option<bool>) -> Result<()> {
    fs::create_dir(root)?;
    for dir in ["bin", "notices"] {
        fs::create_dir(root.join(dir))?;
    }
    for name in FILES {
        write_new(
            &root.join(name),
            &read(&source.join(name), 128 * 1024 * 1024)?,
        )?;
    }
    write_new(&root.join(RELEASE), &bundle.manifest)?;
    if let Some(owns) = managed {
        write_new(&root.join(OWNER), bundle.marker(owns).as_bytes())?;
    }
    if verify(root, managed.is_some())?.manifest != bundle.manifest {
        return Err("Staging mismatch".into());
    }
    Ok(())
}
