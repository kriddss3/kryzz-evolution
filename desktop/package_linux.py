"""Create a portable x86-64 Linux release from reviewed, local inputs only."""
import argparse
import gzip
import io
import tarfile
import tomllib
from pathlib import Path

from windows.release import DESKTOP, VERSION, check, digest, local, wheel

CLI = b"""#!/usr/bin/python3 -I
import runpy
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "core"))
runpy.run_module("kryzz", run_name="__main__", alter_sys=True)
"""

README = """Kryzz Evolution for Linux x86-64

Verify the archive SHA-256 against the trusted delivery before extracting.
Use a private directory on a trusted system. From this directory run

    sha256sum -c MANIFEST.sha256
    ./bin/kryzz --version
    ./bin/kryzz desktop --check --executable "$PWD/bin/kryzz-desktop"
    ./bin/kryzz desktop --executable "$PWD/bin/kryzz-desktop"

The terminal and GUI use the bundled source of the verified CLI wheel.
The host must supply /usr/bin/python3 with SQLite, Python 3.11 or later,
a suitable glibc, OpenGL, and an X11 or Wayland desktop. The default
desktop location for the CLI is ~/.local/share/KryzzEvolution/bin/.
If the package lives somewhere else use the explicit path above. You
can also run ./bin/kryzz-desktop directly. Use --reduced-motion for
static status indicators.

Choose Run offline to start the built-in demonstration. The displayed
diff, checks and approvals are local. It never contacts a paid provider.
The DEMO graph selector is a synthetic visual preview. Your desktop
projects are stored separately in ~/.kryzz-desktop. Removing the unpacked
directory leaves those projects untouched. Use ./bin/kryzz --help for
the full CLI, which has separate settings and supports explicit live actions.

The project is licensed under Apache-2.0. See LICENSE and notices/.
"""

def package(version, executable, wheel_path, notices, output):
    check(bool(VERSION.fullmatch(version)), "Invalid release name")
    cli_version, files = wheel(wheel_path)
    gui_version = tomllib.loads(local(DESKTOP / "Cargo.toml").decode())["package"]["version"]
    check(cli_version == gui_version == version.split("-")[0], "Version mismatch")
    gui = local(executable)
    check(gui[:6] == b"\x7fELF\x02\x01" and gui[18:20] == b"\x3e\x00", "Expected x86-64 ELF")
    notes = local(notices)
    check(len(notes) > 1024 and notes.decode().strip(), "Missing dependency notices")
    files.update({
        "LICENSE": local(DESKTOP / "LICENSE"),
        "README.txt": README.encode(),
        "bin/kryzz": CLI,
        "bin/kryzz-desktop": gui,
        "bin/kryzz-desktop.version": (gui_version + "\n").encode("ascii"),
        "notices/THIRD-PARTY.txt": notes,
    })
    files["MANIFEST.sha256"] = "".join(
        f"{digest(data)}  {name}\n" for name, data in sorted(files.items())
    ).encode("ascii")
    output.mkdir(exist_ok=True, parents=True)
    name = f"Kryzz-Evolution-{version}-linux-x64.tar.gz"
    path = output / name
    with path.open("xb") as raw, gzip.GzipFile(fileobj=raw, mode="wb", mtime=0) as stream:
        with tarfile.open(mode="w:", fileobj=stream, format=tarfile.USTAR_FORMAT) as archive:
            for key, data in sorted(files.items()):
                info = tarfile.TarInfo("KryzzEvolution/" + key)
                info.size = len(data)
                info.mode = 0o755 if key in ("bin/kryzz", "bin/kryzz-desktop") else 0o644
                archive.addfile(info, io.BytesIO(data))
    with tarfile.open(path, mode="r:gz") as archive:
        check({e.name.removeprefix("KryzzEvolution/"): archive.extractfile(e).read()
               for e in archive} == files, "Tar readback failed")
    print(f"{digest(path.read_bytes())}  {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    parser.add_argument("--executable", required=True, type=Path)
    parser.add_argument("--wheel", required=True, type=Path)
    parser.add_argument("--notices", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    package(args.version, args.executable, args.wheel, args.notices, args.out)
