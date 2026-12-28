//! Native console dispatcher. Only the official CLI decides how to launch the GUI.
#![forbid(unsafe_code)]
use std::{env, ffi::OsString, io, path::Path, process::Command};

fn command(root: &Path, args: Vec<OsString>, portable: bool) -> Command {
    let mut c = Command::new(root.join("runtime/python.exe"));
    c.args(["-I", "-B", "-X", "utf8", "-m", "kryzz"])
        .args(&args);

    // Keep the default desktop command independent of PATH and account secrets.
    // The CLI enforces the same allowlist for every actual GUI child, including
    // invocations with global options or an explicitly supplied --executable.
    let tail = if args.first().is_some_and(|a| a == "--json") {
        &args[1..]
    } else {
        &args
    };
    if tail.first().is_some_and(|a| a == "desktop") {
        c.env_clear();
        for name in [
            "SystemRoot",
            "WINDIR",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "TEMP",
            "TMP",
            "HOME",
            "LANG",
            "LC_ALL",
            "DISPLAY",
            "XAUTHORITY",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
        ] {
            if let Some(value) = env::var_os(name) {
                c.env(name, value);
            }
        }
        // Portable copies live outside the default per-user location.
        // Use the CLI's explicit selection, never a direct GUI process spawn.
        if portable && (tail.len() == 1 || tail.len() == 2 && tail[1] == "--check") {
            c.arg("--executable")
                .arg(root.join("bin/kryzz-desktop.exe"));
        }
    }
    c
}
fn run() -> io::Result<i32> {
    let exe = env::current_exe()?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("Missing package root"))?;
    if !root.join("KRYZZ-RELEASE.json").is_file()
        || !root.join("runtime/python314._pth").is_file()
        || !root.join("core/kryzz/desktop.py").is_file()
    {
        return Err(io::Error::other("Incomplete bundle"));
    }
    let portable = !root.join(".kryzz-managed").is_file();
    let status = command(root, env::args_os().skip(1).collect(), portable).status()?;
    Ok(status.code().unwrap_or(130))
}
fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(_) => {
            eprintln!("Could not start Kryzz. Verify the Windows package and reinstall.");
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_args_opens_cli() {
        let c = command(Path::new("app"), vec![], false);
        assert_eq!(
            Path::new(c.get_program()),
            Path::new("app/runtime/python.exe")
        );
        assert_eq!(
            c.get_args().collect::<Vec<_>>(),
            ["-I", "-B", "-X", "utf8", "-m", "kryzz"]
        );
    }
    #[test]
    fn checks_use_official_cli_without_provider_variables() {
        let c = command(
            Path::new("app"),
            vec!["--json".into(), "desktop".into(), "--check".into()],
            false,
        );
        assert_eq!(
            Path::new(c.get_program()),
            Path::new("app/runtime/python.exe")
        );
        assert_eq!(
            c.get_args().collect::<Vec<_>>(),
            ["-I", "-B", "-X", "utf8", "-m", "kryzz", "--json", "desktop", "--check"]
        );
        assert!(!c
            .get_envs()
            .any(|(s, _)| s == "PATH" || s == "OPENAI_API_KEY"));
    }
    #[test]
    fn portable_desktop_uses_explicit_sibling() {
        let c = command(Path::new("app"), vec!["desktop".into()], true);
        let args = c.get_args().collect::<Vec<_>>();
        assert_eq!(args[6], "desktop");
        assert_eq!(args[7], "--executable");
        assert_eq!(Path::new(args[8]), Path::new("app/bin/kryzz-desktop.exe"));
        assert_eq!(args.len(), 9);
    }
    #[test]
    fn explicit_path_is_not_overridden() {
        let c = command(
            Path::new("app"),
            vec!["desktop".into(), "--executable".into(), "alt".into()],
            true,
        );
        assert_eq!(c.get_args().last().unwrap(), "alt");
    }
    #[test]
    fn forwards_data_as_single_argument() {
        let data = OsString::from("a & b %PATH% \" ? : α");
        let c = command(
            Path::new("app"),
            vec!["remember".into(), data.clone()],
            false,
        );
        assert_eq!(c.get_args().last().unwrap(), data);
    }
}
