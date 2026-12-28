//! Desktop installation inspection and explicit launch. The pair manifest
//! detects mismatched builds. Trust in the installer and its directory is
//! still required, since a digest alone cannot authenticate a publisher.
use crate::{parse, read, regular, safe_path, slug, Project};
use anyhow::{ensure, Context, Result};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{mpsc, LazyLock},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PAIR: &str = "kryzz-desktop.pair.json";
const MAX_IMAGE: usize = 1024 * 1024 * 1024;
static DESKTOP_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^0\.4\.(?:0|[1-9][0-9]*)(?:-rust\.(?:0|[1-9][0-9]*))?$").unwrap()
});

// Only inspect explicit local absolute paths or fixed installation names.
fn trusted(path: &Path) -> Result<()> {
    ensure!(path.is_absolute(), "Choose an absolute desktop path.");
    safe_path(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let me = rustix::process::geteuid().as_raw();
        let root = fs::metadata("/")?.uid();
        for (depth, p) in path.ancestors().enumerate() {
            let m = match p.symlink_metadata() {
                Ok(m) => m,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            // A system sticky directory may contain a protected install dir,
            // never the executable or manifest directly.
            // In a user namespace the mount root and system temp directory
            // can have an overflow UID. Never trust files owned by that UID.
            let mount_root = p == Path::new("/") && m.uid() == root;
            let system_temp = (p == Path::new("/tmp") || p == Path::new("/var/tmp"))
                && (m.uid() == 0 || m.uid() == root);
            let sticky = (depth >= 2 || depth == 1 && path.is_dir())
                && system_temp
                && m.is_dir()
                && m.mode() & 0o1000 != 0;
            ensure!(
                (mount_root || sticky || m.uid() == 0 || m.uid() == me)
                    && (sticky || m.mode() & 0o022 == 0)
                    && (m.is_dir() || m.mode() & 0o6000 == 0),
                "Unsafe desktop installation permissions."
            );
        }
    }
    Ok(())
}

fn image(path: &Path) -> Result<File> {
    trusted(path)?;
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Expected a desktop executable."
    );
    let mut open = File::options();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.share_mode(1); // FILE_SHARE_READ only while verifying and starting.
    }
    let file = open.open(path)?;
    regular(&file, MAX_IMAGE)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            file.metadata()?.mode() & 0o111 != 0,
            "Desktop file is not runnable."
        );
    }
    Ok(file)
}

fn verify(mut file: &File, expected: &str) -> Result<()> {
    let mut header = [0; 4];
    file.read_exact(&mut header)?;
    // Reject scripts even when the manifest matches their bytes.
    #[cfg(windows)]
    let native = header.starts_with(b"MZ");
    #[cfg(target_os = "macos")]
    let native = matches!(
        u32::from_be_bytes(header),
        0xcffaedfe | 0xfeedfacf | 0xcafebabe | 0xcafebabf
    );
    #[cfg(not(any(windows, target_os = "macos")))]
    let native = header == *b"\x7fELF";
    ensure!(native, "Expected a native desktop pair.");
    let mut hash = Sha256::new();
    hash.update(header);
    let copied = io::copy(&mut file.take(MAX_IMAGE as u64), &mut hash)?;
    ensure!(
        copied + 4 <= MAX_IMAGE as u64 && expected == format!("{:x}", hash.finalize()),
        "Executable integrity check failed."
    );
    Ok(())
}

fn installation(sibling: &Path, explicit: Option<&Path>) -> Result<(PathBuf, &'static str)> {
    if let Some(path) = explicit {
        ensure!(
            path.file_name() == sibling.file_name(),
            "Unexpected desktop executable name."
        );
        return Ok((path.to_owned(), "explicit"));
    }
    let pair = sibling.with_file_name(PAIR);
    safe_path(sibling)?;
    safe_path(&pair)?;
    if sibling.try_exists()? || pair.try_exists()? {
        return Ok((sibling.to_owned(), "sibling"));
    }
    #[cfg(windows)]
    let user = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let user = env::home_dir().map(|home| home.join(".local/share"));
    let legacy = user
        .context("Missing user installation directory.")?
        .join("KryzzEvolution/bin")
        .join(sibling.file_name().unwrap());
    Ok((legacy, "user"))
}

fn workdir(base: &Path, project: &str) -> Result<PathBuf> {
    slug(project)?;
    let wd = base.join(".desktop-runtime");
    trusted(&wd)?;
    Project::open_read(base, project)?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&wd)?;
    private(&wd)?;
    Ok(wd)
}

fn private(wd: &Path) -> Result<()> {
    trusted(wd)?;
    ensure!(wd.is_dir(), "Choose a private working directory.");
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = wd.metadata()?;
        ensure!(
            m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o077 == 0,
            "Working directory must be private."
        );
    }
    Ok(())
}

