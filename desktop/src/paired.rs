//! Reverse verification of the Rust launcher's sibling pair and read-only
//! discovery. The installer must establish the initial trust in these bytes.
//! A local manifest proves consistency, not publisher identity.
use crate::{
    bridge::link,
    catalog::valid_slug,
    job::RUST_RELEASE,
    owner::{self, Res},
    runtime::{valid_digest, Binding, Core},
    Options,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{fs, os::unix::fs::MetadataExt};

const PAIR: &str = "kryzz-desktop.pair.json";
const NATIVE: &str = ".kryzz-native";
const LEGACY: &str = ".kryzz-evolution";
const BAD_PAIR: &str =
    "Desktop pair verification failed. Restore the reviewed sibling installation.";
const BAD_HOME: &str = "Use a separate, private native home outside .kryzz-evolution.";
const CONFLICT: &str = "The launch settings conflict with the verified desktop pair.";
const INCOMPATIBLE: &str = "Unsupported CLI capabilities or storage. Project actions are disabled.";
const PROBE: &str = "Could not read the verified CLI's capabilities or storage.";
const ENGINE_PIN: &str = "3828f7fca0df840babdd94fdb1bf87a33202f660c1ecd8156ecff1c04625e9ba";
const WORKER_PIN: &str = "06fd677641797354ef724adadf256a4917c7cab38f7f102ae9d58800c40ce5b5";

#[derive(Clone, Debug)]
pub struct Info {
    /// Positive metadata observation only. No SQLite or project inspection.
    pub legacy: bool,
    /// Compiled platform support. Installation is still unchecked.
    pub companion: bool,
    pub direct: bool,
    pub codex: bool,
}

fn trusted(path: &Path, file: bool) -> Res<()> {
    let reason = if file { BAD_PAIR } else { BAD_HOME };
    let raw = path.to_str().ok_or(reason)?;
    if !path.is_absolute()
        || raw.starts_with("//")
        || raw.starts_with(r"\\")
        || path.file_name().is_none()
    {
        return Err(reason.into());
    }
    for part in path.components() {
        match part {
            Component::ParentDir | Component::CurDir => return Err(reason.into()),
            Component::Normal(part) => {
                let name = part.to_str().ok_or(reason)?;
                if name.eq_ignore_ascii_case(LEGACY)
                    || name.contains([':', '\\'])
                    || name.ends_with([' ', '.'])
                    || name.chars().any(char::is_control)
                {
                    return Err(reason.into());
                }
            }
            #[cfg(windows)]
            Component::Prefix(p) if !matches!(p.kind(), std::path::Prefix::Disk(_)) => {
                return Err(reason.into());
            }
            _ => {}
        }
    }
    #[cfg(unix)]
    let system_uid = fs::metadata("/").map_err(|_| reason)?.uid();
    // Walk from the root to avoid consulting anything beyond a redirect.
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match p.symlink_metadata() {
            Ok(m) => m,
            Err(e) if !file && e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return Err(reason.into()),
        };
        let leaf_file = file && p == path;
        if link(p) || (leaf_file && !m.is_file()) || (!leaf_file && !m.is_dir()) {
            return Err(reason.into());
        }
        #[cfg(unix)]
        {
            // Match the launcher: only the system sticky temp directory
            // may be writable, with a protected directory beneath it.
            let sticky = (p == Path::new("/tmp") || p == Path::new("/var/tmp"))
                && (m.uid() == 0 || m.uid() == system_uid)
                && m.mode() & 0o1000 != 0
                && p != path
                && (!file || Some(p) != path.parent());
            let owner = m.uid() == 0
                || m.uid() == rustix::process::geteuid().as_raw()
                || (p == Path::new("/") && m.uid() == system_uid);
            if (!sticky && (!owner || m.mode() & 0o022 != 0))
                || (leaf_file && (m.nlink() != 1 || m.mode() & 0o6000 != 0))
            {
                return Err(reason.into());
            }
        }
    }
    Ok(())
}

