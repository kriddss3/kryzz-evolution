//! Metadata-only checks of a pinned bundle. No provider or real project is opened.
use crate::bundle::*;
use serde_json::Value;
use std::path::Path;

#[cfg(not(feature = "project-pair"))]
fn receipts(
    version: &str,
    cli: &str,
    engine: &str,
    skills: &str,
    desktop: &str,
    native: &str,
    routed: &str,
) -> Result<()> {
    if cli.trim() != version {
        return Err("Native CLI does not match reviewed release version".into());
    }
    parse_version(
        engine
            .trim()
            .strip_prefix("kryzz-native-engine ")
            .unwrap_or(engine.trim()),
    )?;
    parse_version(
        skills
            .trim()
            .strip_prefix("kryzz-skills ")
            .unwrap_or(skills.trim()),
    )?;
    let check: Value = serde_json::from_str(desktop)?;
    if check["state"] != "installed"
        || check["cli_version"] != version
        || check["desktop_version"] != version
    {
        return Err("The CLI did not confirm its paired desktop".into());
    }
    let direct: Value = serde_json::from_str(native)?;
    let via_cli: Value = serde_json::from_str(routed)?;
    for result in [&direct, &via_cli] {
        if result["schema"] != "kryzz.library/v1"
            || result["online"] != false
            || !result["items"].as_array().is_some_and(|items| {
                !items.is_empty() && items.iter().all(|row| row["scope"] == "builtin")
            })
        {
            return Err("Native library routing or offline catalog check failed".into());
        }
    }
    if direct["items"] != via_cli["items"] {
        return Err("The CLI and skills manager returned different built-in catalogs".into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn probe(root: &Path, bundle: &Bundle) -> Result<()> {
    use std::{
        env,
        io::{Read, Seek},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let private = tempfile::tempdir()?;
    let base = private.path();
    directory(base)?;
    let home = base.join("state");
    let arg = home.to_str().ok_or("Non-Unicode test home")?;
    let query = |name: &str, args: &[&str]| -> Result<String> {
        let mut command = Command::new(root.join("bin").join(name));
        command.args(args).current_dir(root.join("bin")).env_clear();
        for key in ["SystemRoot", "WINDIR"] {
            if let Some(value) = env::var_os(key) {
                command.env(key, value);
            }
        }
        for key in [
            "TEMP",
            "TMP",
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
        ] {
            command.env(key, base);
        }
        command.env("KRYZZ_HOME", &home);
        let mut output = tempfile::tempfile_in(base)?;
        let mut child = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(output.try_clone()?)
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(
                        format!("Required offline compatibility check failed for {name}").into(),
                    );
                }
                break;
            }
            if start.elapsed() >= Duration::from_secs(20)
                || output.metadata()?.len() > 4 * 1024 * 1024
            {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Native metadata check exceeded its bounds".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if output.metadata()?.len() > 4 * 1024 * 1024 {
            return Err("Oversized metadata response".into());
        }
        let mut text = String::new();
        output.rewind()?;
        output.read_to_string(&mut text)?;
        Ok(text)
    };
    #[cfg(feature = "project-pair")]
    return project_receipts(
        &bundle.version,
        &query("kryzz.exe", &["--version"])?,
        &query(
            "kryzz.exe",
            &["--home", arg, "--json", "desktop", "--check"],
        )?,
        &query("kryzz.exe", &["--home", arg, "--json", "capabilities"])?,
        &query("kryzz.exe", &["--home", arg, "--json", "storage"])?,
        &query(
            "kryzz.exe",
            &[
                "--home", arg, "--json", "library", "list", "--scope", "builtin",
            ],
        )?,
    );
    #[cfg(not(feature = "project-pair"))]
    receipts(
        &bundle.version,
        &query("kryzz.exe", &["--version"])?,
        &query("kryzz-native-engine.exe", &["--version"])?,
        &query("kryzz-skills.exe", &["--version"])?,
        &query("kryzz.exe", &["--json", "desktop", "--check"])?,
        &query(
            "kryzz-skills.exe",
            &["--home", arg, "--json", "list", "--scope", "builtin"],
        )?,
        &query(
            "kryzz.exe",
            &[
                "--home", arg, "--json", "library", "list", "--scope", "builtin",
            ],
        )?,
    )
}
#[cfg(not(windows))]
pub fn probe(_: &Path, _: &Bundle) -> Result<()> {
    Err("Packaging requires native Windows x64 compatibility checks".into())
}

#[cfg(all(test, not(feature = "project-pair")))]
#[test]
fn rejects_unwired_or_mismatched_receipts() {
    const GOOD: &str = r#"{"schema":"kryzz.library/v1","online":false,"items":[{"scope":"builtin","title":"Fixture"}]}"#;
    let test = |cli: &str, desktop: &str, library: &str| {
        receipts("1.0.0", cli, "0.1.0", "0.2.1", desktop, GOOD, library)
    };
    let ok = r#"{"state":"installed","cli_version":"1.0.0","desktop_version":"1.0.0"}"#;
    assert!(test("1.0.0", ok, GOOD).is_ok());
    assert!(test("0.3.0-rust.1", ok, GOOD).is_err());
    assert!(test("1.0.0", r#"{"state":"blocked"}"#, GOOD).is_err());
    assert!(test("1.0.0", &ok.replacen("1.0.0", "1.1.0", 1), GOOD).is_err());
    assert!(test(
        "1.0.0",
        r#"{"state":"installed","cli_version":"1.0.0","desktop_version":"1.0.1"}"#,
        GOOD
    )
    .is_err());
    assert!(test("1.0.0", ok, "{}").is_err());
    assert!(test("1.0.0", ok, &GOOD.replace("Fixture", "Different")).is_err());
}

#[cfg(feature = "project-pair")]
fn project_receipts(
    version: &str,
    cli: &str,
    desktop: &str,
    caps: &str,
    storage: &str,
    builtin: &str,
) -> Result<()> {
    let d: Value = serde_json::from_str(desktop)?;
    let c: Value = serde_json::from_str(caps)?;
    let s: Value = serde_json::from_str(storage)?;
    let b: Value = serde_json::from_str(builtin)?;
    if cli.trim() != version
        || d["cli_version"] != version
        || d["desktop_version"] != version
        || d["state"] != "installed"
        || d["location"] != "sibling"
        || d["launchable"] != true
    {
        return Err("The Windows CLI did not verify this desktop".into());
    }
    if c["schema"] != "kryzz.capabilities/v1"
        || c["cli_version"] != version
        || c["platform"]["os"] != "windows"
        || c["platform"]["arch"] != "x86_64"
        || c["features"]["direct_api"] != true
        || c["features"]["manual_handoff"] != true
        || c["features"]["app_docker_grading"] != true
        || c["features"]["reviewed_export"] != true
        || c["features"]["host_code"] != false
        || c["features"]["in_place_edits"] != false
        || c["features"]["parallel_live"] != false
        || c["features"]["native_live"] != false
        || c["automatic_fallback"] != false
        || c["companion"]["platform_supported"] != false
    {
        return Err("Unsupported Windows project or provider capabilities".into());
    }
    if s["schema"] != "kryzz.storage/v1"
        || s["native_home"] != "custom"
        || s["sqlite_migration"] != false
        || b["schema"] != "kryzz.library/v1"
        || b["online"] != false
        || !b["items"].as_array().is_some_and(|rows| {
            !rows.is_empty() && rows.iter().all(|item| item["scope"] == "builtin")
        })
    {
        return Err("Unexpected storage or skills response".into());
    }
    Ok(())
}

#[cfg(all(test, feature = "project-pair"))]
#[test]
fn project_pair_rejects_fallback_and_missing_direct_support() {
    use serde_json::json;
    let d = json!({"state":"installed","cli_version":"1.2.0","desktop_version":"1.2.0","location":"sibling","launchable":true});
    let c = json!({"schema":"kryzz.capabilities/v1","cli_version":"1.2.0","platform":{"os":"windows","arch":"x86_64"},
        "features":{"direct_api":true,"manual_handoff":true,"app_docker_grading":true,"reviewed_export":true,
         "host_code":false,"in_place_edits":false,"parallel_live":false,"native_live":false},
         "automatic_fallback":false,"companion":{"platform_supported":false}});
    let s = json!({"schema":"kryzz.storage/v1","native_home":"custom","sqlite_migration":false});
    let b = json!({"schema":"kryzz.library/v1","online":false,"items":[{"scope":"builtin"}]});
    let check = |caps: &Value| {
        project_receipts(
            "1.2.0",
            "1.2.0",
            &d.to_string(),
            &caps.to_string(),
            &s.to_string(),
            &b.to_string(),
        )
    };
    assert!(check(&c).is_ok());
    for field in [
        "/automatic_fallback",
        "/features/direct_api",
        "/features/host_code",
        "/features/native_live",
    ] {
        let mut changed = c.clone();
        let val = changed.pointer_mut(field).unwrap();
        *val = json!(!val.as_bool().unwrap());
        assert!(check(&changed).is_err());
    }
}