fn isolated(target: &Path, _image: &File, wd: &Path) -> Command {
    #[cfg(target_os = "linux")]
    let mut command = {
        use std::{os::fd::AsRawFd, os::unix::process::CommandExt};
        // Execute the open, verified image even if its name changes.
        let mut command = Command::new(format!("/proc/self/fd/{}", _image.as_raw_fd()));
        command.arg0(target);
        command
    };
    #[cfg(not(target_os = "linux"))]
    let mut command = Command::new(target);
    command
        .env_clear()
        .current_dir(wd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// The caller supplies a trusted, built-in digest and must hold the returned
/// file through spawn. This path has no dependency on a desktop manifest.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) fn pinned_engine(path: &Path, expected: &str, cwd: &Path) -> Result<(Command, File)> {
    ensure!(
        path.file_name().and_then(|s| s.to_str()) == Some("kryzz-native-engine"),
        "Unexpected engine name."
    );
    private(cwd)?;
    let engine = image(path)?;
    verify(&engine, expected)?;
    Ok((isolated(path, &engine, cwd), engine))
}

fn start(mut command: Command, cli: &Path, base: &Path, project: &str) -> Result<u32> {
    command
        .env("KRYZZ_NATIVE_CLI", cli)
        .env("KRYZZ_DESKTOP_HOME", base)
        .env("KRYZZ_HOME", base)
        .env("KRYZZ_PROJECT", project);
    #[cfg(windows)]
    for key in ["SystemRoot", "WINDIR"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    #[cfg(unix)]
    {
        if let Ok(display) = env::var("DISPLAY") {
            if display.strip_prefix(':').is_some_and(|s| {
                !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            }) {
                command.env("DISPLAY", display);
            }
        }
        if let Ok(name) = env::var("WAYLAND_DISPLAY") {
            if slug(&name).is_ok() {
                command.env("WAYLAND_DISPLAY", name);
            }
        }
        if let Some(runtime) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
            if private(&runtime).is_ok() {
                command.env("XDG_RUNTIME_DIR", runtime);
            }
        }
    }
    // The interactive shell may live for hours. Start on the waiting thread
    // so failure to create a thread cannot leave an unreaped child.
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("desktop-wait".into())
        .spawn(move || match command.spawn() {
            Ok(mut child) => {
                let _ = tx.send(Ok(child.id()));
                let _ = child.wait();
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        })?;
    Ok(rx.recv()??)
}

/// Inspect an installed desktop. Only a verified sibling can be launched,
/// and only when the caller explicitly selected launch instead of check.
pub fn launch(check: bool, executable: Option<&Path>, base: &Path, project: &str) -> Result<Value> {
    let cli = env::current_exe()?;
    let sibling = cli.with_file_name(format!("kryzz-desktop{}", env::consts::EXE_SUFFIX));
    let (target, location) = installation(&sibling, executable)?;
    let desktop = image(&target)?;
    let manifest = target.with_file_name(PAIR);
    trusted(&manifest)?;
    if !manifest.try_exists()? {
        ensure!(
            check,
            "A verified desktop pair is required to launch. Use desktop --check."
        );
        let marker = target.with_file_name("kryzz-desktop.version");
        trusted(&marker)?;
        let version = if marker.try_exists()? {
            let v = String::from_utf8(read(&marker, 32)?)?.trim().to_owned();
            ensure!(
                v.strip_prefix("0.3.")
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())),
                "Incompatible desktop version."
            );
            Some(v)
        } else {
            None
        };
        return Ok(
            json!({"state":"installed","location":location,"cli_version":VERSION,
            "desktop_version":version,"launchable":false}),
        );
    }
    ensure!(
        target == sibling,
        "Desktop pair must be installed beside the running CLI."
    );
    let pair = parse(&read(&manifest, 4096)?)?;
    ensure!(
        pair.as_object().is_some_and(|o| o.len() == 5)
            && pair["schema"] == "kryzz.desktop-pair/v1"
            && pair["cli_version"] == VERSION
            && pair["desktop_version"]
                .as_str()
                .is_some_and(|v| DESKTOP_VERSION.is_match(v))
            && ["cli_sha256", "desktop_sha256"]
                .iter()
                .all(|key| pair[*key].as_str().is_some_and(|s| s.len() == 64
                    && s.bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))),
        "Invalid or incompatible desktop pair."
    );
    let running = image(&cli)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let current = fs::metadata("/proc/self/exe")?;
        let installed = running.metadata()?;
        ensure!(
            (current.dev(), current.ino()) == (installed.dev(), installed.ino()),
            "The installed CLI has changed."
        );
    }
    verify(&desktop, pair["desktop_sha256"].as_str().unwrap())?;
    verify(&running, pair["cli_sha256"].as_str().unwrap())?;
    let mut result = json!({"state":"installed","location":location,"cli_version":VERSION,
        "desktop_version":pair["desktop_version"],"launchable":true});
    if !check {
        let command = isolated(&target, &desktop, &workdir(base, project)?);
        // current_exe already supplied an absolute, link-checked local path.
        // Windows canonicalize would add a verbatim prefix rejected by the bridge.
        let pid = start(command, &cli, base, project)?;
        result["state"] = json!("launched");
        result["pid"] = json!(pid);
    }
    Ok(result)
}