/// Hash the exact file handle that will remain open through spawn.
fn image(path: &Path, digest: &str) -> Res<File> {
    trusted(path, true)?;
    if !valid_digest(digest) {
        return Err(BAD_PAIR.into());
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000).share_mode(1);
    }
    let mut f = options.open(path).map_err(|_| BAD_PAIR)?;
    let m = f.metadata().map_err(|_| BAD_PAIR)?;
    if !m.is_file() || !(4..=1024 * 1024 * 1024).contains(&m.len()) {
        return Err(BAD_PAIR.into());
    }
    #[cfg(unix)]
    {
        let named = path.symlink_metadata().map_err(|_| BAD_PAIR)?;
        if (m.dev(), m.ino()) != (named.dev(), named.ino())
            || m.nlink() != 1
            || m.mode() & 0o6022 != 0
            || m.mode() & 0o111 == 0
        {
            return Err(BAD_PAIR.into());
        }
    }
    #[cfg(windows)]
    {
        let info = winapi_util::file::information(&f).map_err(|_| BAD_PAIR)?;
        if info.number_of_links() != 1 || info.file_attributes() & 0x400 != 0 {
            return Err(BAD_PAIR.into());
        }
    }
    let mut head = [0u8; 4];
    f.read_exact(&mut head).map_err(|_| BAD_PAIR)?;
    #[cfg(windows)]
    let native = head.starts_with(b"MZ");
    #[cfg(target_os = "macos")]
    let native = matches!(
        u32::from_be_bytes(head),
        0xcffaedfe | 0xfeedfacf | 0xcafebabe | 0xcafebabf
    );
    #[cfg(not(any(windows, target_os = "macos")))]
    let native = head == *b"\x7fELF";
    if !native {
        return Err(BAD_PAIR.into());
    }
    let mut hash = Sha256::new();
    hash.update(head);
    let size = io::copy(&mut (&f).take(m.len() - 4 + 1), &mut hash).map_err(|_| BAD_PAIR)?;
    if size + 4 != m.len() || format!("{:x}", hash.finalize()) != digest {
        return Err(BAD_PAIR.into());
    }
    Ok(f)
}

fn pair(cli: &Path, desktop: &Path) -> Res<String> {
    if desktop
        .file_name()
        .is_none_or(|f| f != format!("kryzz-desktop{}", env::consts::EXE_SUFFIX).as_str())
        || cli != desktop.with_file_name(format!("kryzz{}", env::consts::EXE_SUFFIX))
    {
        return Err(BAD_PAIR.into());
    }
    let manifest = desktop.with_file_name(PAIR);
    trusted(&manifest, true)?;
    let text = owner::read_text(&manifest, 4096).map_err(|_| BAD_PAIR)?;
    let pair = owner::parse(&text).map_err(|_| BAD_PAIR)?;
    if text.starts_with('\u{feff}')
        || pair.as_object().is_none_or(|m| m.len() != 5)
        || pair["schema"] != "kryzz.desktop-pair/v1"
        || pair["cli_version"] != RUST_RELEASE
        || pair["desktop_version"] != RUST_RELEASE
    {
        return Err(BAD_PAIR.into());
    }
    let cli_pin = pair["cli_sha256"].as_str().ok_or(BAD_PAIR)?;
    let _cli = image(cli, cli_pin)?;
    let _desktop = image(desktop, pair["desktop_sha256"].as_str().ok_or(BAD_PAIR)?)?;
    #[cfg(target_os = "linux")]
    {
        let current = fs::metadata("/proc/self/exe").map_err(|_| BAD_PAIR)?;
        let installed = _desktop.metadata().map_err(|_| BAD_PAIR)?;
        if (current.dev(), current.ino()) != (installed.dev(), installed.ino()) {
            return Err(BAD_PAIR.into());
        }
    }
    Ok(cli_pin.to_owned())
}

