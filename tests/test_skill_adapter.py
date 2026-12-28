"""Adapter checks use a private directory and never run a real provider or install a skill."""

import io
import os
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

from kryzz import skill_registry as adapter


class Tty(io.StringIO):
    def isatty(self):
        return True


class Adapter(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.pkg = self.root / "KryzzEvolution"
        self.binary = self.pkg / "bin" / adapter.NAME
        self.binary.parent.mkdir(parents=True)
        self.binary.write_bytes(b"fixture")
        self.binary.chmod(0o700)
        self.enterContext(patch.object(adapter, "__file__", str(self.root / "wheel/kryzz/skill_registry.py")))
        self.enterContext(patch.object(adapter.desktop, "installed_path", return_value=self.binary.with_name("desktop")))
        self.enterContext(patch.dict(os.environ, {
            "KRYZZ_HOME": str(self.root / "home with spaces"),
            "KRYZZ_SKILLS_BIN": str(self.root / "untrusted"),
            "DEEPSEEK_API_KEY": "fixture",
            "KRYZZ_ALLOW_LIVE": "1",
        }))
        self.run_manager = self.enterContext(patch.object(subprocess, "run"))
        self.run_manager.return_value.returncode = 0

    def test_arguments_and_environment_are_bounded(self):
        text = "one & two | three"
        self.assertEqual(adapter.main(["-p", "alpha", "--json", "list", "--search", text]), 0)
        args, options = self.run_manager.call_args
        self.assertEqual(args[0], [
            str(self.binary), "--home", os.environ["KRYZZ_HOME"], "-p", "alpha",
            "--json", "list", "--search", text,
        ])
        self.assertFalse(options["shell"])
        self.assertEqual(options["cwd"], str(self.binary.parent))
        self.assertEqual(options["stdin"], subprocess.DEVNULL)
        self.assertFalse({"PATH", "KRYZZ_SKILLS_BIN", "DEEPSEEK_API_KEY", "KRYZZ_ALLOW_LIVE"} & options["env"].keys())

    def test_explicit_home_precedes_environment_and_stage_is_data(self):
        self.run_manager.return_value.returncode = 7
        path = "file names & data.json"
        self.assertEqual(adapter.main(["--home", str(self.root), "stage", path]), 7)
        self.assertEqual(self.run_manager.call_args.args[0], [
            str(self.binary), "--home", str(self.root), "stage", str(Path(path).absolute()),
        ])

    def test_reviewed_digests_are_passed_to_the_native_manager(self):
        version = "ab" * 32
        approval = "cd" * 32
        for action in ("enable", "disable", "pin", "unpin", "rollback", "dismiss", "remove"):
            with self.subTest(action=action):
                args = [action, "installed/demo", "--expect", version]
                self.assertEqual(adapter.main(args), 0)
                self.assertEqual(self.run_manager.call_args.args[0][-4:], args)
        self.assertEqual(adapter.main(["approve", approval]), 0)
        self.assertEqual(self.run_manager.call_args.args[0][-2:], ["approve", approval])

    def test_only_interactive_shell_can_request_launch(self):
        for inp, out in [(io.StringIO(), Tty()), (Tty(), io.StringIO())]:
            with patch("sys.stdin", inp), redirect_stdout(out):
                adapter.launch(None, "demo")
        with redirect_stderr(io.StringIO()):
            self.assertEqual(adapter.main(["launch"]), 2)
        self.run_manager.assert_not_called()
        with patch("sys.stdin", Tty()), redirect_stdout(Tty()):
            self.assertIsNone(adapter.launch(None, "demo"))
        self.assertEqual(self.run_manager.call_args.args[0][-3:], ["-p", "demo", "launch"])
        self.assertIsNone(self.run_manager.call_args.kwargs["stdin"])

    def test_missing_manager_and_invalid_actions_are_safe(self):
        self.binary.unlink()
        with redirect_stderr(io.StringIO()) as errors:
            self.assertEqual(adapter.main(["list"]), 2)
            self.assertEqual(adapter.main(["not-a-command"]), 2)
            with patch("sys.stdin", Tty()), redirect_stdout(Tty()):
                self.assertIsNone(adapter.launch(None, "demo"))
        self.assertNotIn("not-a-command", errors.getvalue())
        self.assertNotIn(str(self.root), errors.getvalue())
        self.run_manager.assert_not_called()

    def test_development_override_only_matches_own_release_binary(self):
        root = self.root / "source"
        build = root / "skills-core"
        target = build / "target" / "release" / adapter.NAME
        target.parent.mkdir(parents=True)
        (root / "pyproject.toml").touch()
        (build / "Cargo.toml").touch()
        target.write_bytes(b"fixture")
        target.chmod(0o700)
        with patch.object(adapter, "__file__", str(root / "kryzz/skill_registry.py")):
            for bad in [str(self.binary), str(Path("target") / adapter.NAME)]:
                with patch.dict(os.environ, KRYZZ_SKILLS_BIN=bad), redirect_stderr(io.StringIO()):
                    self.assertEqual(adapter.main(["list"]), 2)
            self.run_manager.assert_not_called()
            with patch.dict(os.environ, KRYZZ_SKILLS_BIN=str(target)):
                self.assertEqual(adapter.main(["list"]), 0)
            self.assertEqual(self.run_manager.call_args.args[0][0], str(target))

    def test_portable_package_uses_only_sibling_binary(self):
        (self.pkg / "KRYZZ-RELEASE.json").write_text("{}")
        with (
            patch.object(adapter, "__file__", str(self.pkg / "core/kryzz/skill_registry.py")),
            patch.object(adapter.desktop, "installed_path", side_effect=AssertionError),
        ):
            self.assertEqual(adapter.main(["list"]), 0)
            self.assertEqual(self.run_manager.call_args.args[0][0], str(self.binary))

    def test_redirected_executable_is_blocked(self):
        other = self.binary.with_suffix(".other")
        self.binary.rename(other)
        try:
            self.binary.symlink_to(other)
        except OSError:
            self.skipTest("Local symlinks are unavailable")
        with redirect_stderr(io.StringIO()):
            self.assertEqual(adapter.main(["list"]), 2)
        self.run_manager.assert_not_called()
