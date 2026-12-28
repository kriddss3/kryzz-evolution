"""Stage or compare a reviewed .4 test pair. No subprocesses or network access."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import tomllib


DESKTOP = Path(__file__).resolve().parents[1]
VERSION = "0.4.0-rust.4"
PAIR = "bin/kryzz-desktop.pair.json"
# Independently reviewed raw executable and input MANIFEST.sha256 pins.
PINS = {
    "windows": (
        "c299dd0cde67916f11ec5528372623d3d40f644df4da6228bea8d8b86bf62f57",
        "e18552b35b93e551a9a827caf82715a35eb7b699ec204ebd5f736e51a786ab12",
    ),
    "linux": (
        "bf6621486cc4e79f29da73a8ac72d0c35b81d4a9f3f286b8c4ea76631a496dae",
        "32c728b0a20603041d0d371b834d2cf27396a53cf828e6431ac28d582e19fdcd",
    ),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def plain(path):
    meta = path.lstat()
    require(not stat.S_ISLNK(meta.st_mode) and
            not getattr(meta, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
            f"Link or reparse point at {path}")
    return meta


def read(path, pin=None):
    for parent in reversed(path.absolute().parents):
        plain(parent)
    meta = plain(path)
    require(stat.S_ISREG(meta.st_mode) and 0 < meta.st_size <= 128 << 20,
            f"Expected a bounded, nonempty file at {path}")
    data = path.read_bytes()
    require(pin is None or sha(data) == pin, f"SHA-256 mismatch for {path}")
    return data


def native_gui(data, platform):
    require(VERSION.encode() in data, "Expected .4 desktop version missing from binary")
    if platform == "windows":
        pe = int.from_bytes(data[60:64], "little")
        require(data[:2] == b"MZ" and pe >= 64 and
                data[pe:pe + 6] == b"PE\0\0\x64\x86" and
                data[pe + 24:pe + 26] == b"\x0b\x02" and
                data[pe + 92:pe + 94] == b"\x02\0" and not data[pe + 23] & 0x20,
                "Expected x64 PE32+ Windows GUI executable")
    else:
        require(data[:6] == b"\x7fELF\x02\x01" and
                data[16:18] in (b"\x02\0", b"\x03\0") and data[18:20] == b">\0",
                "Expected x86-64 Linux ELF executable")


def payload(platform, core, desktop, desktop_sha256):
    cli_pin, manifest_pin = PINS[platform]
    suffix = ".exe" if platform == "windows" else ""
    require(desktop.name == "kryzz-desktop" + suffix, "Unexpected desktop filename")
    package = tomllib.loads(read(DESKTOP / "Cargo.toml").decode())["package"]
    require(package["name"] == "kryzz-desktop" and package["version"] == VERSION,
            "Review the matching .4 desktop source first")
    cli = read(core / ("kryzz" + suffix), cli_pin)
    gui = read(desktop, desktop_sha256)
    require(sha(gui) != cli_pin, "The CLI cannot be the desktop")
    native_gui(gui, platform)
    pair = dict(schema="kryzz.desktop-pair/v1", cli_version=VERSION,
                desktop_version=package["version"], cli_sha256=cli_pin,
                desktop_sha256=desktop_sha256)
    files = {
        "READ-ME-FIRST.txt": read(DESKTOP / "project-package" / "READ-ME-FIRST.txt"),
        "bin/kryzz" + suffix: cli,
        "bin/kryzz-desktop" + suffix: gui,
        PAIR: (json.dumps(pair, indent=2, sort_keys=True) + "\n").encode(),
        "desktop/LICENSE": read(DESKTOP / "LICENSE"),
        "desktop/THIRD-PARTY-NOTICES.txt": read(DESKTOP / "notices" / f"third-party-{platform}.txt"),
        "skills/LICENSE": read(DESKTOP.parent / "skills-core" / "LICENSE"),
    }
    manifest = read(core / "MANIFEST.sha256", manifest_pin)
    for line in manifest.decode().splitlines():
        digest, name = line.split("  ", 1)
        if name in {"BUILD-CHECK.txt", "LICENSE", "THIRD-PARTY-NOTICES.txt"} or name.startswith("notices/"):
            files["core/" + name] = read(core / name, digest)
    files["MANIFEST.sha256"] = "".join(
        f"{sha(value)}  {name}\n" for name, value in sorted(files.items())
    ).encode()
    return files


def installer_input(files):
    """Make the five inputs to the offline Rust v2 inventory, never authorize them."""
    names = ("bin/kryzz.exe", "bin/kryzz-desktop.exe", PAIR)
    require(all(name in files for name in names), "Windows sibling files required")
    notices = ["desktop/THIRD-PARTY-NOTICES.txt", "core/THIRD-PARTY-NOTICES.txt"]
    notices.extend(sorted(name for name in files if name.startswith("core/notices/")))
    require(len(notices) > 2, "Shared dependency licenses missing")
    require(files["core/LICENSE"] == files["desktop/LICENSE"] == files["skills/LICENSE"],
            "Mismatched license texts")
    content = b""
    for name in notices:
        chunk = files[name]
        chunk.decode("utf-8")
        require(b"\x00" not in chunk, "Invalid attribution text")
        content += b"\n\n---- " + name.encode("ascii") + b" ----\n\n" + chunk
    return {**{name: files[name] for name in names},
            "notices/LICENSE": files["desktop/LICENSE"],
            "notices/THIRD-PARTY-NOTICES.txt": content}


def destination(root):
    require(root.is_absolute() and ".." not in root.parts, "Use an absolute test directory")
    blocked = {".kryzz-evolution", ".kryzz-native", "kryzzevolution", "kryzzevolutionrust"}
    require(not blocked.intersection(s.casefold() for s in root.parts)
            and not root.is_relative_to(DESKTOP.parent), "Keep tests outside installs, state and source")
    for parent in reversed(root.parents):
        meta = plain(parent)
        if os.name == "posix" and parent != Path("/"):
            sticky = parent in {Path("/tmp"), Path("/var/tmp")} and meta.st_mode & stat.S_ISVTX
            require((meta.st_uid in (0, os.geteuid()) and not meta.st_mode & 0o022)
                    or (sticky and meta.st_uid in (0, Path("/").stat().st_uid)),
                    f"Untrusted output parent {parent}")
    if os.name == "nt":
        require(root.parent == Path(os.environ["LOCALAPPDATA"]) and
                re.fullmatch(r"KryzzProjectTest-[A-Za-z0-9_-]+", root.name),
                "Use a fresh KryzzProjectTest-TAG directly under Local AppData")


def verify(root, files):
    def inspect(folder, prefix):
        children = {name[len(prefix):].split("/", 1)[0]
                    for name in files if name.startswith(prefix)}
        require({p.name for p in folder.iterdir()} == children, f"Unexpected contents in {folder}")
        for child in children:
            path = folder / child
            name = prefix + child
            meta = plain(path)
            if os.name == "posix":
                require(meta.st_uid == os.geteuid() and not meta.st_mode & 0o6077,
                        f"Unsafe permissions at {path}")
            if name in files:
                require(meta.st_nlink == 1 and read(path) == files[name], f"Changed file {name}")
                if os.name == "posix" and name.startswith("bin/") and name != PAIR:
                    require(meta.st_mode & stat.S_IXUSR, f"Executable bit missing at {path}")
            else:
                require(stat.S_ISDIR(meta.st_mode), f"Expected directory at {path}")
                inspect(path, name + "/")

    meta = plain(root)
    require(stat.S_ISDIR(meta.st_mode), "Expected a private directory")
    if os.name == "posix":
        require(meta.st_uid == os.geteuid() and not meta.st_mode & 0o077, "Use a private directory")
    inspect(root, "")


def stage(root, files, verify_only):
    destination(root)
    if not verify_only:
        root.mkdir(mode=0o700)  # Exclusive creation. Never replace or merge directories.
        for name, data in files.items():
            path = root / name
            path.parent.mkdir(mode=0o700, exist_ok=True)
            with path.open("xb") as output:
                output.write(data)
            if os.name == "posix":
                path.chmod(0o700 if name.startswith("bin/") and name != PAIR else 0o600)
    verify(root, files)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=PINS)
    parser.add_argument("--core", type=Path, required=True, help="Unmodified extracted .4 CLI directory")
    parser.add_argument("--desktop", type=Path, required=True)
    parser.add_argument("--desktop-sha256", required=True, help="Previously reviewed final binary digest")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--installer-input", action="store_true", help="Prepare unapproved Windows project-pair inventory inputs only")
    parser.add_argument("--verify", action="store_true", help="Compare an existing stage without writing")
    args = parser.parse_args()
    try:
        content = payload(args.platform, args.core, args.desktop, args.desktop_sha256)
        if args.installer_input:
            content = installer_input(content)
        stage(args.out, content, args.verify)
    except (OSError, ValueError, KeyError) as error:
        parser.exit(2, f"Blocked. {error}\n")
    print(f"Verified private {args.platform} x64 test files. No execution or installation.")
    if args.installer_input:
        print("Installer input only. Review the five files before running the Rust inventory tool.")
    else:
        print(f"MANIFEST.sha256  {sha(content['MANIFEST.sha256'])}")
