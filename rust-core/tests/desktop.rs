//! These tests install copies in temporary directories. The only desktop
//! started is the fixed Rust receipt writer below, built with Cargo's rustc.

const BLOCKED_VARS: &[&str] = &[
    "GITHUB_TOKEN",
    "KRYZZ_API_KEY",
    "OPENAI_API_KEY",
    "OPENROUTER_API_KEY",
    "DEEPSEEK_API_KEY",
    "ANTHROPIC_API_KEY",
    "PARALLEL_API_KEY",
    "XAUTHLOCALHOSTNAME",
    "HTTPS_PROXY",
    "SSH_AUTH_SOCK",
    "LD_LIBRARY_PATH",
    "PYTHONPATH",
    "DBUS_SESSION_BUS_ADDRESS",
];

#[cfg(not(test))]
fn main() {
    use std::{env, fs, io::Read};
    assert_eq!(env::args_os().count(), 1);
    assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
    for key in BLOCKED_VARS.iter().copied().chain(["PATH", "HOME"]) {
        assert!(env::var_os(key).is_none());
    }
    #[cfg(unix)]
    {
        let home = std::path::PathBuf::from(env::var_os("KRYZZ_HOME").unwrap());
        let expected = home.parent().unwrap().join(".Xauthority");
        assert_eq!(env::var("DISPLAY").unwrap(), ":79.0");
        assert_eq!(env::var_os("XAUTHORITY").unwrap(), expected.as_os_str());
    }
    #[cfg(windows)]
    assert!(env::var_os("DISPLAY").is_none() && env::var_os("XAUTHORITY").is_none());
    let report = [
        std::process::id().to_string(),
        env::current_dir().unwrap().display().to_string(),
        env::var("KRYZZ_NATIVE_CLI").unwrap(),
        env::var("KRYZZ_HOME").unwrap(),
        env::var("KRYZZ_DESKTOP_HOME").unwrap(),
        env::var("KRYZZ_PROJECT").unwrap(),
    ]
    .join("\n");
    fs::write("receipt.tmp", report).unwrap();
    fs::rename("receipt.tmp", "receipt.txt").unwrap();
    println!("fixture stdout");
    eprintln!("fixture stderr");
}

#[cfg(test)]
mod tests {
    use kryzz_core::sha;
    use serde_json::{json, Value};
    use std::{
        env::consts::EXE_SUFFIX,
        fs,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        thread::sleep,
        time::{Duration, Instant},
    };
    use tempfile::TempDir;

    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const PAIR: &str = "kryzz-desktop.pair.json";

    // The fixture executables must be closed before another test forks.
    // On Linux a descriptor inherited during a concurrent file copy can
    // otherwise produce ETXTBSY while the other process is starting.
    static INSTALL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    struct Install {
        _guard: std::sync::MutexGuard<'static, ()>,
        root: TempDir,
        cli: PathBuf,
        desktop: PathBuf,
        home: PathBuf,
    }

    impl Install {
        fn new() -> Self {
            let guard = INSTALL.lock().unwrap();
            let root = tempfile::tempdir().unwrap();
            let bin = root.path().join("installed pair");
            fs::create_dir(&bin).unwrap();
            let cli = bin.join(format!("kryzz{EXE_SUFFIX}"));
            let desktop = bin.join(format!("kryzz-desktop{EXE_SUFFIX}"));
            let home = root.path().join("test home");
            fs::copy(env!("CARGO_BIN_EXE_kryzz"), &cli).unwrap();
            Self {
                _guard: guard,
                root,
                cli,
                desktop,
                home,
            }
        }

        fn invoke(&self, args: &[&str], success: bool) -> Value {
            self.invoke_display(args, success, "untrusted.invalid:0")
        }

