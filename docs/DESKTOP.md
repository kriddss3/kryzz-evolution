# CLI and Rust desktop distribution contract · 0.3

**This source package provides the CLI and launcher.** The native desktop binary and joint installer are separate release artifacts. Installing the Python wheel alone gives you the terminal. It never downloads or compiles a GUI. The launcher can also run a separately installed compatible companion.

## Joint Windows release

For a complete distribution, extract the verified Windows bundle to a local folder, open CMD there and run the single installer command.

```bat
install.cmd
```

After a successful joint install, open a new CMD window and use these commands.

```bat
kryzz
kryzz desktop --check
kryzz desktop
```

The bare command enters the interactive harness. Type `exit` to return to CMD. The check reads local metadata without starting the GUI. The last command starts the separate native process. The same commands work from a Python installation as `py -3 -m kryzz`, `py -3 -m kryzz desktop --check` and `py -3 -m kryzz desktop`. These are target Windows instructions. The joint installer, Rust app and Windows runtime were outside the CLI tests.

## Layout for the release packager

Distribute the original project's Apache-2.0 LICENSE unchanged alongside the CLI and GUI. Include a third-party notices folder carrying every license and applicable notice required by the actual Rust dependency set, fonts, native libraries and any Python or other bundled runtime. Obtain those from the pinned build inputs. Record their versions and verify the payload against the inventory before release. External artwork, data and separately supplied content keep their original terms. This CLI package includes no Rust dependency tree, interpreter or GUI runtime.

The joint installer should include a trusted Python 3.11+ runtime with SQLite or check for one before changing anything. Use the wheel built from the same edition of the source. Pair it with a verified native Rust binary for the host architecture. Verify payload hashes against an independently trusted release manifest before installing and keep the paths local to the current user.

```text
%LOCALAPPDATA%\KryzzEvolution\
    bin\kryzz-desktop.exe
    bin\kryzz-desktop.version
    cli\Scripts\kryzz.exe
    cli\Scripts\python.exe
```

Only the desktop path is fixed by the launcher. The example uses a dedicated Python environment under `cli`. The joint installer should install the wheel with that environment's Python using `-m pip install --no-index --no-deps` and the full local wheel path. Register only the trusted CLI scripts directory in the user's PATH or install an equivalent native dispatcher. Preserve existing entries. Avoid global changes, privileged installation, shell aliases and commands that interpolate user arguments. Use an installer that can restore the previous release on failure. Verify the installed command with `kryzz --version` and `kryzz desktop --check`. Existing projects and credentials must stay untouched on upgrades and uninstall.

The launcher invokes the absolute `kryzz-desktop.exe` as its sole argument vector element with the binary folder as working directory. No shell, PATH lookup, working-directory search, CLI switches, source text or project context are forwarded. The child receives basic OS session variables only. Provider keys, PATH, model settings and permission flags stay out of the launcher environment. The GUI should resolve any CLI bridge from its trusted installation layout. Each generation still requires the user's explicit consent.

Supply the optional adjacent ASCII file `kryzz-desktop.version` with one line such as `0.3.0`. The major and minor must match the CLI. Missing markers yield **version unverified** and do not prevent startup. If a marker is malformed or incompatible, reinstall matching components. This compatibility hint cannot authenticate a binary. No GUI console or `--version` implementation is required. A successful launch means that the OS accepted the process request. It does not guarantee a rendered window or an intact GUI installation.

## Alternate location and troubleshooting

For a separate trusted Windows install, choose the exact absolute local path explicitly, with the required executable name.

```bat
kryzz desktop --check --executable "%LOCALAPPDATA%\KryzzEvolution\bin\kryzz-desktop.exe"
kryzz desktop --executable "%LOCALAPPDATA%\KryzzEvolution\bin\kryzz-desktop.exe"
```

The explicit selection applies to this command only. Symlinks, junctions, network share paths, relative paths, scripts passed as CMD files and alternate filenames are refused. For POSIX development the default is `~/.local/share/KryzzEvolution/bin/kryzz-desktop`, with an executable bit. A missing binary gives a repair message and exit code 2. Run `kryzz` to keep working in the terminal. Do not substitute downloads from untrusted locations.

The CLI tests use a benign executable on Linux, a mocked Windows path and process call, invalid and missing version markers, and path rejection cases. No native Windows or graphical desktop execution is claimed here.
