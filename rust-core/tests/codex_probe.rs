//! Exercise the real CLI against one fixed Rust executable. No Codex login
//! data, real CLI installation, network, model or shell is needed.

const FORBIDDEN: &[&str] = &[
    "CODEX_API_KEY",
    "CODEX_ACCESS_TOKEN",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "OPENROUTER_API_KEY",
    "DEEPSEEK_API_KEY",
    "ANTHROPIC_API_KEY",
    "PARALLEL_API_KEY",
    "GITHUB_TOKEN",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "SSH_AUTH_SOCK",
    "LD_LIBRARY_PATH",
    "PYTHONPATH",
    "NODE_OPTIONS",
];
const STEPS: &[&str] = &["--version", "--help", "login --help", "login status"];
const VERSION: &str = "0.172.0-alpha.2";

// Compiled directly by rustc, only for these tests. The fixture records
// fixed labels, never arbitrary arguments, home contents or environment data.
#[cfg(not(test))]
fn main() {
    use std::{
        env, fs,
        io::{Read, Write},
        path::PathBuf,
        process::exit,
    };
    let exe = env::current_exe().unwrap();
    let bin = exe.parent().unwrap();
    let case = fs::read_to_string(bin.join("scenario")).unwrap();
    let args: Vec<_> = env::args().skip(1).collect();
    let mut trace = fs::OpenOptions::new()
        .append(true)
        .open(bin.join("trace"))
        .unwrap();
    let home = PathBuf::from(env::var_os("HOME").unwrap())
        .canonicalize()
        .unwrap();
    let account = bin.join("account").canonicalize().unwrap();
    let cwd = env::current_dir().unwrap();
    let step = STEPS
        .iter()
        .position(|item| args.iter().map(String::as_str).eq(item.split(' ')));
    if step.is_none()
        || FORBIDDEN.iter().any(|name| env::var_os(name).is_some())
        || env::var_os("PATH").is_some()
        || env::var_os("CODEX_HOME").is_some()
        || (home == account) != (step == Some(3))
        || fs::read_dir(&cwd).unwrap().next().is_some()
        || std::io::stdin().read(&mut [0]).unwrap() != 0
    {
        writeln!(trace, "forbidden").unwrap();
        exit(92);
    }
    let step = step.unwrap();
    writeln!(trace, "{}", STEPS[step]).unwrap();
    if case == "timeout" {
        // Each call fits inside eight seconds. Together they exceed it.
        if step == 3 {
            fs::write(bin.join("waiting-pid"), std::process::id().to_string()).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(if step == 3 {
            6500
        } else {
            1200
        }));
    }
    if case == "chatgpt" && step != 3 {
        eprintln!("WARNING skipped helper aliases fixture-private");
    }
    match step {
        0 if case == "invalid-version" => println!("codex-cli {VERSION} fixture-private"),
        0 => println!("codex-cli {VERSION}"),
        1 if case == "old-cli" => println!("--model --config"),
        1 => println!("--sandbox read-only --ask-for-approval --disable --model --config"),
        2 if case == "old-login" => println!("login only"),
        2 => println!("status"),
        3 => match case.as_str() {
            "chatgpt" | "timeout" => eprintln!("Logged in using ChatGPT"),
            "logged-out" => {
                eprintln!("Not logged in");
                exit(1);
            }
            "api" => eprintln!("Logged in using an API key - fixture-private"),
            "unrecognized" => eprintln!("fixture-private {}", home.display()),
            "nonzero" => {
                eprintln!("Logged in using ChatGPT");
                exit(3);
            }
            "multiline" => eprintln!("Logged in using ChatGPT\nfixture-private"),
            "ambiguous" => {
                println!("fixture-private");
                eprintln!("Logged in using ChatGPT");
            }
            "oversize" => eprintln!("{}", "fixture-private".repeat(200)),
            _ => exit(93),
        },
        _ => unreachable!(),
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::*;
    use kryzz_core::sha;
    use serde_json::Value;
    use std::{
        env::consts::EXE_SUFFIX,
        fs,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        sync::{Mutex, MutexGuard, OnceLock},
        thread::sleep,
        time::{Duration, Instant},
    };
    use tempfile::TempDir;

    fn binary() -> &'static (Vec<u8>, String) {
        static BINARY: OnceLock<(Vec<u8>, String)> = OnceLock::new();
        BINARY.get_or_init(|| {
            let tmp = tempfile::tempdir().unwrap();
            let exe = tmp.path().join(format!("codex{EXE_SUFFIX}"));
            let rustc = Path::new(env!("CARGO")).with_file_name(format!("rustc{EXE_SUFFIX}"));
            assert!(rustc.is_absolute());
            let mut compiler = Command::new(rustc);
            compiler.env_clear();
            for name in ["HOME", "USERPROFILE", "TEMP", "TMP", "TMPDIR"] {
                compiler.env(name, tmp.path());
            }
            #[cfg(unix)]
            compiler.env("PATH", "/usr/bin:/bin");
            #[cfg(windows)]
            for name in ["SystemRoot", "WINDIR", "PATH", "LIB", "LIBPATH", "INCLUDE"] {
                if let Some(value) = std::env::var_os(name) {
                    compiler.env(name, value);
                }
            }
            let result = compiler
                .current_dir(tmp.path())
                .arg("--edition=2021")
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/codex_probe.rs"))
                .arg("-o")
                .arg(&exe)
                .status()
                .unwrap();
            assert!(result.success());
            let bytes = fs::read(exe).unwrap();
            let digest = sha(&bytes);
            (bytes, digest)
        })
    }

    struct Fixture {
        _guard: MutexGuard<'static, ()>,
        root: TempDir,
        exe: PathBuf,
        pin: &'static str,
    }

    impl Fixture {
        fn new() -> Self {
            // Avoid forking while another fixture is writing a binary.
            static INSTALL: Mutex<()> = Mutex::new(());
            let guard = INSTALL.lock().unwrap_or_else(|e| e.into_inner());
            let (bytes, pin) = binary();
            let root = tempfile::Builder::new()
                .prefix("private-probe-")
                .tempdir()
                .unwrap();
            fs::create_dir(root.path().join("account")).unwrap();
            let exe = root.path().join(format!("codex{EXE_SUFFIX}"));
            fs::write(&exe, bytes).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
            }
            Self {
                _guard: guard,
                root,
                exe,
                pin,
            }
        }

        fn check(&self, case: &str, path: &Path, pin: &str, state: &str, steps: usize) -> Duration {
            let root = self.root.path();
            let home = root.join("account");
            fs::write(root.join("scenario"), case).unwrap();
            fs::write(root.join("trace"), []).unwrap();
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_kryzz"));
            cmd.env_clear()
                .current_dir(root)
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .env("PATH", root.join("no-tools"))
                .args(["--json", "codex", "status", "--executable"])
                .arg(path)
                .args(["--sha256", pin])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if case == "custom-home" {
                cmd.env("CODEX_HOME", root.join("other-account"));
            }
            for name in FORBIDDEN {
                cmd.env(name, "fixture-private");
            }
            #[cfg(windows)]
            {
                cmd.env("TEMP", root).env("TMP", root);
                for name in ["SystemRoot", "WINDIR"] {
                    if let Some(value) = std::env::var_os(name) {
                        cmd.env(name, value);
                    }
                }
            }
            let started = Instant::now();
            let mut child = cmd.spawn().unwrap();
            while child.try_wait().unwrap().is_none() {
                if started.elapsed() >= Duration::from_secs(16) {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("status command exceeded test deadline");
                }
                sleep(Duration::from_millis(10));
            }
            let out = child.wait_with_output().unwrap();
            let elapsed = started.elapsed();
            assert_eq!(out.status.code(), Some(0), "{case}");
            assert!(out.stderr.is_empty(), "{case} leaked diagnostics");
            let text = std::str::from_utf8(&out.stdout).unwrap();
            for private in [
                "fixture-private",
                "private-probe-",
                "Logged in using",
                "Not logged in",
                "/tmp/",
                "\\\\",
            ] {
                assert!(!text.contains(private), "{case} leaked probe output");
            }
            let result: Value = serde_json::from_str(text).unwrap();
            assert_eq!(result["schema"], "kryzz.codex-status/v1");
            assert_eq!(result["state"], state, "{case}");
            assert_eq!(result["chatgpt"], state == "chatgpt");
            assert_eq!(result["automated"], false);
            assert_eq!(result["model_calls"], 0);
            assert_eq!(result["quota_verified"], false);
            if state == "chatgpt" {
                assert_eq!(result["cli_version"], VERSION);
            }
            let trace = fs::read_to_string(root.join("trace")).unwrap();
            assert_eq!(trace.lines().collect::<Vec<_>>(), &STEPS[..steps], "{case}");
            assert!(fs::read_dir(home).unwrap().next().is_none());
            elapsed
        }
    }

    #[test]
    fn status_only_reuses_the_synthetic_account_for_login_status() {
        let f = Fixture::new();
        for (case, state) in [
            ("chatgpt", "chatgpt"),
            ("logged-out", "login_required"),
            ("api", "other_login"),
            ("unrecognized", "unknown"),
            ("nonzero", "unknown"),
            ("multiline", "unknown"),
            ("ambiguous", "unknown"),
            ("oversize", "unknown"),
        ] {
            f.check(case, &f.exe, f.pin, state, 4);
        }
    }

    #[test]
    fn incompatible_or_ambiguous_installations_stop_before_account_access() {
        let f = Fixture::new();
        for (case, state, steps) in [
            ("invalid-version", "unknown", 1),
            ("old-cli", "unsupported", 2),
            ("old-login", "unsupported", 3),
            ("custom-home", "unknown", 3),
        ] {
            f.check(case, &f.exe, f.pin, state, steps);
        }
    }

    #[test]
    fn untrusted_or_missing_executables_never_run() {
        let f = Fixture::new();
        f.check("wrong-pin", &f.exe, &"0".repeat(64), "untrusted", 0);
        f.check(
            "relative",
            Path::new(f.exe.file_name().unwrap()),
            f.pin,
            "untrusted",
            0,
        );
        let other = f.exe.with_file_name(format!("other{EXE_SUFFIX}"));
        fs::rename(&f.exe, &other).unwrap();
        f.check("wrong-name", &other, f.pin, "untrusted", 0);
        f.check("missing", &f.exe, f.pin, "unavailable", 0);
        #[cfg(unix)]
        {
            fs::hard_link(&other, &f.exe).unwrap();
            f.check("hard-link", &f.exe, f.pin, "untrusted", 0);
            fs::remove_file(&f.exe).unwrap();
            std::os::unix::fs::symlink(&other, &f.exe).unwrap();
            f.check("symbolic-link", &f.exe, f.pin, "untrusted", 0);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn trusted_but_busy_binary_is_unavailable() {
        let f = Fixture::new();
        // Linux refuses to execute a file held open for writing. No bytes
        // change, so trust and digest checks still succeed before spawn.
        let _busy = fs::OpenOptions::new().write(true).open(&f.exe).unwrap();
        f.check("busy", &f.exe, f.pin, "unavailable", 0);
    }

    #[test]
    fn one_deadline_covers_all_four_processes() {
        let f = Fixture::new();
        let elapsed = f.check("timeout", &f.exe, f.pin, "timeout", 4);
        assert!(elapsed >= Duration::from_secs(7) && elapsed < Duration::from_secs(14));
        #[cfg(target_os = "linux")]
        {
            let pid: u32 = fs::read_to_string(f.root.path().join("waiting-pid"))
                .unwrap()
                .parse()
                .unwrap();
            assert!(
                !Path::new("/proc").join(pid.to_string()).exists(),
                "timed-out child was not reaped"
            );
        }
    }
}
