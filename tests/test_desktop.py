"""Launcher behavior with no real GUI, installed tool, credential or external network."""

import io
import os
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

from kryzz import cli, desktop
from kryzz.core import Blocked, parse


class Desktop(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.directory = self.root / "Program Files & apps"
        self.directory.mkdir()
        self.binary = self.directory / ("kryzz-desktop.exe" if os.name == "nt" else "kryzz-desktop")
        self.binary.write_bytes(b"fixture")
        self.binary.chmod(0o700)
        self.marker = self.binary.with_name("kryzz-desktop.version")
        self.marker.write_text("0.3.0\n")

    def test_windows_layout_and_direct_argv(self):
        with (
            patch.object(desktop, "WINDOWS", True),
            patch.dict(os.environ, {"LOCALAPPDATA": str(self.root), "DEEPSEEK_API_KEY": "synthetic"}),
            patch.object(subprocess, "CREATE_NEW_PROCESS_GROUP", 512, create=True),
            patch("kryzz.desktop.subprocess.Popen") as spawn,
        ):
            expected = self.root / "KryzzEvolution" / "bin" / "kryzz-desktop.exe"
            expected.parent.mkdir(parents=True)
            expected.write_bytes(b"placeholder")
            self.assertEqual(desktop.installed_path(), expected)
            result = desktop.launch()
            self.assertIsNone(result["desktop_version"])
            self.assertEqual(spawn.call_args.args, ([str(expected)],))
            options = spawn.call_args.kwargs
            self.assertFalse(options["shell"])
            self.assertEqual(options["cwd"], str(expected.parent))
            self.assertNotIn("PATH", options["env"])
            self.assertNotIn("DEEPSEEK_API_KEY", options["env"])

    def test_missing_file_ignores_path_and_cwd(self):
        err = io.StringIO()
        with (
            patch.dict(os.environ, {"PATH": str(self.directory)}),
            patch("kryzz.desktop.installed_path", return_value=self.root / self.binary.name),
            patch("kryzz.desktop.subprocess.Popen") as spawn,
            redirect_stderr(err),
        ):
            self.assertEqual(cli.main(["desktop"]), 2)
            spawn.assert_not_called()
        self.assertIn("0.3.x", err.getvalue())
        self.assertIn("docs/DESKTOP.md", err.getvalue())
        self.assertNotIn(str(self.root), err.getvalue())

    def test_wrong_name_relative_traversal_no_fallback(self):
        for path in [
            self.binary.name,
            self.binary.with_suffix(".cmd"),
            self.root / ".." / self.binary.name,
            self.directory,
        ]:
            with self.assertRaises(Blocked):
                desktop.launch(path)

    def test_incompatible_or_malformed_marker_blocks_before_start(self):
        with patch("kryzz.desktop.subprocess.Popen") as spawn:
            for version in ["0.2.1", "0.3.bad", "", "v0.3.0", "0.3.1" + "x" * 45]:
                self.marker.write_text(version)
                with self.assertRaises(Blocked):
                    desktop.launch(self.binary)
            spawn.assert_not_called()

    def test_reject_links_even_above_executable(self):
        link = self.root / "alternate"
        try:
            link.symlink_to(self.directory, target_is_directory=True)
        except OSError:
            self.skipTest("Host disallows symlink creation.")
        with self.assertRaises(Blocked):
            desktop.inspect(link / self.binary.name)
        self.marker.unlink()
        self.marker.symlink_to(self.binary)
        with self.assertRaises(Blocked):
            desktop.inspect(self.binary)

    def test_cli_check_never_launches_or_creates_state(self):
        out = io.StringIO()
        home = self.root / "absent"
        with patch("kryzz.desktop.subprocess.Popen") as spawn, redirect_stdout(out):
            self.assertEqual(
                cli.main(
                    [
                        "--json",
                        "--home",
                        str(home),
                        "desktop",
                        "--check",
                        "--executable",
                        str(self.binary),
                    ]
                ),
                0,
            )
            spawn.assert_not_called()
        self.assertFalse(home.exists())
        self.assertEqual(parse(out.getvalue())["desktop_version"], "0.3.0")

    def test_os_failure_is_reported_safely(self):
        with (
            patch("kryzz.desktop.subprocess.Popen", side_effect=OSError("hidden")),
            self.assertRaisesRegex(Blocked, "launch failed"),
        ):
            desktop.launch(self.binary)

    @unittest.skipIf(os.name == "nt", "The real test fixture uses an absolute POSIX shebang.")
    def test_actual_entry_point_starts_benign_companion_without_extra_args(self):
        self.binary.write_text(
            "#!"
            + sys.executable
            + "\nimport os,sys,pathlib\nassert 'DEEPSEEK_API_KEY' not in os.environ\nassert len(sys.argv)==1\npathlib.Path('ran.txt').write_text('launched')\n"
        )
        env = {**os.environ, "DEEPSEEK_API_KEY": "synthetic"}
        cmd = [sys.executable, "-m", "kryzz", "desktop", "--executable", str(self.binary)]
        result = subprocess.run(cmd, env=env, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 0)
        self.assertIn(b"desktop started", result.stdout)
        flag = self.directory / "ran.txt"
        for _ in range(150):
            if flag.exists() and flag.read_bytes() == b"launched":
                break
            time.sleep(0.02)
        self.assertEqual(flag.read_bytes(), b"launched")