/// Neither a locally supplied digest nor a self-reported capability can
/// authorize credential forwarding. Direct requests require a reviewed image.
pub fn approved_cli() -> Res<&'static str> {
    Ok(match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => crate::job::LINUX_PIN,
        ("windows", "x86_64") => "456f046337ad9d36df04048049025fd58acd254bea00c135f1ca56eaec350cb9",
        _ => return Err(INCOMPATIBLE.into()),
    })
}
pub fn direct() -> Res<Binding> {
    let desktop = env::current_exe().map_err(|_| BAD_PAIR)?;
    let cli = desktop.with_file_name(format!("kryzz{}", env::consts::EXE_SUFFIX));
    let pin = approved_cli()?;
    if pair(&cli, &desktop)? != pin {
        return Err(BAD_PAIR.into());
    }
    Binding::new(cli, pin.to_owned())
}

pub fn environment(o: &mut Options) -> Res<()> {
    if let Some(home) = &o.rust_home {
        trusted(home, false)?;
    }
    // Ordinary direct starts never import KRYZZ_HOME or legacy settings.
    let Some(cli) = env::var_os("KRYZZ_NATIVE_CLI") else {
        // Also bind the separate demo to the reviewed core. A failed direct
        // discovery must never turn a project start into a legacy invocation.
        if o.core != Some(Core::Legacy) && (!o.demo || o.root.is_none()) {
            o.core = Some(Core::Rust);
            if o.rust_cli.is_none() {
                if let Ok(pair) = direct() {
                    o.rust_cli = Some(pair.path);
                    o.rust_sha256 = Some(pair.sha256);
                }
            }
        }
        return Ok(());
    };
    let cli = PathBuf::from(cli);
    let home = PathBuf::from(env::var_os("KRYZZ_DESKTOP_HOME").ok_or(BAD_HOME)?);
    trusted(&home, false)?;
    let project = env::var("KRYZZ_PROJECT").map_err(|_| CONFLICT)?;
    if !valid_slug(&project)
        || env::var_os("KRYZZ_HOME").as_deref() != Some(home.as_os_str())
        || o.core == Some(Core::Legacy)
        || o.root.is_some()
        || o.rust_cli.as_ref().is_some_and(|v| v != &cli)
        || o.rust_home.as_ref().is_some_and(|v| v != &home)
        || o.project.as_ref().is_some_and(|v| v != &project)
    {
        return Err(CONFLICT.into());
    }
    let pin = pair(&cli, &env::current_exe().map_err(|_| BAD_PAIR)?)?;
    if o.rust_sha256.as_ref().is_some_and(|v| v != &pin) {
        return Err(CONFLICT.into());
    }
    o.rust_cli = Some(cli);
    o.rust_sha256 = Some(pin);
    o.rust_home = Some(home);
    o.core = Some(Core::Rust);
    o.project = Some(project);
    Ok(())
}

