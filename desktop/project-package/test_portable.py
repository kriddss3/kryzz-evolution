"""Verify a staged .5 ZIP and simulate only its PowerShell extraction on Linux.

The test executes no archive entry. It substitutes the Windows profile path,
preserves a temporary v0.3 tree, and parses the entire unmodified payload.
Native Windows PowerShell 5.1, CMD and process launch still need a PC test.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

import portable
import stage


def inventory(folder):
    return {str(p.relative_to(folder)): stage.sha(p.read_bytes()) for p in folder.rglob("*") if p.is_file()}


def run(ps, cwd, cmd, env, success=True):
    result = subprocess.run([ps, "-NoLogo", "-NoProfile", "-NonInteractive", "-Command", cmd],
                            cwd=cwd, env=env, stdin=subprocess.DEVNULL, text=True,
                            capture_output=True, check=False, timeout=45)
    if (result.returncode == 0) != success:
        raise RuntimeError(result.stderr[:400])
    if not success:
        stage.require("ZIP hash mismatch" in result.stderr, "Wrong failure reason")
    return result.stdout.strip()


def verify(package, pin, ps):
    stage.require(os.name == "posix" and ps.is_absolute(), "Use a local PowerShell 7 on Linux")
    path = package / portable.NAME
    raw = stage.read(path, pin)
    cmd = portable.command(pin)
    stage.require((package / "Owner-test-CMD.txt").read_bytes() == (cmd + "\r\n").encode(),
                  "Expected the independent one-line command")
    code = cmd[len(portable.PS) + 1:-1]
    stage.require(all(x not in code.lower() for x in
                      ("invoke-expression", "download", "executionpolicy", "$env:path", "setx", "desktop --install")),
                  "Unexpected command")
    with zipfile.ZipFile(path) as z:
        files = {name: z.read(name) for name in z.namelist()}
        stage.require(z.testzip() is None and portable.pack(files) == raw, "Noncanonical ZIP")
    expected = "".join(f"{stage.sha(data)}  {name}\n" for name, data in sorted(files.items())
                       if name != "MANIFEST.sha256").encode()
    stage.require(files["MANIFEST.sha256"] == expected, "Unreviewed bytes")
    pair = json.loads(files[stage.PAIR])
    for name in ("kryzz", "kryzz-desktop"):
        image = files["bin/" + name + ".exe"]
        pe = int.from_bytes(image[60:64], "little")
        role = "cli" if name == "kryzz" else "desktop"
        stage.require(image[:2] == b"MZ" and image[pe:pe+6] == b"PE\0\0\x64\x86"
                      and image[pe+24:pe+26] == b"\x0b\x02"
                      and image[pe+92:pe+94] == (b"\x03\0" if role == "cli" else b"\x02\0")
                      and pair[role + "_sha256"] == stage.sha(image)
                      and pair[role + "_version"] == stage.VERSION, "Invalid pair")
    stage.require(pair["cli_sha256"] == stage.PINS["windows"][0], "Unreviewed core")
    stage.require(set(n for n in files if n.endswith((".cmd", ".ps1", ".dll", ".exe", ".bat")))
                  == {"bin/kryzz.exe", "bin/kryzz-desktop.exe"}, "Unexpected extra executable")
    stage.installer_input(files)
    print(f"PASS  {len(files)} exact ZIP entries, notice inventories, x64 PE32+ GUI and console pair, SHA-256.")
    with tempfile.TemporaryDirectory(prefix="Owner test ") as tmp:
        root = Path(tmp)
        legacy, app = root / ".kryzz-evolution", root / "AppData" / "Local"
        previous = app / "KryzzEvolution"
        for base, name in ((legacy, "state.sqlite"), (previous, "bin/kryzz.exe"), (root, ".kryzz-native/example")):
            f = base / name
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(b"disposable legacy marker")
        old = {p: inventory(p) for p in [legacy, previous, root / ".kryzz-native"]}
        shell = {"HOME": str(root), "PATH": "/usr/bin:/bin", "POWERSHELL_TELEMETRY_OPTOUT": "1",
                 "POWERSHELL_UPDATECHECK": "Off", "KRYZZ_SIM_PROFILE": str(app),
                 "KRYZZ_SIM_COMMAND": code, "KRYZZ_SIM_SCRIPT": str(Path(__file__).with_name("smoke.ps1").resolve())}
        check = (
            "$e=$null;$t=$null;"
            "[void][System.Management.Automation.Language.Parser]::ParseInput($env:KRYZZ_SIM_COMMAND,[ref]$t,[ref]$e);"
            "if($e.Count -ne 0){throw 'CMD payload parse error'};"
            "[void][System.Management.Automation.Language.Parser]::ParseFile($env:KRYZZ_SIM_SCRIPT,[ref]$t,[ref]$e);"
            "if($e.Count -ne 0){throw 'PowerShell script parse error'};$PSVersionTable.PSVersion.ToString()"
        )
        version = run(ps, root, check, shell)
        print(f"PASS  Linux PowerShell {version} parsed the CMD payload and full maintainer smoke script.")
        begin = code.index("$l=[Environment]")
        end = code.index("for($a=", begin)
        extraction = code[:begin] + "$l=$env:KRYZZ_SIM_PROFILE;" + code[end:code.index("$k=Join-Path")]
        stage.require("kryzz.exe" not in extraction and "ExtractToDirectory" in extraction, "Unexpected invocation")
        path = root / portable.NAME
        path.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
        run(ps, root, extraction, shell, False)
        stage.require(not list(app.glob("KryzzOwnerTest-*")), "Wrote files on wrong digest")
        path.write_bytes(raw)
        outputs = set()
        for _ in range(2):
            where = Path(run(ps, root, extraction, shell))
            stage.require(where.parent == app and where not in outputs
                          and re.fullmatch("KryzzOwnerTest-[0-9a-f]{32}", where.name), "Reused a test directory")
            outputs.add(where)
            stage.require(inventory(where) == {k: hashlib.sha256(v).hexdigest() for k, v in files.items()},
                          "Byte drift after extraction")
        stage.require(all(inventory(p) == snapshot for p, snapshot in old.items()), "Changed legacy or native tree")
        print("PASS  Corrupt ZIP rejected before extraction. Two fresh paths with spaces, preserved legacy CLI and both data trees.")
        print("LIMIT  Windows launch and profile guard not executed here. No real account, API, installer or PATH changes.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--expected", required=True)
    parser.add_argument("--pwsh", type=Path, required=True)
    args = parser.parse_args()
    verify(args.package, args.expected, args.pwsh)

