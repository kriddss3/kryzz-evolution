"""Linux maintainer tests. Uses real CLI inputs and synthetic, never-run GUI headers."""

import argparse
import json
import os
from pathlib import Path
import tempfile
import unittest

import stage

inputs = None


def fixture(platform):
    data = bytearray(256)
    if platform == "windows":
        data[:2] = b"MZ"
        data[60] = 64
        data[64:70] = b"PE\0\0\x64\x86"
        data[88:90] = b"\x0b\x02"
        data[156] = 2
    else:
        data[:6] = b"\x7fELF\x02\x01"
        data[16:20] = b"\x03\0\x3e\0"
    return bytes(data) + stage.VERSION.encode()


@unittest.skipUnless(os.name == "posix", "Run staging tests on Linux")
class TestStage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.out = self.base / "new test"

    def test_release_inputs(self):
        if inputs is None:
            self.skipTest("Pass both extracted CLI directories to test_stage.py")
        for target, core in vars(inputs).items():
            gui = self.base / ("kryzz-desktop.exe" if target == "windows" else "kryzz-desktop")
            gui.write_bytes(fixture(target))
            pin = stage.sha(gui.read_bytes())
            with self.assertRaises(ValueError):
                stage.payload(target, core, gui, "0" * 64)
            files = stage.payload(target, core, gui, pin)
            pair = json.loads(files[stage.PAIR])
            self.assertEqual(pair, dict(schema="kryzz.desktop-pair/v1", cli_version=stage.VERSION,
                                        desktop_version=stage.VERSION, cli_sha256=stage.PINS[target][0],
                                        desktop_sha256=pin))
            if target == "windows":
                inp = stage.installer_input(files)
                self.assertEqual(len(inp), 5)
                tree = self.base / "offline input"
                stage.stage(tree, inp, False)
                stage.stage(tree, inp, True)
                self.assertEqual(json.loads((tree / stage.PAIR).read_bytes()), pair)
                for name, text in files.items():
                    if "THIRD-PARTY" in name or name.startswith("core/notices/"):
                        self.assertIn(text, inp["notices/THIRD-PARTY-NOTICES.txt"])
            else:
                with self.assertRaises(ValueError):
                    stage.installer_input(files)
            out = self.base / target
            stage.stage(out, files, False)
            stage.stage(out, files, True)
            self.assertEqual((out / "core/LICENSE").read_bytes(), (core / "LICENSE").read_bytes())
            self.assertEqual((out / "core/BUILD-CHECK.txt").exists(), target == "windows")
            (out / stage.PAIR).write_bytes(b"{}")
            with self.assertRaises(ValueError):
                stage.stage(out, files, True)

    def test_wrong_platform_version_or_subsystem(self):
        gui = fixture("windows")
        for bad in [fixture("linux"), gui[:-1], gui[:156] + b"\x03" + gui[157:]]:
            with self.assertRaises(ValueError):
                stage.native_gui(bad, "windows")

    def test_no_merge_and_no_extra_files(self):
        files = {"bin/test": b"test"}
        stage.stage(self.out, files, False)
        (self.out / "bin/unexpected.dll").write_bytes(b"x")
        with self.assertRaises(FileExistsError):
            stage.stage(self.out, files, False)
        with self.assertRaises(ValueError):
            stage.stage(self.out, files, True)

    def test_no_links_or_old_installs(self):
        for name in (".kryzz-evolution", ".kryzz-native", "KryzzEvolution", "KryzzEvolutionRust"):
            with self.assertRaises(ValueError):
                stage.destination(self.base / name / "test")
        files = {"bin/test": b"test"}
        stage.stage(self.out, files, False)
        (self.base / "extra").hardlink_to(self.out / "bin/test")
        with self.assertRaises(ValueError):
            stage.stage(self.out, files, True)
        (self.base / "link").symlink_to(self.out)
        with self.assertRaises(ValueError):
            stage.stage(self.base / "link", files, True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in stage.PINS:
        parser.add_argument("--" + name, type=Path, required=True)
    inputs = parser.parse_args()
    unittest.main(argv=["test_stage.py"], verbosity=2)
