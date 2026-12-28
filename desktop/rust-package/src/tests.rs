//! Structural fixtures are inert header bytes. Tests never launch them.
//! All changes occur inside a temporary directory with an in-memory PATH.
use crate::{
    bundle::*,
    install::{change, Action},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn header(tag: u8, gui: bool) -> Vec<u8> {
    let mut b = vec![0; 320];
    b[..2].copy_from_slice(b"MZ");
    b[60] = 128;
    b[128..132].copy_from_slice(b"PE\0\0");
    for (offset, value) in [
        (4, 0x8664u16),
        (6, 1),
        (22, 2),
        (24, 0x20b),
        (40, 1),
        (92, if gui { 2 } else { 3 }),
    ] {
        b[128 + offset..130 + offset].copy_from_slice(&value.to_le_bytes());
    }
    b[300] = tag;
    b
}
#[cfg(feature = "project-pair")]
fn write_pair(root: &Path, version: &str) -> Result<()> {
    let pair = serde_json::json!({"schema":"kryzz.desktop-pair/v1","cli_version":version,
        "desktop_version":version,"cli_sha256":digest(&fs::read(root.join(FILES[0]))?),
        "desktop_sha256":digest(&fs::read(root.join(FILES[1]))?)});
    fs::write(
        root.join(FILES[2]),
        format!("{}\n", serde_json::to_string_pretty(&pair)?),
    )?;
    Ok(())
}
fn fixture(parent: &Path, name: &str, version: &str) -> Result<PathBuf> {
    let source = parent.join(name);
    fs::create_dir_all(source.join("bin"))?;
    fs::create_dir(source.join("notices"))?;
    for (i, file) in FILES.iter().filter(|f| f.ends_with(".exe")).enumerate() {
        write_new(
            &source.join(file),
            &header(i as u8, file.ends_with("-desktop.exe")),
        )?;
    }
    #[cfg(feature = "project-pair")]
    write_pair(&source, version)?;
    write_new(
        &source.join("notices/LICENSE"),
        include_bytes!("../../LICENSE"),
    )?;
    write_new(
        &source.join("notices/THIRD-PARTY-NOTICES.txt"),
        &[b'n'; 1100],
    )?;
    let bytes = inventory(&source, version, Layout::Input)?;
    write_new(&source.join(RELEASE), &bytes)?;
    Ok(source)
}
fn simulate(root: &Path, source: &Path, action: Action, path: &mut String) -> Result<()> {
    let old = path.clone();
    change(
        root,
        source,
        action,
        &old,
        |p| verify(p, false),
        |_, _| Ok(()),
        |next| {
            *path = next.to_owned();
            Ok(())
        },
    )
}

#[test]
fn review_pin_and_compatibility_are_both_required() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let cli = fixture(root, "first", "0.3.0-rust.1")?;
    let old = verify(&cli, false)?;
    assert!(authorize(&old, &format!("{} {}", old.version, old.pin())).is_err());
    let candidate = fixture(root, "candidate", "1.2.3")?;
    let bundle = verify(&candidate, false)?;
    assert!(approved(&candidate).is_err());
    assert!(authorize(&bundle, &format!("1.2.4 {}", bundle.pin())).is_err());
    assert!(authorize(&bundle, &format!("1.2.3 {}", old.pin())).is_err());
    authorize(&bundle, &format!("1.2.3 {}", bundle.pin()))?;
    let target = root.join("out");
    assert!(
        crate::package::build(&candidate, &bundle.pin(), &target, &root.join("absent")).is_err()
    );
    assert!(!target.exists());
    Ok(())
}

#[test]
fn install_update_rollback_and_uninstall_preserve_other_app_and_projects() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let a = fixture(p, "release a", "1.2.0-rc.2")?;
    let b = fixture(p, "release b", "1.2.0-rc.10")?;
    fs::create_dir(p.join("KryzzEvolution"))?;
    let legacy = p.join("KryzzEvolution/data");
    write_new(&legacy, b"legacy")?;
    fs::create_dir(p.join(".kryzz-evolution"))?;
    let db = p.join(".kryzz-evolution/legacy.sqlite");
    write_new(&db, b"prior database")?;
    let state = p.join("native-state.json");
    write_new(&state, b"private project")?;
    let mut path = "A;B".to_owned();
    simulate(p, &a, Action::Install, &mut path)?;
    assert!(path.starts_with(p.join(APP).join("bin").to_str().unwrap()));
    assert!(verify(&p.join(APP), true)?.owns_path);
    simulate(p, &a, Action::Install, &mut path)?;
    simulate(p, &b, Action::Install, &mut path)?;
    assert!(simulate(p, &a, Action::Install, &mut path).is_err());
    assert_eq!(verify(&p.join(APP), true)?.version, "1.2.0-rc.10");
    simulate(p, &a, Action::Rollback, &mut path)?;
    assert_eq!(verify(&p.join(APP), true)?.version, "1.2.0-rc.2");
    assert!(simulate(p, &b, Action::Rollback, &mut path).is_err());
    simulate(p, &a, Action::Uninstall, &mut path)?;
    assert_eq!(path, "A;B");
    assert!(!p.join(APP).exists());
    assert_eq!(fs::read(legacy)?, b"legacy");
    assert_eq!(fs::read(state)?, b"private project");
    assert_eq!(fs::read(db)?, b"prior database");
    Ok(())
}

