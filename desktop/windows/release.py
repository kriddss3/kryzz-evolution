"""Build the versioned x64 portable ZIP and generate SHA-256-pinned CMD lines.

Only use a reviewed clean checkout, reviewed local notices and trusted tools.
No network requests, registry edits or system installation occur here.
"""
from __future__ import annotations

import argparse
import base64
import csv
import io
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
DESKTOP = HERE.parent
APP = "KryzzEvolution"
PY_RELEASE = "3.14.9"
# Python.org release table, Windows embeddable package (64-bit)
# https://www.python.org/downloads/release/python-3149/
PY_SHA256 = "3c01d7cfc666f746a6f064f60fb2156ab0ec464d3d738ab796371a46a9bb24a2"
CLI = "0.3.0"
WHEEL_SHA256 = "467e5f6ea973c1c51d4dbd34c6eabc5ceb7979114096f5ef98f5928b0ad8d8ab"
DIST = f"kryzz_evolution-{CLI}.dist-info/"
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9a-z]+(?:[.-][0-9a-z]+)*)?")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def check(test: bool, reason: str) -> None:
    if not test:
        raise ValueError(reason)


def local(path: Path) -> bytes:
    check(path.is_file() and not path.is_symlink(), f"Expected local regular file {path.name}")
    return path.read_bytes()


def check_pe(data: bytes, subsystem: int) -> None:
    """Reject a non-AMD64 executable, DLL, empty entry point or incorrect subsystem."""
    check(data[:2] == b"MZ" and len(data) >= 256, "Expected a Windows PE image")
    pe = struct.unpack_from("<I", data, 60)[0]
    check(pe + 96 <= len(data) and data[pe:pe + 4] == b"PE\0\0", "Invalid PE header")
    machine, sections = struct.unpack_from("<HH", data, pe + 4)
    flags, magic = struct.unpack_from("<HH", data, pe + 22)
    entry = struct.unpack_from("<I", data, pe + 40)[0]
    ui = struct.unpack_from("<H", data, pe + 92)[0]
    check(machine == 0x8664 and magic == 0x20B and sections > 0 and entry > 0
          and flags & 0x2002 == 2 and ui == subsystem, "Expected an AMD64 executable of the correct subsystem")