fn capabilities() -> Value {
    let supported = cfg!(all(target_os = "linux", target_arch = "x86_64"));
    json!({
        "schema":"kryzz.capabilities/v1","cli_version":RUST_RELEASE,
        "platform":{"os":env::consts::OS,"arch":env::consts::ARCH},
        "contracts":{"project":"kryzz.project/v1","owner":"kryzz.app/v2","exchange":"kryzz.exchange/v2",
            "events":"kryzz.events/v1","desktop_pair":"kryzz.desktop-pair/v1"},
        "features":{"desktop_launch":true,"library":true,"skill_drop_in":true,"project_open":true,
            "manual_handoff":true,"direct_api":true,"opencode_handoff":true,"app_docker_grading":true,"reviewed_export":true,"rollback":true,
            "learning_gate":true,"native_live":false,"parallel_live":false,"host_code":false,
            "in_place_edits":false,"codex_interactive":true,"codex_automated":false},
        "codex":{"answer_formats":["reply","jsonl"],"api_key_fallback":false,"approval_required":true,
            "automated":false,"commands":["status","prepare","handoff","import"],"interactive":true,
            "max_event_bytes":524288,"max_packet_bytes":262144,"quota_verified":false,"schema":"kryzz.codex/v1",
            "status_supported":true,"status_timeout_seconds":8,"verification_requires_docker":true},
        "direct":{"approval_required":true,"credential_source":"process_environment","live_tested":false,
            "max_calls":2,"max_output":8192,"max_request_bytes":65536,"max_response_bytes":524288,
            "max_seconds":90,"max_tokens":100000,"schema":"kryzz.direct/v1",
            "services":[{"credential_env":"OPENROUTER_API_KEY","endpoint":"https://openrouter.ai/api/v1/chat/completions","provider":"openrouter"},
            {"credential_env":"DEEPSEEK_API_KEY","endpoint":"https://api.deepseek.com/chat/completions","provider":"deepseek"},
            {"credential_env":"OPENAI_API_KEY","endpoint":"https://api.openai.com/v1/chat/completions","provider":"openai"}],
            "tools":false,"transport_requires_docker":false,"verification_requires_docker":true},
        "project_commands":["open","status","plan","prompt","send","cancel","check","approve","rollback"],
        "requirements":{"desktop_launch":"verified_sibling_pair","app_docker_grading":"pinned_local_docker_image",
            "build_routes":["manual","alibaba","openrouter","deepseek","openai","codex"],"critic":"rules","reviewer":"rules"},
        "limits":{"calls":2,"grade_seconds":180,"selected_files":32,"editable_files":12,
            "file_bytes":49152,"source_bytes":196608,"prompt_bytes":1600,
            "suffixes":[".js",".mjs",".html",".css",".json"]},
        "storage":{"default":NATIVE,"legacy":LEGACY,"sqlite_migration":false},
        "companion":{"protocol":"0.4.0","platform_supported":supported,"installation":"unchecked",
            "catalog":supported,"probe":supported,"replay_events":supported,"parallel_dry_run":supported,
            "live":false,"worker_sha256":WORKER_PIN,"engine_sha256":supported.then_some(ENGINE_PIN)},
        "live_coding":true,"automatic_fallback":false
    })
}

// The executable is already pinned. Linux starts the verified open inode.
// The Windows handle denies writes and deletes until the process has exited.
fn pinned(cli: &Path, _image: &File, wd: &Path) -> Command {
    #[cfg(target_os = "linux")]
    let mut cmd = {
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        let mut cmd = Command::new(format!("/proc/self/fd/{}", _image.as_raw_fd()));
        cmd.arg0(cli);
        cmd
    };
    #[cfg(not(target_os = "linux"))]
    let mut cmd = Command::new(cli);
    cmd.env_clear()
        .current_dir(wd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
        for k in ["SystemRoot", "WINDIR"] {
            if let Some(v) = env::var_os(k) {
                cmd.env(k, v);
            }
        }
    }
    cmd
}

pub fn project_command(binding: &Binding, wd: &Path) -> Res<(Command, File)> {
    let file = image(&binding.path, &binding.sha256)?;
    #[allow(unused_mut)]
    let mut cmd = pinned(&binding.path, &file, wd);
    // A cleared launcher environment may have no per-user TEMP on Windows.
    #[cfg(windows)]
    cmd.env("TEMP", wd).env("TMP", wd);
    Ok((cmd, file))
}

fn probe(cli: &Path, image: &File, wd: &Path, home: Option<&Path>) -> Res<Value> {
    let mut cmd = pinned(cli, image, wd);
    if let Some(base) = home {
        // A custom location does not identify a user's default home. Avoid
        // falling back to the host account lookup in std::env::home_dir.
        let user = if base.file_name().is_some_and(|n| n == NATIVE) {
            base.parent().ok_or(BAD_HOME)?
        } else {
            wd
        };
        cmd.env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, user)
            .arg("--home")
            .arg(base)
            .args(["--json", "storage"]);
    } else {
        cmd.args(["--json", "capabilities"]);
    }
    read_json(cmd, 5)
}