#[test]
fn probe_or_registry_failure_restores_original_tree() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let a = fixture(p, "first", "1.0.0")?;
    let b = fixture(p, "second", "1.1.0")?;
    let authenticate = |p: &Path| verify(p, false);
    let fail = |_: &str| -> Result<()> { Err("Registry write failed".into()) };
    assert!(change(
        p,
        &a,
        Action::Install,
        "",
        authenticate,
        |_, _| Ok(()),
        fail
    )
    .is_err());
    assert!(!p.join(APP).exists());
    let mut path = String::new();
    simulate(p, &a, Action::Install, &mut path)?;
    assert!(change(
        p,
        &b,
        Action::Install,
        "",
        authenticate,
        |_, _| Err("Probe failed".into()),
        |_| panic!("wrote PATH before probe")
    )
    .is_err());
    assert_eq!(verify(&p.join(APP), true)?.version, "1.0.0");
    assert!(change(
        p,
        &b,
        Action::Install,
        "",
        authenticate,
        |_, _| Ok(()),
        fail
    )
    .is_err());
    assert!(change(
        p,
        &b,
        Action::Uninstall,
        &path,
        authenticate,
        |_, _| Ok(()),
        fail
    )
    .is_err());
    assert_eq!(verify(&p.join(APP), true)?.version, "1.0.0");
    assert!(!p.join("KryzzEvolutionRust.previous").exists());
    Ok(())
}

#[test]
fn rejects_corrupt_or_extraneous_installation_data() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let source = fixture(p, "bundle", "1.0.0")?;
    let mut path = String::new();
    simulate(p, &source, Action::Install, &mut path)?;
    let old_path = path.clone();
    let note = p.join(APP).join("bin/private-notes.txt");
    write_new(&note, b"unknown data")?;
    assert!(simulate(p, &source, Action::Uninstall, &mut path).is_err());
    assert_eq!(fs::read(note)?, b"unknown data");
    assert_eq!(path, old_path);
    fs::write(source.join(FILES[0]), header(99, false))?;
    assert!(verify(&source, false).is_err());
    Ok(())
}

#[test]
fn blocks_unknown_marker_recovery_and_version_reuse() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let a = fixture(p, "original", "1.0.0")?;
    let b = fixture(p, "mutated", "1.0.0")?;
    fs::write(b.join(FILES[0]), header(125, false))?;
    #[cfg(feature = "project-pair")]
    write_pair(&b, "1.0.0")?;
    fs::write(b.join(RELEASE), inventory(&b, "1.0.0", Layout::Portable)?)?;
    let mut path = String::new();
    simulate(p, &a, Action::Install, &mut path)?;
    assert!(simulate(p, &b, Action::Install, &mut path).is_err());
    fs::write(p.join(APP).join(OWNER), b"unmanaged")?;
    assert!(simulate(p, &a, Action::Uninstall, &mut path).is_err());
    Ok(())
}

#[test]
fn blocks_incomplete_payload_and_duplicate_or_traversal_keys() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let folder = fixture(p, "bundle", "1.0.0")?;
    let original = fs::read_to_string(folder.join(RELEASE))?;
    for changed in [
        original.replacen('{', "{\"version\":\"1.0.0\",", 1),
        original.replace(FILES[0], "../kryzz.exe"),
    ] {
        fs::write(folder.join(RELEASE), changed)?;
        assert!(verify(&folder, false).is_err());
    }
    fs::write(folder.join(RELEASE), original)?;
    fs::remove_file(folder.join(FILES[1]))?;
    assert!(verify(&folder, false).is_err());
    Ok(())
}

