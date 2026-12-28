use crate::{bundle::*, gate};
use std::{fs, path::Path};

// Deterministic ZIP32 STORE writer for a fixed set of small, ASCII release paths.
// The input tree is never enumerated into an archive. No ZIP parser or extractor.
fn archive(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let len = u16::try_from(name.len())?;
        let size = u32::try_from(data.len())?;
        let offset = u32::try_from(out.len())?;
        let mut fields = Vec::new();
        for n in [20u16, 0, 0, 0, 0x21] {
            fields.extend(n.to_le_bytes());
        }
        for n in [crc32fast::hash(data), size, size] {
            fields.extend(n.to_le_bytes());
        }
        fields.extend(len.to_le_bytes());
        fields.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&fields);
        out.extend(name.as_bytes());
        out.extend(data);
        central.extend(b"PK\x01\x02");
        central.extend(20u16.to_le_bytes());
        central.extend(fields);
        central.extend([0; 6]);
        central.extend(32u32.to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let start = u32::try_from(out.len())?;
    let size = u32::try_from(central.len())?;
    let count = u16::try_from(files.len())?;
    out.extend(central);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    Ok(out)
}
fn crlf(data: &str) -> Vec<u8> {
    data.replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .into_bytes()
}

fn cmd(version: &str, pin: &str, action: &str) -> Result<String> {
    parse_version(version)?;
    if pin.len() != 64
        || !pin.bytes().all(|x| x.is_ascii_hexdigit())
        || !matches!(action, "install" | "rollback" | "uninstall")
    {
        return Err("Invalid setup command".into());
    }
    let parts = [
        r#""%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command ""#.to_string(),
        r#"$ErrorActionPreference='Stop';$d=Join-Path $env:TEMP ('KryzzRust-'+[guid]::NewGuid().ToString('N'));$null=New-Item -ItemType Directory -Path $d;"#.into(),
        format!(r#"try{{$z=Join-Path $d 'payload.zip';Copy-Item -LiteralPath '.\Kryzz-Rust-{version}-windows-x64.zip' -Destination $z;"#),
        format!("if((Get-FileHash -Algorithm SHA256 -LiteralPath $z).Hash -ne '{pin}'){{throw 'Kryzz ZIP digest mismatch'}};"),
        format!("Expand-Archive -LiteralPath $z -DestinationPath $d;& (Join-Path $d '{SETUP}') {action};"),
        r#"if($LASTEXITCODE -ne 0){throw 'Kryzz setup failed'}}finally{Remove-Item -LiteralPath $d -Recurse -Force}""#.into()
    ];
    Ok(parts.concat())
}

pub fn build(input: &Path, expected: &str, out: &Path, setup: &Path) -> Result<()> {
    let bundle = approved(input)?;
    if bundle.pin() != expected {
        return Err("Reviewed manifest pin mismatch".into());
    }
    let parent = out.parent().ok_or("Expected a fresh output directory")?;
    directory(parent)?;
    if out.try_exists()? || out.starts_with(input) {
        return Err("Choose a new output directory outside the payload".into());
    }
    let temp = tempfile::tempdir_in(parent)?;
    let root = temp.path().join(APP);
    stage(input, &root, &bundle, None)?;
    gate::probe(&root, &bundle)?;
    if verify(&root, false)?.manifest != bundle.manifest {
        return Err("Compatibility checks changed release files".into());
    }
    write_artifacts(temp.path(), bundle, setup, out)
}

pub(crate) fn write_artifacts(work: &Path, bundle: Bundle, setup: &Path, out: &Path) -> Result<()> {
    let root = work.join(APP);
    let mut files = Vec::new();
    let doc: serde_json::Value = serde_json::from_slice(&bundle.manifest)?;
    for name in FILES {
        let bytes = read(&root.join(name), 128 * 1024 * 1024)?;
        if doc["sha256"][name] != digest(&bytes) {
            return Err("Payload changed during packaging".into());
        }
        files.push((format!("{APP}/{name}"), bytes));
    }
    files.push((format!("{APP}/{RELEASE}"), bundle.manifest));
    let tool = read(setup, 128 * 1024 * 1024)?;
    pe(&tool, 3)?;
    files.push((SETUP.into(), tool));
    files.push(("install.cmd".into(), crlf(include_str!("../install.cmd"))));
    files.push(("README.txt".into(), crlf(include_str!("../USAGE.txt"))));
    let version = &bundle.version;
    let name = format!("Kryzz-Rust-{version}-windows-x64.zip");
    let zip = archive(&files)?;
    let pin = digest(&zip);
    let staged = work.join("output");
    fs::create_dir(&staged)?;
    write_new(&staged.join(&name), &zip)?;
    drop(zip);
    if digest(&fs::read(staged.join(&name))?) != pin {
        return Err("Failed ZIP readback".into());
    }
    let line = format!("{pin}  {name}");
    write_new(&staged.join("SHA256SUMS"), &crlf(&format!("{line}\n")))?;
    for action in ["install", "rollback", "uninstall"] {
        let command = cmd(version, &pin, action)?;
        write_new(
            &staged.join(format!("{action}-local.txt")),
            &crlf(&format!("{command}\n")),
        )?;
    }
    fs::rename(&staged, out)?;
    println!("{line}");
    Ok(())
}

#[cfg(test)]
#[test]
fn command_pins_local_zip_before_extracting_and_launching() -> Result<()> {
    let hash = "01".repeat(32);
    let line = cmd("1.0.0", &hash, "install")?;
    assert!(line.find(&hash).unwrap() < line.find("Expand-Archive").unwrap());
    assert!(line.find("Expand-Archive").unwrap() < line.find(SETUP).unwrap());
    assert!(!line.contains("http"));
    assert!(cmd("1.0.0&echo", &hash, "install").is_err());
    assert!(cmd("1.0.0", &hash, "other").is_err());
    assert!(cmd("1.0.0", "bad", "install").is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn deterministic_store_matches_independent_zip_fixture() -> Result<()> {
    // Cross-checked with ZIP_STORED, DOS creator, archive attribute, 1980-01-01.
    let bytes = archive(&[
        ("app/bin/a.exe".into(), b"Alpha".to_vec()),
        ("README.txt".into(), b"Beta".to_vec()),
    ])?;
    assert_eq!(bytes.len(), 229);
    assert_eq!(
        digest(&bytes),
        "ba7d5fc8ceceb96796673aebc4489c064b8cde17d4aea31db2b6cbe905347bf5"
    );
    Ok(())
}
