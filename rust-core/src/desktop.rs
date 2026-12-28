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

pub(crate) fn image(path: &Path) -> Result<File> {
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

pub(crate) fn verify(mut file: &File, expected: &str) -> Result<()> {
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

pub(crate) fn private(wd: &Path) -> Result<()> {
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

pub(crate) fn isolated(target: &Path, _image: &File, wd: &Path) -> Command {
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

#[cfg(unix)]
mod x11 {
    use super::*;
    use std::{io::Seek, os::unix::fs::MetadataExt};

    // Only Unix-local :display or :display.screen. Exclude hostnames,
    // transports, signed numbers, empty components and ambiguous spellings.
    fn display_number(display: &str) -> Option<&str> {
        let local = display.strip_prefix(':')?;
        let (number, screen) = local.split_once('.').unwrap_or((local, "0"));
        (number.parse::<u16>().ok()?.to_string() == number
            && screen.parse::<u8>().ok()?.to_string() == screen)
            .then_some(number)
    }

    fn authority_name(path: &Path) -> bool {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            return false;
        };
        matches!(name, ".Xauthority" | "Xauthority")
            || [".mutter-Xwaylandauth.", "xauth_"].iter().any(|prefix| {
                name.strip_prefix(prefix).is_some_and(|suffix| {
                    (6..=32).contains(&suffix.len())
                        && suffix.bytes().all(|c| c.is_ascii_alphanumeric())
                })
            })
    }

    fn word(file: &mut File) -> io::Result<u16> {
        let mut bytes = [0; 2];
        file.read_exact(&mut bytes)?;
        Ok(u16::from_be_bytes(bytes))
    }

    // The authority format consists of a family and four length-prefixed
    // fields. Check the entire bounded framing and seek past cookie bytes.
    // Never copy cookies into the environment, logs or a second file.
    fn verify_authority(path: &Path, meta: fs::Metadata, number: &str) -> Result<()> {
        const LIMIT: usize = 64 * 1024;
        const PROTOCOL: &[u8; 18] = b"MIT-MAGIC-COOKIE-1";
        ensure!(
            meta.is_file()
                && meta.nlink() == 1
                && meta.uid() == rustix::process::geteuid().as_raw()
                && matches!(meta.mode() & 0o7777, 0o400 | 0o600),
            "Invalid X11 authority permissions."
        );
        let mut file = File::open(path)?;
        regular(&file, LIMIT)?;
        let opened = file.metadata()?;
        ensure!(
            (opened.dev(), opened.ino(), opened.mode(), opened.uid())
                == (meta.dev(), meta.ino(), meta.mode(), meta.uid()),
            "X11 authority changed."
        );
        let mut found = false;
        while file.stream_position()? < opened.len() {
            let family = word(&mut file)?;
            let address_len = word(&mut file)?;
            file.seek_relative(i64::from(address_len))?;
            let n = usize::from(word(&mut file)?);
            let mut digits = [0u8; 5];
            ensure!(n <= digits.len(), "Invalid X11 display number.");
            file.read_exact(&mut digits[..n])?;
            let mut protocol = [0u8; 18];
            ensure!(word(&mut file)? == 18, "Unexpected X11 protocol.");
            file.read_exact(&mut protocol)?;
            ensure!(
                &protocol == PROTOCOL && word(&mut file)? == 16,
                "Invalid X11 authority."
            );
            file.seek_relative(16)?;
            // FamilyLocal or FamilyWild, scoped to the selected display.
            found |= matches!(family, 256 | 65535) && &digits[..n] == number.as_bytes();
        }
        ensure!(
            found && file.stream_position()? == opened.len(),
            "Missing X11 authority."
        );
        Ok(())
    }

    pub(super) fn configure(
        command: &mut Command,
        display: &str,
        authority: Option<PathBuf>,
        home: Option<PathBuf>,
    ) {
        let Some(number) = display_number(display) else {
            return;
        };
        let explicit = authority.is_some();
        if let Some(path) = authority.or_else(|| home.map(|h| h.join(".Xauthority"))) {
            if !authority_name(&path) || trusted(&path).is_err() {
                return;
            }
            match path.symlink_metadata() {
                Ok(meta) => {
                    if verify_authority(&path, meta, number).is_err() {
                        return;
                    }
                    command.env("XAUTHORITY", path);
                }
                // An access-controlled local display can have no authority
                // file. Never replace an explicit but unusable path.
                Err(e) if !explicit && e.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return,
            }
        }
        command.env("DISPLAY", display);
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::{symlink, PermissionsExt};

        fn synthetic(path: &Path, family: u16, number: &str) {
            let mut record = family.to_be_bytes().to_vec();
            for field in [
                b"local".as_slice(),
                number.as_bytes(),
                b"MIT-MAGIC-COOKIE-1",
                &[0xa5; 16],
            ] {
                record.extend((field.len() as u16).to_be_bytes());
                record.extend(field);
            }
            fs::write(path, record).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        }

        fn configured(display: &str, file: Option<&Path>, home: &Path) -> usize {
            let mut cmd = Command::new("unused");
            cmd.env_clear();
            configure(
                &mut cmd,
                display,
                file.map(PathBuf::from),
                Some(home.to_owned()),
            );
            cmd.get_envs().count()
        }

        #[test]
        fn only_local_x11_displays_and_matching_authorities() {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let default = home.join(".Xauthority");
            assert_eq!(configured(":7", None, home), 1);
            synthetic(&default, 256, "7");
            assert_eq!(configured(":7.0", None, home), 2);
            for display in [
                "", ":.", ":7.", ":7.0.1", ":+7", ":7.256", ":65536", "host:7", "tcp/:7", ":7\n",
                ":8",
            ] {
                assert_eq!(configured(display, None, home), 0, "{display:?}");
            }
            for name in ["Xauthority", ".mutter-Xwaylandauth.ZE2t1o", "xauth_123ABC"] {
                let path = home.join(name);
                synthetic(&path, 65535, "7");
                assert_eq!(configured(":7", Some(&path), home), 2);
            }
            // No implicit fallback to the good default file on explicit failure.
            let path = home.join("Xauthority");
            synthetic(&path, 0, "7");
            assert_eq!(configured(":7", Some(&path), home), 0);
            synthetic(&path, 256, "7");
            let bytes = fs::read(&path).unwrap();
            for invalid in [
                bytes[..bytes.len() - 1].to_vec(),
                [bytes.as_slice(), b"!"].concat(),
                vec![0; 65537],
            ] {
                fs::write(&path, invalid).unwrap();
                assert_eq!(configured(":7", Some(&path), home), 0);
            }
        }

        #[test]
        fn rejects_links_unsafe_permissions_and_unrelated_files() {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let auth = home.join(".Xauthority");
            synthetic(&auth, 256, "1");
            let other = home.join("unrelated");
            synthetic(&other, 256, "1");
            for path in [other, PathBuf::from(".Xauthority"), home.join("Xauthority")] {
                assert_eq!(configured(":1", Some(&path), home), 0);
            }
            let linked = home.join("Xauthority");
            symlink(&auth, &linked).unwrap();
            assert_eq!(configured(":1", Some(&linked), home), 0);
            fs::remove_file(&linked).unwrap();
            fs::hard_link(&auth, &linked).unwrap();
            assert_eq!(configured(":1", None, home), 0);
            fs::remove_file(&linked).unwrap();
            for mode in [0o640, 0o604, 0o700] {
                fs::set_permissions(&auth, fs::Permissions::from_mode(mode)).unwrap();
                assert_eq!(configured(":1", None, home), 0);
            }
            fs::set_permissions(&auth, fs::Permissions::from_mode(0o400)).unwrap();
            assert_eq!(configured(":1", None, home), 2);
        }

        // No X server, GUI or user display is involved. Bind the destination
        // first, then inspect a real client's initial setup message only.
        #[cfg(target_os = "linux")]
        #[test]
        #[ignore = "requires /usr/bin/xdpyinfo and Linux abstract Unix sockets"]
        fn synthetic_x11_client_handshake() -> io::Result<()> {
            use std::{
                os::{
                    linux::net::SocketAddrExt,
                    unix::net::{SocketAddr, UnixListener},
                },
                time::{Duration, Instant},
            };
            let dir = tempfile::tempdir()?;
            let (number, listener) = (48000..49000)
                .find_map(|n| {
                    let address = format!("/tmp/.X11-unix/X{n}");
                    if Path::new(&address).symlink_metadata().is_ok() {
                        return None;
                    }
                    let addr = SocketAddr::from_abstract_name(address.as_bytes()).ok()?;
                    Some((n, UnixListener::bind_addr(&addr).ok()?))
                })
                .expect("private display number");
            listener.set_nonblocking(true)?;
            let auth = dir.path().join(".mutter-Xwaylandauth.Test01");
            synthetic(&auth, 65535, &number.to_string());
            let mut cmd = Command::new("/usr/bin/xdpyinfo");
            cmd.env_clear()
                .current_dir(dir.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            configure(&mut cmd, &format!(":{number}.0"), Some(auth), None);
            assert_eq!(cmd.get_envs().count(), 2);
            let mut child = cmd.spawn()?;
            let inspect = || -> io::Result<[u8; 48]> {
                let deadline = Instant::now() + Duration::from_secs(3);
                loop {
                    match listener.accept() {
                        Ok((mut client, _)) => {
                            client.set_read_timeout(Some(Duration::from_secs(2)))?;
                            let mut hello = [0u8; 48];
                            client.read_exact(&mut hello)?;
                            return Ok(hello);
                        }
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(e) => return Err(e),
                    }
                }
            };
            let packet = inspect();
            let _ = child.kill();
            child.wait()?;
            let hello = packet?;
            assert_eq!(u16::from_ne_bytes([hello[2], hello[3]]), 11);
            assert_eq!(&hello[12..30], b"MIT-MAGIC-COOKIE-1");
            assert!(hello[32..] == [0xa5; 16]);
            Ok(())
        }
    }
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
            x11::configure(
                &mut command,
                &display,
                env::var_os("XAUTHORITY").map(PathBuf::from),
                env::var_os("HOME").map(PathBuf::from),
            );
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