#[test]
fn unsupported_pe_and_version_inputs_stay_blocked() -> Result<()> {
    assert!(parse_version("1.0.0")? > parse_version("1.0.0-rc.999")?);
    for s in [
        "v1.0.0",
        "01.2.3",
        "1",
        "1.2.3-",
        "1.2.3-rc..4",
        "1.2.3-rc.02",
        "1.0.0 & run",
        "../x",
    ] {
        assert!(parse_version(s).is_err());
    }
    let good = header(0, false);
    pe(&good, 3)?;
    assert!(pe(&good, 2).is_err());
    assert!(pe(&good[..128], 3).is_err());
    for i in [60, 128, 132, 134, 150, 152, 168, 220] {
        let mut changed = good.clone();
        changed[i] = 0;
        assert!(pe(&changed, 3).is_err());
    }
    Ok(())
}

#[test]
fn interrupted_setup_is_never_overwritten() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let source = fixture(p, "bundle", "1.0.0")?;
    for name in ["KryzzEvolutionRust.previous", "KryzzEvolutionRust.setup"] {
        let interrupted = p.join(name);
        fs::create_dir(&interrupted)?;
        assert!(simulate(p, &source, Action::Install, &mut String::new()).is_err());
        assert!(interrupted.exists());
        fs::remove_dir(interrupted)?;
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_and_linked_ancestors_are_rejected() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let source = fixture(p, "bundle", "1.0.0")?;
    std::os::unix::fs::symlink(&source, p.join("alias"))?;
    assert!(verify(&p.join("alias"), false).is_err());
    let original = source.join(FILES[2]);
    fs::rename(&original, p.join("elsewhere"))?;
    std::os::unix::fs::symlink(p.join("elsewhere"), original)?;
    assert!(verify(&source, false).is_err());
    Ok(())
}

#[test]
fn output_uses_exact_inventory_and_pins_the_outer_zip() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let work = tmp.path();
    let root = fixture(work, APP, "1.2.3")?;
    write_new(&work.join(SETUP), &header(50, false))?;
    write_new(&work.join("excluded.txt"), b"do not package this")?;
    let out = work.join("dist");
    crate::package::write_artifacts(work, verify(&root, false)?, &work.join(SETUP), &out)?;
    let name = "Kryzz-Rust-1.2.3-windows-x64.zip";
    let bytes = fs::read(out.join(name))?;
    let sha = digest(&bytes);
    let sums = fs::read_to_string(out.join("SHA256SUMS"))?;
    assert_eq!(sums, format!("{sha}  {name}\r\n"));
    for action in ["install", "uninstall", "rollback"] {
        let text = fs::read_to_string(out.join(format!("{action}-local.txt")))?;
        assert!(
            text.contains(&sha)
                && text.contains(name)
                && text.contains(&format!("'{SETUP}') {action};"))
        );
    }
    // Read local headers and validate the stored bytes independently of the writer.
    let mut expected = std::collections::BTreeMap::new();
    for file in FILES.into_iter().chain([RELEASE]) {
        expected.insert(format!("{APP}/{file}"), fs::read(root.join(file))?);
    }
    expected.insert(SETUP.to_owned(), fs::read(work.join(SETUP))?);
    for (name, data) in [
        ("install.cmd", include_str!("../install.cmd")),
        ("README.txt", include_str!("../USAGE.txt")),
    ] {
        expected.insert(
            name.into(),
            data.replace("\r\n", "\n")
                .replace('\n', "\r\n")
                .into_bytes(),
        );
    }
    let mut body = bytes.as_slice();
    while body.starts_with(b"PK\x03\x04") {
        let len = u32::from_le_bytes(body[18..22].try_into()?) as usize;
        let n = u16::from_le_bytes(body[26..28].try_into()?) as usize;
        let name = std::str::from_utf8(&body[30..30 + n])?;
        let content = &body[30 + n..30 + n + len];
        assert_eq!(expected.remove(name).unwrap(), content);
        assert_eq!(
            u32::from_le_bytes(body[14..18].try_into()?),
            crc32fast::hash(content)
        );
        body = &body[30 + n + len..];
    }
    assert!(expected.is_empty() && body.starts_with(b"PK\x01\x02"));
    Ok(())
}

#[cfg(feature = "project-pair")]
#[test]
fn rejects_inconsistent_project_pair_even_during_inventory() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = fixture(tmp.path(), "pair", "1.1.0")?;
    write_pair(&root, "1.1.1")?;
    assert!(inventory(&root, "1.1.0", Layout::Portable).is_err());
    write_pair(&root, "1.1.0")?;
    fs::write(root.join(FILES[0]), header(88, false))?;
    assert!(inventory(&root, "1.1.0", Layout::Portable).is_err());
    write_pair(&root, "1.1.0")?;
    fs::write(root.join(FILES[1]), header(89, true))?;
    assert!(inventory(&root, "1.1.0", Layout::Portable).is_err());
    Ok(())
}