        fn invoke_display(&self, args: &[&str], success: bool, display: &str) -> Value {
            let mut cmd = Command::new(&self.cli);
            cmd.current_dir(self.root.path())
                .env_clear()
                .env("HOME", self.root.path())
                .env("LOCALAPPDATA", self.root.path())
                .env("PATH", self.root.path())
                .env("DISPLAY", display)
                .env("KRYZZ_NATIVE_CLI", "ignored")
                .arg("--home")
                .arg(&self.home)
                .args(["--json", "-p", "lab", "desktop"])
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            for key in super::BLOCKED_VARS {
                cmd.env(key, "fixture-do-not-forward");
            }
            #[cfg(windows)]
            for key in ["SystemRoot", "WINDIR"] {
                if let Some(value) = std::env::var_os(key) {
                    cmd.env(key, value);
                }
            }
            let mut child = cmd.spawn().unwrap();
            let deadline = Instant::now() + Duration::from_secs(35);
            while child.try_wait().unwrap().is_none() {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("desktop command timed out");
                }
                sleep(Duration::from_millis(10));
            }
            let out = child.wait_with_output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!err.contains("fixture-do-not-forward"));
            assert_eq!(
                out.status.code(),
                Some(if success { 0 } else { 2 }),
                "{args:?} {err}"
            );
            if success {
                assert!(err.is_empty(), "{err}");
                serde_json::from_slice(&out.stdout).unwrap()
            } else {
                assert!(out.stdout.is_empty() && !err.is_empty());
                Value::Null
            }
        }
    }

    fn metadata_fixture(path: &Path) {
        fs::write(path, b"inert desktop metadata").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }

    fn manifest(cli: &str, desktop: &str) -> Value {
        json!({"schema":"kryzz.desktop-pair/v1","cli_version":VERSION,"desktop_version":"0.4.1",
            "cli_sha256":cli,"desktop_sha256":desktop})
    }

    #[test]
    fn matched_pair_checks_then_launches_only_the_fixed_rust_receipt_writer() {
        let i = Install::new();
        let rustc = Path::new(env!("CARGO")).with_file_name(format!("rustc{EXE_SUFFIX}"));
        assert!(rustc.is_absolute());
        let build = Command::new(rustc)
            .arg("--edition=2021")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/desktop.rs"))
            .arg("-o")
            .arg(&i.desktop)
            .status()
            .unwrap();
        assert!(build.success());
        let pair = i.desktop.with_file_name(PAIR);
        let cli_hash = sha(fs::read(&i.cli).unwrap());
        let desktop_hash = sha(fs::read(&i.desktop).unwrap());
        let mut good = manifest(&cli_hash, &desktop_hash);
        fs::write(&pair, good.to_string()).unwrap();
        let check = i.invoke(
            &["--check", "--executable", i.desktop.to_str().unwrap()],
            true,
        );
        assert_eq!(
            check,
            json!({"location":"explicit","state":"installed","launchable":true,
            "cli_version":VERSION,"desktop_version":"0.4.1"})
        );
        for key in ["desktop_sha256", "cli_sha256"] {
            let mut stale = good.clone();
            stale[key] = json!("0".repeat(64));
            fs::write(&pair, stale.to_string()).unwrap();
            i.invoke(&[], false);
        }
        assert!(!i.home.exists());
        good["desktop_version"] = json!("0.4.1-rust.12");
        fs::write(pair, good.to_string()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = i.root.path().join(".Xauthority");
            let synthetic = b"\xff\xff\0\0\0\x0279\0\x12MIT-MAGIC-COOKIE-1\0\x10abcdefghijklmnop";
            fs::write(&path, synthetic).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let started = i.invoke_display(&[], true, ":79.0");
        assert_eq!(started["location"], "sibling");
        assert_eq!(started["state"], "launched");
        let wd = i.home.join(".desktop-runtime");
        let receipt = wd.join("receipt.txt");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !receipt.exists() {
            assert!(
                Instant::now() < deadline,
                "desktop fixture failed to deliver receipt"
            );
            sleep(Duration::from_millis(10));
        }
        let report = fs::read_to_string(receipt).unwrap();
        let fields: Vec<_> = report.lines().collect();
        assert_eq!(fields.len(), 6);
        assert_eq!(fields[0], started["pid"].to_string());
        assert_eq!(
            Path::new(fields[1]).canonicalize().unwrap(),
            wd.canonicalize().unwrap()
        );
        assert_eq!(
            Path::new(fields[2]).canonicalize().unwrap(),
            i.cli.canonicalize().unwrap()
        );
        assert_eq!(Path::new(fields[3]), i.home);
        assert_eq!(fields[3], fields[4]);
        assert_eq!(fields[5], "lab");
        assert!(!i.home.join("project-lab").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(wd.metadata().unwrap().mode() & 0o777, 0o700);
        }
    }

    #[test]
    fn malformed_incompatible_and_ambiguous_pairs_never_fall_back() {
        let i = Install::new();
        metadata_fixture(&i.desktop);
        let pair = i.desktop.with_file_name(PAIR);
        let baseline = manifest(&"a".repeat(64), &"b".repeat(64));
        fs::write(i.desktop.with_file_name("kryzz-desktop.version"), "0.3.4").unwrap();
        for (key, value) in [
            ("schema", "kryzz.desktop-pair/v2"),
            ("cli_version", "0.4.0-rust.0"),
            ("desktop_version", "0.4.2-rust."),
            ("desktop_version", "0.4.3-beta.2"),
            ("desktop_version", "0.5.0"),
            ("desktop_version", "0.4.03"),
            ("extra", "ignored"),
            ("cli_sha256", &"A".repeat(64)),
            ("desktop_sha256", "bad"),
        ] {
            let mut invalid = baseline.clone();
            invalid[key] = json!(value);
            fs::write(&pair, invalid.to_string()).unwrap();
            i.invoke(&["--check"], false);
        }
        for bytes in [
            "[]".into(),
            "x".repeat(4097),
            "{}".into(),
            baseline
                .to_string()
                .replacen('{', "{\"schema\":\"other\",", 1),
            manifest(&"a".repeat(64), &sha(fs::read(&i.desktop).unwrap())).to_string(),
        ] {
            fs::write(&pair, bytes).unwrap();
            i.invoke(&["--check"], false);
        }
        assert!(!i.home.exists());
        let schema: Value =
            serde_json::from_str(include_str!("../schemas/desktop-pair.schema.json")).unwrap();
        assert_eq!(schema["properties"]["cli_version"]["const"], VERSION);
    }

    #[test]
    fn legacy_is_inspection_only_and_never_searches_cwd_or_path() {
        let i = Install::new();
        let name = i.desktop.file_name().unwrap();
        let impostor = i.root.path().join(name);
        metadata_fixture(&impostor);
        i.invoke(&["--check"], false);
        i.invoke(&["--check", "--executable", name.to_str().unwrap()], false);
        #[cfg(windows)]
        let user = i.root.path().to_owned();
        #[cfg(not(windows))]
        let user = i.root.path().join(".local/share");
        let bin = user.join("KryzzEvolution/bin");
        fs::create_dir_all(&bin).unwrap();
        metadata_fixture(&bin.join(name));
        fs::write(bin.join("kryzz-desktop.version"), "0.3.5\n").unwrap();
        let old = i.invoke(&["--check"], true);
        assert_eq!(old["location"], "user");
        assert_eq!(old["desktop_version"], "0.3.5");
        assert_eq!(old["launchable"], false);
        i.invoke(&[], false);
        metadata_fixture(&i.desktop);
        let check = i.invoke(&["--check"], true);
        assert_eq!(check["location"], "sibling");
        assert_eq!(check["launchable"], false);
        assert!(check["desktop_version"].is_null());
        i.invoke(&[], false);
        fs::write(
            impostor.with_file_name(PAIR),
            manifest(&"a".repeat(64), &"b".repeat(64)).to_string(),
        )
        .unwrap();
        i.invoke(
            &["--check", "--executable", impostor.to_str().unwrap()],
            false,
        );
        i.invoke(&["--executable", impostor.to_str().unwrap()], false);
        assert!(!i.home.exists());
    }

    #[cfg(unix)]
    #[test]
    fn links_and_unsafe_permissions_are_refused_before_inspection() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let i = Install::new();
        let other = i.root.path().join("other");
        metadata_fixture(&other);
        symlink(&other, &i.desktop).unwrap();
        i.invoke(&["--check"], false);
        fs::remove_file(&i.desktop).unwrap();
        fs::hard_link(&other, &i.desktop).unwrap();
        i.invoke(&["--check"], false);
        fs::remove_file(&other).unwrap();
        let bin = i.desktop.parent().unwrap();
        symlink(bin, &other).unwrap();
        let path = other.join(i.desktop.file_name().unwrap());
        i.invoke(&["--check", "--executable", path.to_str().unwrap()], false);
        symlink(&i.desktop, i.desktop.with_file_name(PAIR)).unwrap();
        i.invoke(&["--check"], false);
        fs::remove_file(i.desktop.with_file_name(PAIR)).unwrap();
        for mode in [0o600, 0o777, 0o4700] {
            fs::set_permissions(&i.desktop, fs::Permissions::from_mode(mode)).unwrap();
            i.invoke(&["--check"], false);
        }
        fs::set_permissions(&i.desktop, fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(bin, fs::Permissions::from_mode(0o770)).unwrap();
        i.invoke(&["--check"], false);
        assert!(!i.home.exists());
    }
}