pub(crate) fn read_json(mut cmd: Command, seconds: u64) -> Res<Value> {
    let mut child = cmd.spawn().map_err(|_| PROBE)?;
    let result = (|| {
        let stdout = child.stdout.take().ok_or(PROBE)?;
        let (tx, rx) = mpsc::sync_channel(1);
        thread::Builder::new()
            .spawn(move || {
                let mut bytes = Vec::new();
                let result = stdout.take(65537).read_to_end(&mut bytes).map(|_| bytes);
                let _ = tx.send(result);
            })
            .map_err(|_| PROBE)?;
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let raw = rx
            .recv_timeout(Duration::from_secs(seconds))
            .map_err(|_| PROBE)?
            .map_err(|_| PROBE)?;
        if raw.len() > 65536 || !raw.ends_with(b"\n") {
            return Err(PROBE.into());
        }
        loop {
            if Instant::now() >= deadline {
                return Err(PROBE.into());
            }
            if let Some(exit) = child.try_wait().map_err(|_| PROBE)? {
                if !exit.success() {
                    return Err(PROBE.into());
                }
                return owner::parse(std::str::from_utf8(&raw).map_err(|_| PROBE)?);
            }
            thread::sleep(Duration::from_millis(10));
        }
    })();
    if result.is_err() && !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

pub fn discover(binding: &Binding, home: &Path) -> Res<Info> {
    trusted(home, false)?;
    let binding = Binding::new(binding.path.clone(), binding.sha256.clone())?;
    let cli = image(&binding.path, &binding.sha256)?;
    // These queries are read-only. This trusted directory is already present
    // even on launchers without a writable system temporary directory.
    let wd = binding.path.parent().ok_or(PROBE)?;
    let caps = probe(&binding.path, &cli, wd, None)?;
    let companion = check_capabilities(&caps)?;
    let storage = probe(&binding.path, &cli, wd, Some(home))?;
    let mut command = pinned(&binding.path, &cli, wd);
    command.args(["--json", "providers", "--role", "build"]);
    let codex = approved_cli().is_ok_and(|p| p == binding.sha256)
        && read_json(command, 5).is_ok_and(|v| codex_route(&v));
    Ok(Info {
        codex,
        legacy: check_storage(&storage, home)?,
        companion,
        direct: caps["features"]["direct_api"] == true
            && approved_cli().is_ok_and(|p| p == binding.sha256),
    })
}

fn codex_route(catalog: &Value) -> bool {
    let Some(rows) = catalog["providers"].as_array() else {
        return false;
    };
    let mut selected = rows.iter().filter(|v| v["id"] == "codex");
    catalog["count"] == rows.len()
        && selected.next().is_some_and(|v| {
            v["project_build"] == "codex_interactive"
                && v["via"] == json!(["cli"])
                && v["roles"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|s| s == "build"))
                && ["base_url", "variable"]
                    .iter()
                    .all(|k| v.get(*k).is_some_and(Value::is_null))
        })
        && selected.next().is_none()
}

fn check_capabilities(caps: &Value) -> Res<bool> {
    if *caps != capabilities() {
        return Err(INCOMPATIBLE.into());
    }
    Ok(caps["companion"]["platform_supported"] == true)
}

