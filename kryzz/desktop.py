"""Optional companion launcher. No network, shell, PATH lookup or implicit installation."""

import os
import re
import stat
import subprocess
from pathlib import Path

from . import __version__
from .core import Blocked, require

WINDOWS = os.name == "nt"
EXPECTED = ".".join(__version__.split(".")[:2])
GUIDE = f"Use the matching {EXPECTED}.x desktop bundle. See docs/DESKTOP.md."


def installed_path():
    if WINDOWS:
        root = os.environ.get("LOCALAPPDATA")
        require(root and Path(root).is_absolute(), "Missing a local application folder. " + GUIDE)
        return Path(root) / "KryzzEvolution" / "bin" / "kryzz-desktop.exe"
    return Path.home() / ".local" / "share" / "KryzzEvolution" / "bin" / "kryzz-desktop"


def regular(path):
    """Reject redirects even if a symlink, junction or other reparse point exists above the file."""
    for part in (*reversed(path.parents), path):
        info = part.lstat()
        require(
            not stat.S_ISLNK(info.st_mode)
            and not (getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT),
            "Desktop paths cannot contain redirects. " + GUIDE,
        )
    require(
        stat.S_ISREG(info.st_mode), "Expected a regular desktop executable or version file. " + GUIDE
    )
    return info


def inspect(executable=None):
    default = executable is None
    target = installed_path() if default else Path(executable)
    name = "kryzz-desktop.exe" if WINDOWS else "kryzz-desktop"
    require(
        target.is_absolute()
        and ".." not in target.parts
        and target.name == name
        and not str(target).startswith(("//", "\\\\"))
        and (
            not WINDOWS or all(":" not in v and not v.endswith((" ", ".")) for v in target.parts[1:])
        ),
        f"Choose a trusted absolute local path ending in {name}. " + GUIDE,
    )
    try:
        regular(target)
        require(WINDOWS or os.access(target, os.X_OK), "Desktop executable is not runnable. " + GUIDE)
        version_file = target.with_name("kryzz-desktop.version")
        version = None
        try:
            size = regular(version_file).st_size
        except FileNotFoundError:
            pass
        else:
            require(0 < size <= 32, "Invalid desktop version marker. " + GUIDE)
            version = version_file.read_text(encoding="ascii").strip()
            require(
                re.fullmatch(r"[0-9]+[.][0-9]+[.][0-9]+", version)
                and version.startswith(EXPECTED + "."),
                "Incompatible desktop version. " + GUIDE,
            )
    except (OSError, UnicodeError) as err:
        raise Blocked(
            "Desktop app is missing or unreadable. "
            + GUIDE
            + " An alternate install can use desktop --executable FULL_PATH."
        ) from err
    return target, dict(
        location="user" if default else "explicit", cli_version=__version__, desktop_version=version
    )


def environment():
    # Pass desktop session basics only. Never forward API keys, search paths or model settings.
    names = (
        "SystemRoot",
        "SYSTEMROOT",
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
    )
    return {k: os.environ[k] for k in names if k in os.environ}


def launch(executable=None, *, check=False):
    binary, details = inspect(executable)
    if check:
        return dict(details, state="installed")
    try:
        subprocess.Popen(
            [str(binary)],
            shell=False,
            close_fds=True,
            cwd=str(binary.parent),
            env=environment(),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=not WINDOWS,
            creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if WINDOWS else 0,
        )
    except OSError as err:
        raise Blocked(
            "Desktop launch failed. Check system compatibility and file permissions. " + GUIDE
        ) from err
    return dict(details, state="started")
