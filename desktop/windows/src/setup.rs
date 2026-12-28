//! Installer for a verified, extracted Windows release. No network calls.
//! The parent ZIP digest must be checked before executing this program.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const RELEASE: &str = "KRYZZ-RELEASE.json";
const OWNED: &str = ".kryzz-managed";
const APP: &str = "KryzzEvolution";
const REQUIRED: [&str; 12] = [
    "bin/kryzz.exe",
    "bin/kryzz-desktop.exe",
    "bin/kryzz-desktop.version",
    "core/kryzz/desktop.py",
    "core/kryzz_evolution-0.3.0.dist-info/METADATA",
    "core/kryzz_evolution-0.3.0.dist-info/RECORD",
    "core/kryzz_evolution-0.3.0.dist-info/licenses/LICENSE",
    "runtime/python.exe",
    "runtime/python314._pth",
    "runtime/LICENSE.txt",
    "core/kryzz/__main__.py",
    "core/kryzz/cli.py",
];

fn clean_file(path: &Path) -> Result<fs::Metadata> {
    let md = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if md.file_attributes() & 0x400 != 0 {
            return Err("Reparse point in release or destination".into());
        }
    }
    if md.is_symlink() || !(md.is_dir() || md.is_file()) {
        return Err("Unsafe file type".into());
    }
    Ok(md)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn collect(
    root: &Path,
    dir: &Path,
    actual: &mut BTreeMap<String, String>,
    depth: u8,
) -> Result<()> {
    if depth > 4 || !clean_file(dir)?.is_dir() {
        return Err("Unexpected package directory".into());
    }
    let mut found = false;
    for item in fs::read_dir(dir)? {
        found = true;
        let file = item?.path();
        let md = clean_file(&file)?;
        if md.is_dir() {
            collect(root, &file, actual, depth + 1)?;
            continue;
        }
        if md.len() > 128 * 1024 * 1024 || actual.len() >= 256 {
            return Err("Oversized package".into());
        }
        let name = file
            .strip_prefix(root)?
            .to_str()
            .ok_or("Invalid release name")?
            .replace('\\', "/");
        if name != RELEASE && name != OWNED {
            if ![
                "bin/",
                "runtime/",
                "core/kryzz/",
                "core/kryzz_evolution-0.3.0.dist-info/",
                "notices/",
            ]
            .iter()
            .any(|prefix| name.starts_with(prefix))
            {
                return Err("Unrecognized file in application directory".into());
            }
            actual.insert(name, digest(&fs::read(file)?));
        }
    }
    if !found {
        return Err("Empty directory inside application".into());
    }
    Ok(())
}

struct Package {
    checks: BTreeMap<String, String>,
    version: String,
    manifest: Vec<u8>,
    owned_path: bool,
}

fn verify(root: &Path, managed: bool) -> Result<Package> {
    let mut actual = BTreeMap::new();
    collect(root, root, &mut actual, 0)?;
    let manifest = fs::read(root.join(RELEASE))?;
    let doc: Value = serde_json::from_slice(&manifest)?;
    if doc["schema"] != "kryzz.windows/v1" {
        return Err("Unknown release manifest".into());
    }
    let checks: BTreeMap<String, String> = serde_json::from_value(doc["sha256"].clone())?;
    let version = doc["version"].as_str().ok_or("No version")?.to_owned();
    if version.is_empty()
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        || checks != actual
        || REQUIRED.iter().any(|s| !actual.contains_key(*s))
    {
        return Err("Unexpected, missing or modified package files. Preserve local changes and review them before proceeding.".into());
    }
    if doc["core"] != "0.3.0"
        || doc["desktop"] != "0.3.0"
        || fs::read(root.join("bin/kryzz-desktop.version"))? != b"0.3.0\n"
    {
        return Err("Invalid Kryzz desktop compatibility marker".into());
    }
    let marker = root.join(OWNED);
    let owned_path = if managed {
        match fs::read_to_string(marker)?.as_str() {
            "v1-managed-path" => true,
            "v1-existing-path" => false,
            _ => return Err("Not a managed installation".into()),
        }
    } else if marker.try_exists()? {
        return Err("Expected a pristine portable bundle".into());
    } else {
        false
    };
    Ok(Package {
        checks,
        version,
        manifest,
        owned_path,
    })
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("Invalid package path")?)?;
    let mut f = fs::File::create_new(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}

