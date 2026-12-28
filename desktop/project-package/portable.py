"""Build a private Windows x64 smoke ZIP and a separate hash-bound CMD line.

No network, native invocation, installer, script execution or automatic update.
The maintainer must verify both input binaries and communicate the ZIP digest
and generated command independently of the downloaded archive.
"""
import argparse
import io
from pathlib import Path
import re
import zipfile

import stage

NAME = "Kryzz-Codex-rust5-x64.zip"
PS = r'"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command '


def command(pin):
    stage.require(re.fullmatch("[0-9a-f]{64}", pin), "Expected an independent SHA-256")
    # Lock the actual ZIP against replacement on Windows and decompress the
    # same pinned stream. Use a fresh directory with no inherited app state.
    code = (
        "$ErrorActionPreference='Stop';"
        f"$f=[IO.File]::OpenRead((Join-Path $PWD '{NAME}'));"
        "try{"
        f"if((Get-FileHash -InputStream $f -Algorithm SHA256).Hash -ne '{pin}'){{throw 'ZIP hash mismatch'}};"
        "$f.Position=0;"
        "Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem;"
        "$l=[Environment]::GetFolderPath('LocalApplicationData');"
        r"if($l -notmatch '^[A-Za-z]:\\'){throw 'Local profile required'};"
        "for($a=[IO.DirectoryInfo]::new($l);$a;$a=$a.Parent){if($a.Attributes -band 1024){throw 'Linked profile'}};"
        "$d=Join-Path $l ('KryzzOwnerTest-'+[guid]::NewGuid().ToString('N'));"
        "$null=New-Item -ItemType Directory -Path $d;"
        "$z=[IO.Compression.ZipArchive]::new($f,[IO.Compression.ZipArchiveMode]::Read);"
        "[IO.Compression.ZipFileExtensions]::ExtractToDirectory($z,$d);$z.Dispose()"
        "}finally{$f.Dispose()};"
        "Write-Output $d;"
        r"$k=Join-Path $d 'bin\kryzz.exe';"
        "$h=Join-Path $d '.kryzz-native';"
        "$p=(& $k --home $h -p owner-test --json desktop --check | ConvertFrom-Json);"
        "if($LASTEXITCODE -ne 0 -or -not $p.launchable -or $p.location -ne 'sibling' "
        f"-or $p.cli_version -ne '{stage.VERSION}' -or $p.desktop_version -ne $p.cli_version)"
        "{throw 'Pair check failed'};"
        "& $k --home $h -p owner-test --json desktop;"
        "if($LASTEXITCODE -ne 0){throw 'Launch failed'}"
    )
    stage.require(not any(c in code for c in '"\r\n%!') and len(code) < 7000, "Unsafe CMD syntax")
    return PS + '"' + code + '"'


def pack(files):
    stage.require("bin/kryzz.exe" in files and "bin/kryzz-desktop.exe" in files
                  and stage.PAIR in files, "Expected the reviewed Windows pair")
    names = set()
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        for name, data in sorted(files.items()):
            stage.require(re.fullmatch("[a-zA-Z0-9._/-]+", name)
                          and all(part and not part.endswith(".") for part in name.split("/"))
                          and name.lower() not in names, "Unsafe ZIP path")
            names.add(name.lower())
            item = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            item.create_system = 3
            item.external_attr = 0o100600 << 16
            archive.writestr(item, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    with zipfile.ZipFile(out) as archive:
        stage.require(archive.namelist() == sorted(files)
                      and all(archive.read(n) == data for n, data in files.items()),
                      "ZIP round trip failed")
    return out.getvalue()


def deliver(core, desktop, pin, out):
    files = stage.payload("windows", core, desktop, pin)
    stage.installer_input(files)  # Also check all license and notice inputs.
    archive = pack(files)
    digest = stage.sha(archive)
    line = command(digest)
    stage.destination(out)
    out.mkdir(mode=0o700)
    (out / NAME).write_bytes(archive)
    (out / "Owner-test-CMD.txt").write_bytes((line + "\r\n").encode("ascii"))
    stage.read(out / NAME, digest)
    return digest, line


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", type=Path, required=True)
    parser.add_argument("--desktop", type=Path, required=True)
    parser.add_argument("--desktop-sha256", required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    digest, line = deliver(args.core, args.desktop, args.desktop_sha256, args.out)
    print(f"{digest}  {NAME}")
    print(line)