def runtime(path: Path) -> dict[str, bytes]:
    raw = local(path)
    check(digest(raw) == PY_SHA256, "Official CPython embeddable ZIP hash mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        check(z.testzip() is None, "CPython archive failed CRC")
        check(all(re.fullmatch(r"[\w.-]+", name) for name in z.namelist()), "Bad runtime layout")
        files = {"runtime/" + name: z.read(name) for name in z.namelist()}
    for file in ("python.exe", "python314._pth", "LICENSE.txt", "_sqlite3.pyd", "python314.zip"):
        check("runtime/" + file in files, "Missing runtime component")
    check_pe(files["runtime/python.exe"], 3)
    # Keep Python isolated. No cwd, site packages, user site or environment imports.
    files["runtime/python314._pth"] = b"python314.zip\r\n.\r\n..\\core\r\n"
    return files


def wheel(path: Path) -> tuple[str, dict[str, bytes]]:
    """Stage this pinned, dependency-free, purelib wheel without running build hooks.

    CPython's embeddable distribution omits pip. The wheel has no .data subtree.
    Preserve every original byte, including the entire dist-info directory.
    """
    raw = local(path)
    check(digest(raw) == WHEEL_SHA256, "Kryzz wheel SHA-256 mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        names = z.namelist()
        check(len(set(names)) == len(names) and z.testzip() is None, "Invalid wheel")
        check(all(re.fullmatch(r"kryzz/[a-z_]+\.py", n) or n in {
            DIST + k for k in ("METADATA", "WHEEL", "RECORD", "entry_points.txt",
                               "top_level.txt", "licenses/LICENSE")
        } for n in names), "Unexpected wheel path")
        files = {n: z.read(n) for n in names}
    check(b"Root-Is-Purelib: true" in files[DIST + "WHEEL"], "Expected purelib wheel")
    check(f"Version: {CLI}\n".encode() in files[DIST + "METADATA"], "Wrong CLI version")
    check(b"kryzz = kryzz.cli:main" in files[DIST + "entry_points.txt"], "Wrong entry point")
    check(files[DIST + "licenses/LICENSE"] == local(DESKTOP / "LICENSE"), "License mismatch")
    records = list(csv.reader(io.StringIO(files[DIST + "RECORD"].decode("utf-8"))))
    check(sorted(row[0] for row in records) == sorted(names), "Incomplete wheel inventory")
    for name, identity, length in records:
        if name == DIST + "RECORD":
            check(not identity and not length, "Invalid RECORD self entry")
            continue
        expected = base64.urlsafe_b64encode(hashlib.sha256(files[name]).digest()).rstrip(b"=")
        check(identity == "sha256=" + expected.decode() and int(length) == len(files[name]),
              "Wheel RECORD mismatch")
    return CLI, {"core/" + n: data for n, data in files.items()}


def build(target_dir: Path) -> tuple[Path, Path]:
    check(os.name == "nt", "Use Windows x64 MSVC or provide all three trusted cross-built binaries")
    target = "x86_64-pc-windows-msvc"
    for crate in [DESKTOP, HERE]:
        cmd = ["cargo", "build", "--release", "--locked", "--target", target,
               "--target-dir", str(target_dir), "--manifest-path", str(crate / "Cargo.toml")]
        subprocess.run(cmd, cwd=crate, check=True)
    folder = target_dir / target / "release"
    return folder / "kryzz-desktop.exe", folder


def archive(path: Path, entries: dict[str, bytes]) -> None:
    with zipfile.ZipFile(path, "x", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, data in sorted(entries.items()):
            item = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            item.create_system = 0
            item.external_attr = 0x20
            z.writestr(item, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    with zipfile.ZipFile(path) as z:
        check(z.testzip() is None and sorted(z.namelist()) == sorted(entries), "ZIP verification failed")
        for name, data in entries.items():
            check(z.read(name) == data, "ZIP readback mismatch")


def install_command(filename: str, checksum: str, version: str, published: bool = False,
                    action: str = "install") -> str:
    """Use a private random directory and verify the ZIP before extracting or launching."""
    check(bool(re.fullmatch(r"[0-9a-f]{64}", checksum)), "Bad pin")
    check(bool(re.fullmatch(r"[\w.-]+\.zip", filename)), "Bad ZIP name")
    check(bool(VERSION.fullmatch(version)), "Bad release version")
    check(action in ("install", "uninstall"), "Bad setup action")
    origin = f"https://github.com/kriddss3/kryzz-evolution/releases/download/v{version}/{filename}"
    transfer = (
        f"Invoke-WebRequest -UseBasicParsing -Uri '{origin}' -OutFile $z"
        if published else f"Copy-Item -LiteralPath '.\\{filename}' -Destination $z"
    )
    return (
        'powershell.exe -NoLogo -NoProfile -NonInteractive -Command "'
        "$ErrorActionPreference='Stop';"
        "$d=Join-Path $env:TEMP ('Kryzz-'+[guid]::NewGuid().ToString('N'));"
        "$null=New-Item -ItemType Directory -Path $d;"
        "try{$z=Join-Path $d 'payload.zip';"
        + transfer + ";"
        f"if((Get-FileHash -Algorithm SHA256 -LiteralPath $z).Hash -ne '{checksum}')"
        "{throw 'Kryzz SHA256 mismatch'};"
        "Expand-Archive -LiteralPath $z -DestinationPath $d;"
        f"& (Join-Path $d 'kryzz-setup.exe') {action};"
        "if($LASTEXITCODE -ne 0){throw 'Kryzz setup failed'}"
        '}finally{Remove-Item -LiteralPath $d -Recurse -Force}"'
    )


def smoke(bundle: Path, scratch: Path, version: str) -> None:
    with zipfile.ZipFile(bundle) as z:
        z.extractall(scratch)
    cli = scratch / APP / "bin" / "kryzz.exe"
    home = scratch / "temporary project"
    def run(args, stdin=b""):
        result = subprocess.run(args, input=stdin, cwd=scratch, capture_output=True,
                                check=True, timeout=120)
        return result.stdout
    run([scratch / "kryzz-setup.exe", "verify"])
    check(run([cli, "--version"]).strip().decode() == version, "CLI version mismatch")
    run([cli, "--home", home], b"exit\r\n")
    info = json.loads(run([cli, "--json", "desktop", "--check"]))
    check(info["state"] == "installed" and info["location"] == "explicit" and
          info["desktop_version"] == info["cli_version"] == version, "Portable desktop check failed")
    receipt = json.loads(run([cli, "--home", home, "--json", "demo"]))
    check(receipt["fresh_process"]["passed"] and receipt["model_calls"] == 0, "Offline demo failed")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--version", required=True, help="New release identifier, e.g. 0.3.0-desktop.1")
    p.add_argument("--wheel", required=True, type=Path, help="Verified Kryzz 0.3.0 pure Python wheel")
    p.add_argument("--runtime", required=True, type=Path, help="Pinned x64 embeddable CPython ZIP")
    p.add_argument("--notices", required=True, type=Path, help="Reviewed Rust and toolchain notices")
    p.add_argument("--out", required=True, type=Path, help="Fresh output directory")
    p.add_argument("--prebuilt-gui", type=Path)
    p.add_argument("--prebuilt-tools", type=Path, help="Directory with trusted kryzz.exe and kryzz-setup.exe")
    a = p.parse_args()
    check(bool(VERSION.fullmatch(a.version)), "Invalid version")
    check(bool(a.prebuilt_gui) == bool(a.prebuilt_tools), "Supply both prebuilt options or neither")
    core_version, files = wheel(a.wheel)
    desktop_version = tomllib.loads(local(DESKTOP / "Cargo.toml").decode())["package"]["version"]
    check(desktop_version == core_version and a.version.split("-")[0] == CLI, "Version marker mismatch")
    files["bin/kryzz-desktop.version"] = (desktop_version + "\n").encode("ascii")
    files.update(runtime(a.runtime))
    notices = local(a.notices)
    check(len(notices) > 1024 and bool(notices.decode("utf-8").strip()), "Missing third-party notices")
    files["notices/THIRD-PARTY.txt"] = notices
    files["notices/LICENSE"] = local(DESKTOP / "LICENSE")
    a.out.mkdir(parents=True, exist_ok=False)
    a.out = a.out.resolve()
    with tempfile.TemporaryDirectory(dir=a.out) as tmp:
        gui, tools = ((a.prebuilt_gui, a.prebuilt_tools) if a.prebuilt_gui else build(Path(tmp)))
        for name, path, subsystem in [("kryzz.exe", tools / "kryzz.exe", 3), ("kryzz-desktop.exe", gui, 2)]:
            files["bin/" + name] = local(path)
            check_pe(files["bin/" + name], subsystem)
        setup = local(tools / "kryzz-setup.exe")
        check_pe(setup, 3)
        manifest = dict(schema="kryzz.windows/v1", version=a.version, core=core_version,
                        desktop=desktop_version, wheel_sha256=WHEEL_SHA256,
                        python=PY_RELEASE, python_source_sha256=PY_SHA256,
                        sha256={k: digest(v) for k, v in files.items()})
        files["KRYZZ-RELEASE.json"] = (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()
        entries = {APP + "/" + k: v for k, v in files.items()}
        entries["kryzz-setup.exe"] = setup
        entries["install.cmd"] = local(HERE / "install.cmd").replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        entries["README.txt"] = local(HERE / "USAGE.txt")
        entries["LICENSE"] = files["notices/LICENSE"]
        name = f"Kryzz-Evolution-{a.version}-windows-x64.zip"
        package = a.out.resolve() / name
        archive(package, entries)
        if os.name == "nt":
            smoke(package, Path(tmp) / "smoke", core_version)
            print("Native CLI, desktop --check and offline demo passed. Test the GUI and install separately.")
        else:
            print("Cross-build only. No native Windows execution was tested.")
        sha = digest(package.read_bytes())
        (a.out / "SHA256SUMS").write_text(f"{sha}  {name}\n", encoding="ascii")
        for label, remote, action in [("install-local", False, "install"),
                                      ("uninstall-local", False, "uninstall"),
                                      ("install-after-publication", True, "install")]:
            cmd = install_command(name, sha, a.version, remote, action)
            (a.out / f"{label}.txt").write_text(cmd + "\n", encoding="ascii")
        print(f"{sha}  {name}")


if __name__ == "__main__":
    main()