fn stage(source: &Path, dir: &Path, owned: bool) -> Result<String> {
    let bundle = verify(source, false)?;
    for file in bundle.checks.keys() {
        write_new(&dir.join(file), &fs::read(source.join(file))?)?;
    }
    write_new(&dir.join(RELEASE), &bundle.manifest)?;
    write_new(
        &dir.join(OWNED),
        if owned {
            b"v1-managed-path"
        } else {
            b"v1-existing-path"
        },
    )?;
    let checked = verify(dir, true)?;
    if checked.manifest != bundle.manifest {
        return Err("Staging mismatch".into());
    }
    Ok(checked.version)
}

// Never recursively delete an existing application tree or project data.
fn clear_managed(dir: &Path) -> Result<()> {
    let bundle = verify(dir, true)?;
    let mut dirs = BTreeSet::new();
    for file in bundle.checks.keys() {
        let path = dir.join(file);
        fs::remove_file(&path)?;
        for p in path.ancestors().skip(1).take_while(|p| *p != dir) {
            dirs.insert(p.to_owned());
        }
    }
    for p in dirs.into_iter().rev() {
        fs::remove_dir(p)?
    }
    fs::remove_file(dir.join(OWNED))?;
    fs::remove_file(dir.join(RELEASE))?;
    fs::remove_dir(dir)?;
    Ok(())
}

fn path_edit(
    old: &str,
    bin: &str,
    install: bool,
    previously_added: bool,
) -> Result<(String, bool)> {
    if bin.contains([';', '%', '"', '\0']) || old.contains('\0') {
        return Err("Unsupported user PATH".into());
    }
    let mut entries: Vec<_> = if old.is_empty() {
        Vec::new()
    } else {
        old.split(';').collect()
    };
    let pos = entries.iter().position(|e| {
        e.trim_matches('"')
            .trim_end_matches('\\')
            .eq_ignore_ascii_case(bin)
    });
    let mut added = previously_added;
    if install && pos.is_none() {
        entries.push(bin);
        added = true;
    } else if !install && previously_added {
        if let Some(index) = pos {
            entries.remove(index);
        }
    }
    let new = entries.join(";");
    if new.encode_utf16().count() > 32766 {
        return Err("User PATH would be too long".into());
    }
    Ok((new, added))
}

fn change(
    parent: &Path,
    source: &Path,
    install: bool,
    old_path: &str,
    update_path: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    if !parent.is_absolute() || !clean_file(parent)?.is_dir() {
        return Err("Invalid local application data directory".into());
    }
    let dest = parent.join(APP);
    let previous = parent.join("KryzzEvolution.previous");
    if previous.try_exists()? {
        return Err(
            "Previous installation needs review. Keep both folders until recovery is complete."
                .into(),
        );
    }
    let existing = if dest.try_exists()? {
        Some(verify(&dest, true)?)
    } else {
        None
    };
    if existing.is_none() && !install {
        return Err("No managed installation found".into());
    }
    let bin = dest.join("bin");
    let moved = existing.is_some();
    let (new_path, owned) = path_edit(
        old_path,
        bin.to_str().ok_or("Invalid bin path")?,
        install,
        existing.is_some_and(|p| p.owned_path),
    )?;
    let temp = tempfile::Builder::new()
        .prefix("kryzz-stage-")
        .tempdir_in(parent)?;
    let staged = temp.path().join(APP);
    let version = if install {
        stage(source, &staged, owned)?
    } else {
        String::new()
    };
    if moved != dest.try_exists()? {
        return Err("Destination changed during setup".into());
    }
    if moved {
        fs::rename(&dest, &previous)?
    }
    if install {
        if let Err(e) = fs::rename(&staged, &dest) {
            if moved {
                fs::rename(&previous, &dest)?
            }
            return Err(e.into());
        }
    }
    let updated = (|| -> Result<()> {
        #[cfg(all(windows, not(test)))]
        if install {
            confirm_installed(&dest)?;
        }
        if new_path != old_path {
            update_path(&new_path)?
        }
        Ok(())
    })();
    if let Err(e) = updated {
        if install {
            fs::rename(&dest, &staged)?
        }
        if moved {
            fs::rename(&previous, &dest)?
        }
        return Err(e);
    }
    if moved && clear_managed(&previous).is_err() {
        eprintln!(
            "Installation change complete. Review KryzzEvolution.previous before another update."
        );
    }
    if install {
        println!("Installed Kryzz {version}. Open a new CMD window and run kryzz or kryzz desktop.")
    } else {
        println!("Removed Kryzz. Private project data was preserved.")
    }
    Ok(())
}

