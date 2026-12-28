//! Builds and installs an explicitly reviewed, offline Windows release.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]
use std::{env, path::Path};
mod bundle;
mod gate;
mod install;
mod package;
#[cfg(windows)]
mod windows;
use bundle::*;
use install::Action;
const HELP: &str = "Use kryzz-rust-setup inventory SOURCE VERSION, package SOURCE MANIFEST_SHA256 NEW_DIR, verify, install, rollback or uninstall. See README.md for release gates.";
fn run() -> Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| "Non-Unicode argument"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let this = env::current_exe()?;
    let source = this.parent().ok_or("Setup location unavailable")?.join(APP);
    match args.as_slice() {
        [cmd, input, version] if cmd == "inventory" => {
            let root = std::path::absolute(input)?;
            let manifest = inventory(&root, version, Layout::Input)?;
            write_new(&root.join(RELEASE), &manifest)?;
            println!("{}  {RELEASE}", digest(&manifest));
            println!(
                "Inventory only. Compare with reviewed build records before authorizing a release."
            );
        }
        [cmd, input, expected, out] if cmd == "package" => {
            package::build(
                &std::path::absolute(input)?,
                expected,
                &std::path::absolute(out)?,
                &this,
            )?;
        }
        [cmd] if cmd == "verify" => {
            let pkg = approved(&source)?;
            println!("Verified reviewed native payload {}", pkg.version);
        }
        [cmd] if matches!(cmd.as_str(), "install" | "rollback" | "uninstall") => {
            let action = match cmd.as_str() {
                "install" => Action::Install,
                "rollback" => Action::Rollback,
                _ => Action::Uninstall,
            };
            user_install(&source, action)?;
        }
        [cmd] if cmd == "--help" => println!("{HELP}"),
        _ => return Err(HELP.into()),
    }
    Ok(())
}
#[cfg(windows)]
fn user_install(source: &Path, action: Action) -> Result<()> {
    windows::user_install(source, action)
}
#[cfg(not(windows))]
fn user_install(_: &Path, _: Action) -> Result<()> {
    Err("User installation requires Windows x64.".into())
}
fn main() {
    if let Err(err) = run() {
        eprintln!("Kryzz native setup stopped. {err}");
        std::process::exit(2)
    }
}

#[cfg(test)]
mod tests;
