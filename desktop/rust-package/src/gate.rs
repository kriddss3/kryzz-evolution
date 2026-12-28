//! Metadata-only checks of a pinned bundle. No provider or real project is opened.
use crate::bundle::*;
use serde_json::Value;
use std::path::Path;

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

#[cfg(test)]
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