// Do not touch PATH until the installed launcher and real v0.3 CLI agree.
// Both commands are metadata queries. Neither starts the GUI or a provider.
#[cfg(all(windows, not(test)))]
fn confirm_installed(dest: &Path) -> Result<()> {
    use std::process::{Command, Stdio};
    let probe = |args: &[&str]| -> Result<Vec<u8>> {
        let mut c = Command::new(dest.join("bin/kryzz.exe"));
        c.current_dir(dest.join("bin"))
            .args(args)
            .stdin(Stdio::null())
            .env_clear();
        for key in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "LOCALAPPDATA",
            "APPDATA",
            "USERPROFILE",
            "HOME",
        ] {
            if let Some(v) = env::var_os(key) {
                c.env(key, v);
            }
        }
        let output = c.output()?;
        if !output.status.success() {
            return Err("Installed Kryzz command failed its checks".into());
        }
        Ok(output.stdout)
    };
    if std::str::from_utf8(&probe(&["--version"])?)?.trim() != "0.3.0" {
        return Err("Installed Kryzz CLI version mismatch".into());
    }
    let check: Value = serde_json::from_slice(&probe(&["--json", "desktop", "--check"])?)?;
    if check["state"] != "installed"
        || check["location"] != "user"
        || check["desktop_version"] != "0.3.0"
        || check["cli_version"] != "0.3.0"
    {
        return Err("Installed desktop check failed".into());
    }
    Ok(())
}

#[cfg(windows)]
fn user_install(source: &Path, install: bool) -> Result<()> {
    use std::{io, path::PathBuf};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ},
        RegKey, RegValue,
    };
    let parent = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing LOCALAPPDATA")?);
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)?;
    let read = || -> io::Result<RegValue> {
        match key.get_raw_value("Path") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(RegValue {
                vtype: REG_EXPAND_SZ,
                bytes: vec![0, 0],
            }),
            r => r,
        }
    };
    let current = read()?;
    if !matches!(current.vtype, REG_SZ | REG_EXPAND_SZ) || current.bytes.len() % 2 != 0 {
        return Err("Unsupported user PATH registry type".into());
    }
    let units: Vec<u16> = current
        .bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let old = String::from_utf16(units.strip_suffix(&[0]).unwrap_or(&units))?;
    change(&parent, source, install, &old, |new| {
        let latest = read()?;
        if latest.bytes != current.bytes || latest.vtype != current.vtype {
            return Err("User PATH changed during setup".into());
        }
        let bytes = new
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        key.set_raw_value(
            "Path",
            &RegValue {
                vtype: current.vtype,
                bytes,
            },
        )?;
        let value: Vec<u16> = "Environment\0".encode_utf16().collect();
        // SAFETY: a synchronous Win32 call with the NUL-terminated string alive
        // for the duration of the call. Windows copies this system message.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                value.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                1000,
                std::ptr::null_mut(),
            );
        }
        Ok(())
    })
}

#[cfg(not(windows))]
fn user_install(_source: &Path, _install: bool) -> Result<()> {
    Err("Install and uninstall are available only on Windows".into())
}