fn check_storage(storage: &Value, home: &Path) -> Res<bool> {
    let state = storage["legacy_state"].as_str().ok_or(INCOMPATIBLE)?;
    let native = if home.file_name().is_some_and(|n| n == NATIVE) {
        NATIVE
    } else {
        "custom"
    };
    if !matches!(
        state,
        "directory_present" | "default_directory_not_found" | "unknown"
    ) || *storage
        != json!({"schema":"kryzz.storage/v1","native_home":native,
            "legacy_home":LEGACY,"legacy_state":state,"sqlite_migration":false,
            "live_coding":true,"manual_projects":true})
    {
        return Err(INCOMPATIBLE.into());
    }
    Ok(state == "directory_present")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_capabilities_and_storage_do_not_enable_actions() {
        let caps = capabilities();
        assert_eq!(
            check_capabilities(&caps).unwrap(),
            cfg!(all(target_os = "linux", target_arch = "x86_64"))
        );
        for (field, value) in [
            ("/cli_version", json!("0.4.0-rust.2")),
            ("/automatic_fallback", json!(true)),
            ("/live_coding", json!(false)),
            ("/direct/live_tested", json!(true)),
            ("/direct/services/0/endpoint", json!("altered")),
            ("/features/direct_api", json!(false)),
            ("/features/native_live", json!(true)),
            ("/features/parallel_live", json!(true)),
            ("/features/host_code", json!(true)),
            ("/limits/calls", json!(1)),
            ("/companion/live", json!(true)),
            ("/companion/worker_sha256", json!("0".repeat(64))),
        ] {
            let mut altered = caps.clone();
            *altered.pointer_mut(field).unwrap() = value;
            assert!(check_capabilities(&altered).is_err());
        }
        let mut unknown = caps;
        unknown["features"]["future"] = json!(true);
        assert!(check_capabilities(&unknown).is_err());

        let mut storage = json!({"schema":"kryzz.storage/v1","legacy_home":LEGACY,"native_home":NATIVE,
            "legacy_state":"directory_present","manual_projects":true,"live_coding":true,"sqlite_migration":false});
        let home = Path::new(NATIVE);
        assert!(check_storage(&storage, home).unwrap());
        storage["legacy_state"] = json!("unknown");
        assert!(!check_storage(&storage, home).unwrap());
        storage["sqlite_migration"] = json!(true);
        assert!(check_storage(&storage, home).is_err());
    }

    #[test]
    fn legacy_state_and_parent_traversal_are_rejected_before_access() {
        let temp = tempfile::tempdir().unwrap();
        for invalid in [
            ".kryzz-evolution",
            ".KRYZZ-EVOLUTION/project-local",
            "nested/../other",
        ] {
            let path = temp.path().join(invalid);
            assert!(trusted(&path, false).is_err());
            let mut options = Options {
                rust_home: Some(path),
                ..Default::default()
            };
            assert_eq!(environment(&mut options).unwrap_err(), BAD_HOME);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unsafe_permissions_and_linked_installations_are_rejected() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("test");
        fs::write(&path, b"synthetic").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        trusted(&path, true).unwrap();
        let linked = temp.path().join("alias");
        symlink(&path, &linked).unwrap();
        assert!(trusted(&linked, true).is_err());
        fs::hard_link(&path, temp.path().join("other")).unwrap();
        assert!(trusted(&path, true).is_err());
        let parent = temp.path().join("private");
        fs::create_dir(&parent).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o770)).unwrap();
        assert!(trusted(&parent.join("native"), false).is_err());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    #[ignore = "requires the reviewed .5 Linux x86_64 CLI in KRYZZ_TEST_PROJECT_CLI"]
    fn verified_project_cli_metadata_and_launch_identity() {
        // Re-enter exactly this test as a copied executable in an isolated
        // process, so no tests modify the parent's process-wide environment.
        const CHILD: &str = "KRYZZ_TEST_PAIR_ASSERTION";
        if let Ok(mode) = env::var(CHILD) {
            let mut o = Options::default();
            if mode == "conflict" {
                o.project = Some("different".into());
            }
            let result = environment(&mut o);
            match mode.as_str() {
                "direct" => {
                    result.unwrap();
                    assert!(o.rust_home.is_none() && o.project.is_none());
                    assert_eq!(o.core, Some(Core::Rust));
                    assert_eq!(o.rust_sha256.as_deref(), Some(crate::job::LINUX_PIN));
                }
                "paired" => {
                    result.unwrap();
                    assert_eq!(o.project.as_deref(), Some("garage"));
                    assert_eq!(o.core, Some(Core::Rust));
                    assert_eq!(o.rust_sha256.as_deref(), Some(crate::job::LINUX_PIN));
                    assert_eq!(
                        o.rust_cli,
                        env::var_os("KRYZZ_NATIVE_CLI").map(PathBuf::from)
                    );
                    assert_eq!(o.rust_home, env::var_os("KRYZZ_HOME").map(PathBuf::from));
                }
                "conflict" | "stale" | "mismatch" => assert!(result.is_err()),
                _ => panic!("unexpected test mode"),
            }
            return;
        }

        let source = PathBuf::from(env::var_os("KRYZZ_TEST_PROJECT_CLI").unwrap());
        let pin = crate::job::LINUX_PIN;
        let _reviewed = image(&source, pin).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join(NATIVE);
        let legacy = temp.path().join(LEGACY);
        let bin = temp.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let cli = bin.join("kryzz");
        fs::copy(&source, &cli).unwrap();
        let binding = Binding::new(cli.clone(), pin.into()).unwrap();
        let info = discover(&binding, &home).unwrap();
        assert!(!info.legacy && info.companion);
        fs::create_dir(&legacy).unwrap();
        let sentinel = legacy.join("state.sqlite");
        fs::write(&sentinel, b"synthetic marker").unwrap();
        assert!(discover(&binding, &home).unwrap().legacy);
        assert!(
            !discover(&binding, &temp.path().join("custom"))
                .unwrap()
                .legacy
        );
        assert!(!home.exists() && !temp.path().join("custom").exists());
        assert_eq!(fs::read(&sentinel).unwrap(), b"synthetic marker");
        let wrong = Binding::new(cli.clone(), "0".repeat(64)).unwrap();
        assert!(discover(&wrong, &home).is_err());

        // Synthetic test pair only. Release manifests come from the installer.
        let desktop = bin.join("kryzz-desktop");
        fs::copy(env::current_exe().unwrap(), &desktop).unwrap();
        let mut manifest = json!({"schema":"kryzz.desktop-pair/v1","cli_version":RUST_RELEASE,
            "desktop_version":RUST_RELEASE,"cli_sha256":pin,
            "desktop_sha256":format!("{:x}",Sha256::digest(fs::read(&desktop).unwrap()))});
        fs::write(bin.join(PAIR), manifest.to_string()).unwrap();
        let launch = |mode: &str| {
            let mut cmd = Command::new(&desktop);
            cmd.env_clear()
                .current_dir(temp.path())
                .env(CHILD, mode)
                .env("KRYZZ_HOME", &home)
                .env("KRYZZ_DESKTOP_HOME", &home)
                .env("KRYZZ_PROJECT", "garage")
                .args([
                    "--ignored",
                    "--exact",
                    "paired::tests::verified_project_cli_metadata_and_launch_identity",
                ]);
            if mode != "direct" {
                cmd.env("KRYZZ_NATIVE_CLI", &cli);
            }
            if mode == "mismatch" {
                cmd.env("KRYZZ_HOME", temp.path().join("other"));
            }
            let result = cmd.output().unwrap();
            assert!(
                result.status.success()
                    && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
                "child mode {mode}: {}",
                String::from_utf8_lossy(&result.stdout)
            );
        };
        for mode in ["direct", "paired", "conflict", "mismatch"] {
            launch(mode);
        }
        manifest["desktop_version"] = json!("0.4.0-rust.2");
        fs::write(bin.join(PAIR), manifest.to_string()).unwrap();
        launch("stale");
        manifest["desktop_version"] = json!(RUST_RELEASE);
        manifest["desktop_sha256"] = json!("0".repeat(64));
        fs::write(bin.join(PAIR), manifest.to_string()).unwrap();
        launch("stale");
    }
}
