"""Small argv adapter for the native skill manager. No registry policy lives here."""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

from . import desktop
from .core import Blocked, require, slug

NAME = "kryzz-skills.exe" if os.name == "nt" else "kryzz-skills"
ACTIONS = (
    "list", "show", "check", "settings", "stage", "review", "approve", "enable", "disable",
    "pin", "unpin", "rollback", "dismiss", "remove", "reference", "make", "help",
)
UNAVAILABLE = "Skill manager unavailable. Install the matching Kryzz tools or use the terminal."


def _binary():
    root = Path(__file__).absolute().parents[1]
    if root.name == "core" and (root.parent / "KRYZZ-RELEASE.json").is_file():
        # Both installed and portable packages have a fixed sibling bin directory.
        binary = root.parent / "bin" / NAME
    elif (
        os.environ.get("KRYZZ_SKILLS_BIN")
        and (root / "pyproject.toml").is_file()
        and (root / "skills-core" / "Cargo.toml").is_file()
    ):
        binary = root / "skills-core" / "target" / "release" / NAME
        require(Path(os.environ["KRYZZ_SKILLS_BIN"]) == binary, UNAVAILABLE)
    else:
        binary = desktop.installed_path().with_name(NAME)
    require(
        binary.is_absolute() and ".." not in binary.parts
        and not str(binary).startswith(("//", "\\\\"))
        and (os.name != "nt" or all(":" not in s and not s.endswith((" ", ".")) for s in binary.parts[1:])),
        UNAVAILABLE,
    )
    desktop.regular(binary)  # Reject symlinks, junctions and other redirected ancestors.
    require(os.name == "nt" or os.access(binary, os.X_OK), UNAVAILABLE)
    return binary


def _interactive():
    return bool(sys.stdin and sys.stdout and sys.stdin.isatty() and sys.stdout.isatty())


def _run(home, project, as_json, action, tail):
    try:
        binary = _binary()
        args = [str(binary)]
        home = home if home is not None else os.environ.get("KRYZZ_HOME")
        if home is not None:
            require(bool(home), "Invalid skill home.")
            args += ["--home", str(Path(home).expanduser().absolute())]
        if project is not None:
            args += ["-p", slug(project)]
        if as_json:
            args.append("--json")
        if action in ("stage", "make") and len(tail) == 1 and not tail[0].startswith("-"):
            tail = [str(Path(tail[0]).expanduser().absolute())]
        # Neither provider credentials nor permission flags are inherited.
        keys = (
            "SystemRoot", "WINDIR", "USERPROFILE", "LOCALAPPDATA", "HOME", "TEMP", "TMP",
            "TMPDIR", "LANG", "LC_ALL", "NO_COLOR",
        )
        result = subprocess.run(
            [*args, action, *tail],
            shell=False,
            cwd=str(binary.parent),
            env={key: os.environ[key] for key in keys if key in os.environ},
            stdin=None if not as_json and _interactive() else subprocess.DEVNULL,
            close_fds=True,
            check=False,
        )
        return result.returncode if result.returncode >= 0 else 130
    except KeyboardInterrupt:
        print("Skill command interrupted.", file=sys.stderr)
        return 130
    except (Blocked, OSError, ValueError, RuntimeError, subprocess.SubprocessError):
        print(UNAVAILABLE, file=sys.stderr)
        return 2


def launch(home, project):
    """Offer the Rust review prompt only to a human using an interactive shell."""
    if _interactive():
        _run(home, project, False, "launch", [])


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Invalid skill command. Use library --help. Values suppressed.\n")


def main(argv=None):
    parser = _Parser(
        prog="kryzz library",
        description="Manage reviewed skill packages with the native Kryzz manager.",
        allow_abbrev=False,
    )
    parser.add_argument("--home")
    parser.add_argument("-p", "--project")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("action", choices=ACTIONS)
    parser.add_argument("arguments", nargs=argparse.REMAINDER, metavar="ARG")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return int(exc.code or 0)
    return _run(args.home, args.project, args.json, args.action, args.arguments)


if __name__ == "__main__":
    raise SystemExit(main())