fn run() -> Result<()> {
    let source = env::current_exe()?
        .parent()
        .ok_or("Missing application directory")?
        .join(APP);
    match env::args().nth(1).as_deref() {
        Some("verify") => {
            println!("Verified {}", verify(&source, false)?.version);
            Ok(())
        }
        Some("install") => user_install(&source, true),
        Some("uninstall") => user_install(&source, false),
        _ => Err("Use kryzz-setup.exe verify, install or uninstall".into()),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Kryzz setup stopped. {e}");
        std::process::exit(2)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(root: &Path) -> Result<()> {
        let mut hashes = BTreeMap::new();
        for file in REQUIRED {
            let bytes = if file == "bin/kryzz-desktop.version" {
                b"0.3.0\n".as_slice()
            } else {
                file.as_bytes()
            };
            write_new(&root.join(file), bytes)?;
            hashes.insert(file.to_string(), digest(bytes));
        }
        let doc = serde_json::json!({"schema":"kryzz.windows/v1","sha256":hashes,"version":"0.3.0-test.1","core":"0.3.0","desktop":"0.3.0"});
        write_new(&root.join(RELEASE), &serde_json::to_vec(&doc)?)?;
        Ok(())
    }
    #[test]
    fn install_update_and_uninstall_preserve_project_data() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = tmp.path();
        let source = parent.join("release path");
        let home = parent.join("other/state.sqlite");
        fixture(&source)?;
        write_new(&home, b"private")?;
        let mut user_path = String::new();
        change(parent, &source, true, "A;B", |p| {
            user_path = p.to_owned();
            Ok(())
        })?;
        assert!(user_path.contains("KryzzEvolution"));
        assert!(verify(&parent.join(APP), true)?.owned_path);
        change(parent, &source, true, &user_path, |_| {
            Err("Idempotent update changed PATH".into())
        })?;
        change(parent, &source, false, &user_path, |p| {
            assert_eq!(p, "A;B");
            Ok(())
        })?;
        assert_eq!(fs::read(home)?, b"private");
        assert!(!parent.join(APP).exists());
        Ok(())
    }
    #[test]
    fn failed_path_write_restores_previous_installation() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path();
        let source = p.join("release");
        fixture(&source)?;
        assert!(change(p, &source, true, "", |_| Err("denied".into())).is_err());
        assert!(!p.join(APP).exists());
        change(p, &source, true, "", |_| Ok(()))?;
        assert!(change(p, &source, true, "", |_| Err("denied".into())).is_err());
        verify(&p.join(APP), true)?;
        assert!(!p.join("KryzzEvolution.previous").exists());
        Ok(())
    }
    #[test]
    fn refuses_unknown_files_and_changed_release() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path();
        let source = p.join("release");
        fixture(&source)?;
        change(p, &source, true, "", |_| Ok(()))?;
        let unknown = p.join(APP).join("notes.txt");
        write_new(&unknown, b"user data")?;
        assert!(change(p, &source, false, "", |_| Ok(())).is_err());
        assert_eq!(fs::read(unknown)?, b"user data");
        fs::write(source.join(REQUIRED[0]), b"changed")?;
        assert!(verify(&source, false).is_err());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn rejects_links_even_when_underlying_bytes_match() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path();
        fixture(p)?;
        let file = p.join(REQUIRED[0]);
        let elsewhere = tempfile::tempdir()?;
        let to = elsewhere.path().join("target");
        fs::rename(&file, &to)?;
        std::os::unix::fs::symlink(to, file)?;
        assert!(verify(p, false).is_err());
        Ok(())
    }
    #[test]
    fn never_removes_preexisting_path_entries() -> Result<()> {
        let bin = r"C:\Kryzz\bin";
        let old = r"%SYSTEMROOT%;C:\KRYZZ\bin\;D:\local";
        assert_eq!(path_edit(old, bin, true, false)?, (old.into(), false));
        assert_eq!(path_edit(old, bin, false, false)?.0, old);
        assert!(path_edit(old, "C:;X", true, false).is_err());
        Ok(())
    }
}
