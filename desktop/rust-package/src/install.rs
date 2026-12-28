use crate::bundle::*;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Install,
    Rollback,
    Uninstall,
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
        entries.insert(0, bin);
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

struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

fn clear_previous(root: &Path, previous: &Bundle) -> Result<()> {
    if verify(root, true)?.manifest != previous.manifest {
        return Err("Previous installation changed".into());
    }
    for file in FILES {
        fs::remove_file(root.join(file))?;
    }
    for dir in ["bin", "notices"] {
        fs::remove_dir(root.join(dir))?;
    }
    fs::remove_file(root.join(OWNER))?;
    fs::remove_file(root.join(RELEASE))?;
    fs::remove_dir(root)?;
    Ok(())
}

pub fn change(
    parent: &Path,
    source: &Path,
    action: Action,
    old_path: &str,
    authenticate: impl FnOnce(&Path) -> Result<Bundle>,
    probe: impl FnOnce(&Path, &Bundle) -> Result<()>,
    write_path: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    directory(parent)?;
    let lock = parent.join("KryzzEvolutionRust.setup");
    fs::create_dir(&lock)
        .map_err(|_| "Setup lock unavailable. Check for an active or interrupted install.")?;
    let _lock = Lock(lock);
    let dest = parent.join(APP);
    let previous = parent.join("KryzzEvolutionRust.previous");
    if previous.try_exists()? {
        return Err(
            "Review the interrupted transaction in KryzzEvolutionRust.previous first.".into(),
        );
    }
    let prior = if dest.try_exists()? {
        Some(verify(&dest, true)?)
    } else {
        None
    };
    if prior.is_none() && action != Action::Install {
        return Err("No managed installation found".into());
    }
    let installing = action != Action::Uninstall;
    let (next_path, owns) = path_edit(
        old_path,
        dest.join("bin")
            .to_str()
            .ok_or("Non-Unicode bin directory")?,
        installing,
        prior.as_ref().is_some_and(|b| b.owns_path),
    )?;
    let temp = tempfile::Builder::new()
        .prefix("kryzz-rust-stage-")
        .tempdir_in(parent)?;
    let staged = temp.path().join(APP);
    let next = if installing {
        let candidate = authenticate(source)?;
        if let Some(old) = &prior {
            let old_v = parse_version(&old.version)?;
            let next_v = parse_version(&candidate.version)?;
            if (old_v > next_v) != (action == Action::Rollback) {
                return Err(
                    "Use rollback only with an earlier reviewed release, install otherwise.".into(),
                );
            }
            if old_v == next_v && candidate.manifest != old.manifest {
                return Err("A changed release requires a new version".into());
            }
        }
        stage(source, &staged, &candidate, Some(owns))?;
        Some(candidate)
    } else {
        None
    };
    if let Some(old) = &prior {
        if verify(&dest, true)?.manifest != old.manifest {
            return Err("Destination changed during setup".into());
        }
        fs::rename(&dest, &previous)?;
    } else if dest.try_exists()? {
        return Err("Destination appeared during setup".into());
    }
    let mut promoted = false;
    let result = (|| -> Result<()> {
        if let Some(next) = &next {
            fs::rename(&staged, &dest)?;
            promoted = true;
            if verify(&dest, true)?.manifest != next.manifest {
                return Err("Installation mismatch".into());
            }
            probe(&dest, next)?;
            if verify(&dest, true)?.manifest != next.manifest {
                return Err("Installed files changed during checks".into());
            }
        }
        if next_path != old_path {
            write_path(&next_path)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        if promoted {
            fs::rename(&dest, &staged)?;
        }
        if prior.is_some() {
            fs::rename(&previous, &dest)?;
        }
        return Err(e);
    }
    if let Some(old) = prior {
        if clear_previous(&previous, &old).is_err() {
            eprintln!("Change complete. Preserve and review KryzzEvolutionRust.previous before another update.");
        }
    }
    if let Some(installed) = next {
        println!("Installed native Kryzz {}. Open a new CMD and run where.exe kryzz to check precedence.",installed.version);
    } else {
        println!("Removed native Kryzz. Project data is unchanged.");
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn user_path_respects_ownership_and_registry_contents() -> Result<()> {
    let bin = r"C:\KryzzEvolutionRust\bin";
    let existing = r#"%LOCALAPPDATA%\other;"C:\KRYZZEVOLUTIONRUST\bin\";D:\old"#;
    assert_eq!(
        path_edit(existing, bin, true, false)?,
        (existing.into(), false)
    );
    assert_eq!(path_edit(existing, bin, false, false)?.0, existing);
    let raw = "A;;B;%TEST%;";
    let (added, own) = path_edit(raw, bin, true, false)?;
    assert!(own);
    assert_eq!(added, format!("{bin};{raw}"));
    assert_eq!(path_edit(&added, bin, false, true)?.0, raw);
    assert!(path_edit(raw, "bad;bin", true, false).is_err());
    assert!(path_edit(&"a".repeat(32766), bin, true, false).is_err());
    Ok(())
}
