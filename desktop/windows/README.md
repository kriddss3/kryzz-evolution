# Windows x64 distribution

The portable ZIP contains a native Rust console launcher, the Rust desktop app, the Kryzz CLI, a private CPython runtime, original third-party notices and a native Rust installer. It needs no administrator rights, global Python installation or account. The release builder does not upload anything.

## Install from CMD

Obtain the ZIP and the matching one-line command from a trusted release channel. Check the release SHA-256 independently. A checksum fetched alongside an untrusted ZIP does not establish its origin.

1. In CMD, change to the directory containing the ZIP. Paste the one line from the matching `install-local.txt`. It copies the ZIP to a fresh temporary directory, checks its SHA-256 before extraction, and runs the verified native installer.
2. Open a new CMD window. Use `where kryzz` to confirm the first match is under `%LOCALAPPDATA%\KryzzEvolution\bin`. Run `kryzz` for the interactive harness. Type `exit` to leave it. Run `kryzz desktop --check` to inspect the paired binary without starting it. Run `kryzz desktop` for the GUI.

After the publisher uploads the exact ZIP under its versioned tag and verifies the release URL and digest, the generated `install-after-publication.txt` line can download and install it in one CMD command. This is a release template. No remote release is implied.

The installer writes `%LOCALAPPDATA%\KryzzEvolution` and appends its `bin` directory to the current user's PATH. Existing entries retain their type and order. Open a fresh terminal host or sign out and back in if the shell still has the earlier PATH. The installer makes no system PATH edits. Installation uses no PowerShell policy override, network-executed script or machine-wide runtime.

If you have independently verified and extracted the ZIP, the entire install command in CMD is simply

```cmd
install.cmd
```

The installer runs `kryzz --version` and `kryzz --json desktop --check` against the installed dispatcher before changing PATH. These commands do not open a GUI. A failed check restores the previous installation.

Portable use is also supported. After checking the ZIP digest and extracting it, run these commands from the extracted directory.

```cmd
kryzz-setup.exe verify
KryzzEvolution\bin\kryzz.exe --version
KryzzEvolution\bin\kryzz.exe desktop --check
KryzzEvolution\bin\kryzz.exe desktop
```

## Update, remove and recover

Close Kryzz first. To update, run the install line for a newer verified release. To remove, use the one line from the matching `uninstall-local.txt` beside the original ZIP. Alternatively, run `kryzz-setup.exe uninstall` from the verified extracted release. The installer removes only its own PATH entry and verified package files. CLI and desktop projects in the user profile are preserved.

Setup validates existing and new files before replacement, stages the new tree beside the installation, and restores the old tree on a recoverable PATH write failure. Keep your projects, changes and exports outside the installation folder. Unknown or modified files block replacement. Inspect and move those files to a private backup before retrying. This includes Python caches if another interpreter generated them. If an interrupted install left `KryzzEvolution.previous`, keep both folders until you identify the valid version. If the primary folder is missing, rename the previous folder back. Changes to Python or the harness may invalidate previously pinned tasks. Retain the original release and start a fresh demo project when necessary.

## Launcher and package layout

The managed folder contains the following files.

```text
bin/kryzz.exe
bin/kryzz-desktop.exe
bin/kryzz-desktop.version
core/kryzz/
core/kryzz_evolution-0.3.0.dist-info/
runtime/python.exe
runtime/python314._pth
notices/
KRYZZ-RELEASE.json
```

The native `kryzz.exe` dispatcher starts the private Python interpreter with `-I -B -X utf8 -m kryzz` and the original CLI arguments as separate values. The official 0.3.0 launcher handles `desktop`, resolves the trusted local executable, validates the version marker and starts the GUI with only basic session variables. In portable mode the dispatcher adds an explicit sibling executable path to the basic desktop and check commands. No provider keys, PATH, CLI flags or source data are forwarded to the GUI. The ASCII compatibility marker says `0.3.0` and does not authenticate either binary.

The embedded runtime has no pip. The packager stages this dependency-free pure Python wheel using its standard purelib layout under `core/`. It verifies the complete wheel digest and every entry against the wheel's RECORD, including the original Apache license and package metadata. RECORD itself is copied unchanged. The complete wheel SHA-256 is `467e5f6ea973c1c51d4dbd34c6eabc5ceb7979114096f5ef98f5928b0ad8d8ab`. A new CLI edition requires reviewing the wheel pin, version constants, launcher compatibility marker and installer checks together.

## Build a release

Integrate the whole `desktop/` directory beside the public repository’s `kryzz/` directory. Use a reviewed clean source checkout and the matching v0.3.0 wheel. The builder reads the wheel directly and never copies the checkout’s CLI files. Only the SHA-256-pinned wheel is accepted. No example data, credentials, state databases or user projects are packaged.

On a Windows x64 build host use Rust 1.91.1 with the x64 MSVC toolchain and Visual Studio C++ build tools, Python 3.11 or later, and the pinned [CPython 3.14.9 embeddable ZIP for x64](https://www.python.org/downloads/release/python-3149/). The builder checks the Python.org release digest before opening the archive. Supply reviewed UTF-8 third-party notices for the dependencies and build toolchain used for all three executables. The [embeddable runtime](https://docs.python.org/3/using/windows.html#the-embeddable-package) keeps its license and uses `python314._pth` to limit its import roots to the runtime and bundled CLI.

From this directory, with a fresh output directory name, run the tests and builder.

```cmd
cargo test --locked
set "KRYZZ_TEST_WHEEL=C:\inputs\kryzz_evolution-0.3.0-py3-none-any.whl"
py -3 -B -m unittest -v test_release.py
py -3 -B release.py --version 0.3.0-desktop.1 --wheel C:\inputs\kryzz_evolution-0.3.0-py3-none-any.whl --runtime C:\inputs\python-3.14.9-embed-amd64.zip --notices C:\inputs\third-party-windows.txt --out C:\artifacts\desktop-1
```

The builder compiles the desktop and both native tools with Cargo lockfiles. It checks PE architecture, entry points, subsystem, ZIP integrity, file hashes and readback. On Windows, it also verifies the extracted package and runs the CLI version, interactive shell exit, portable desktop version check and offline demo. On a non-Windows build host, provide the trusted Windows binaries via `--prebuilt-gui PATH_TO_EXE --prebuilt-tools DIRECTORY`. The tools directory must contain `kryzz.exe` and `kryzz-setup.exe`. Cross-builds skip native execution checks.

Before publishing, test the generated local command on a clean Windows account, verify the resolved launcher, open the actual desktop and run its fixture. Test update and uninstall with a preexisting PATH and retained project data. Hash the final signed files after signing if you use code signing. Use a new identifier for any changed archive. Versioned remote commands assume a GitHub release in `kriddss3/kryzz-evolution` tagged with `v` followed by the supplied version. Check the release before distributing its install line.

## Trust boundary

The [PowerShell hash check](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/get-filehash?view=powershell-5.1) covers the whole ZIP including the installer. The release manifest records hashes for the installed payload. This protects integrity relative to a trusted pin and does not replace publisher authentication. The installer assumes a private Windows account and trusted local filesystem. Neither installer nor launcher downloads providers, logs credentials, requests live model usage or changes the harness's verification policy.
