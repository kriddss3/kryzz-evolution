//! Review-only extraction and diffs. No filesystem access and no patch application.
use super::{identifier, pattern, signature};
use anyhow::{bail, ensure, Context, Result};
use similar::TextDiff;

const SELECTION: &str = "Choose one unambiguous, undecorated function in a simple module.";

// Recognize a small module grammar so a function-looking string, nested function,
// or decorated definition cannot masquerade as the selected top-level function.
fn select(module: &str, function: &str) -> Result<(usize, String)> {
    identifier(function)?;
    ensure!(module.len() <= 256_000, "Module too large.");
    let module = module.replace("\r\n", "\n");
    ensure!(!module.contains(['\r', '\0']), SELECTION);
    let lines: Vec<_> = module.split_inclusive('\n').collect();
    let mut offset = 0;
    let mut found = None;
    while offset < lines.len() {
        let line = lines[offset].trim_end();
        if line.is_empty()
            || line.starts_with('#')
            || (offset == 0 && pattern!(r#"^"""[^"]*"""$"#).is_match(line))
        {
            offset += 1;
            continue;
        }
        let name = line
            .strip_prefix("def ")
            .and_then(|s| s.split_once('('))
            .map(|(n, _)| n)
            .context(SELECTION)?;
        let start = offset;
        offset += 1;
        while offset < lines.len()
            && lines[offset].starts_with(' ')
            && !lines[offset].trim().is_empty()
        {
            offset += 1;
        }
        let source = lines[start..offset].concat();
        // Validate the full grammar, including boundaries between definitions.
        signature(&source)?;
        if name == function {
            ensure!(found.is_none(), SELECTION);
            found = Some((start, source));
        }
    }
    found.context(SELECTION)
}

pub fn excerpt(module: &str, function: &str) -> Result<String> {
    Ok(select(module, function)?.1)
}

fn diff(source: &str, code: &str, filename: &str, offset: usize) -> Result<String> {
    ensure!(
        signature(source)? == signature(code)?,
        "Changed function signature."
    );
    ensure!(
        pattern!(r"^[A-Za-z0-9_-]+[.]py$").is_match(filename),
        "Choose a plain module name."
    );
    // Blank padding preserves original line numbers. Unselected content is
    // absent even from the diff input, and the context radius is always zero.
    let lines = |s: &str| format!("{}{}\n", "\n".repeat(offset), s.trim_end_matches('\n'));
    let old = lines(source);
    let new = lines(code);
    Ok(TextDiff::from_lines(&old, &new)
        .unified_diff()
        .context_radius(0)
        .header(&format!("a/{filename}"), &format!("b/{filename}"))
        .to_string())
}

pub fn patch(source: &str, code: &str) -> Result<String> {
    let name = &signature(source)?[0];
    diff(source, code, &format!("{name}.py"), 0)
}

pub fn patch_against(source: &str, code: &str, module: &str, filename: &str) -> Result<String> {
    let name = &signature(source)?[0];
    let (offset, current) = select(module, name)?;
    if current.trim_end_matches('\n') != source.trim_end_matches('\n') {
        bail!("The selected function has changed since registration.");
    }
    diff(&current, code, filename, offset)
}
