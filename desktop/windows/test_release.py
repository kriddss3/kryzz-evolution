"""Offline release checks. No network, system installation or registry writes."""
import os
import tempfile
from pathlib import Path
import unittest
import zipfile

import release


class Packaging(unittest.TestCase):
    def test_cmd_checks_pin_before_extraction_and_execution(self):
        for fetch in (False, True):
            cmd = release.install_command("demo.zip", "1" * 64, "0.3.0-test.1", fetch)
            self.assertEqual(cmd.count("\n"), 0)
            self.assertIn("Get-FileHash -Algorithm SHA256", cmd)
            self.assertLess(cmd.index("Get-FileHash"), cmd.index("Expand-Archive"))
            self.assertLess(cmd.index("Expand-Archive"), cmd.index("kryzz-setup.exe"))
            self.assertNotIn("ExecutionPolicy", cmd)
            self.assertNotIn("Invoke-Expression", cmd)
            self.assertIn("Invoke-WebRequest" if fetch else r"'.\demo.zip'", cmd)

    def test_no_untrusted_cmd_input(self):
        for name, pin, version in [
            ("demo.zip", "", "0.3.0"),
            ("a'$(dir)'.zip", "a" * 64, "0.3.0"),
            ("demo.zip", "a" * 64, "0.3.0'&other"),
        ]:
            with self.assertRaises(ValueError):
                release.install_command(name, pin, version)

    def test_modified_runtime_and_wrong_executable_rejected(self):
        with tempfile.TemporaryDirectory() as t:
            path = Path(t) / "untrusted.zip"
            path.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                release.runtime(path)
        with self.assertRaises(ValueError):
            release.check_pe(b"\x7fELF", 2)

    def test_wrong_or_modified_wheel_rejected_before_opening(self):
        with tempfile.TemporaryDirectory() as t:
            path = Path(t) / "kryzz_evolution-0.3.0-py3-none-any.whl"
            path.write_bytes(b"incorrect")
            with self.assertRaisesRegex(ValueError, "wheel SHA-256 mismatch"):
                release.wheel(path)

    @unittest.skipUnless(os.getenv("KRYZZ_TEST_WHEEL"), "Set KRYZZ_TEST_WHEEL to the verified 0.3.0 wheel")
    def test_pinned_wheel_metadata_preserved(self):
        path = Path(os.environ["KRYZZ_TEST_WHEEL"])
        version, files = release.wheel(path)
        self.assertEqual(version, "0.3.0")
        with zipfile.ZipFile(path) as wheel:
            self.assertEqual(len(files), len(wheel.namelist()))
            for name in wheel.namelist():
                self.assertEqual(files["core/" + name], wheel.read(name))
        self.assertIn("core/kryzz/desktop.py", files)
        self.assertEqual(files["core/" + release.DIST + "licenses/LICENSE"],
                         (release.DESKTOP / "LICENSE").read_bytes())

    def test_install_cmd_has_no_user_argument_forwarding(self):
        text = (release.HERE / "install.cmd").read_text()
        self.assertIn('"%~dp0kryzz-setup.exe" install', text)
        self.assertNotIn("%*", text)
        self.assertIn("DisableDelayedExpansion", text)

    def test_archive_round_trip_and_no_overwrite(self):
        with tempfile.TemporaryDirectory() as t:
            first = Path(t) / "one.zip"
            second = Path(t) / "two.zip"
            items = {"bin/b": b"two", "bin/a": b"one"}
            release.archive(first, items)
            release.archive(second, dict(reversed(list(items.items()))))
            self.assertEqual(first.read_bytes(), second.read_bytes())
            with zipfile.ZipFile(first) as z:
                self.assertEqual(z.namelist(), ["bin/a", "bin/b"])
            with self.assertRaises(FileExistsError):
                release.archive(first, items)


if __name__ == "__main__":
    unittest.main()
