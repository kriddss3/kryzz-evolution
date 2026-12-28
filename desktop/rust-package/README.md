# Kryzz native Windows x64 release tools

**No release is approved.** Neither the registry nor any application files change during inventory. All install, package, rollback and uninstall actions require a matching independently reviewed version and manifest digest compiled from `reviewed-releases.txt`.

## Windows project edition

The current desktop uses `--features project-pair` and the `kryzz.rust.windows/v2` format. The two applications each link their Rust skills library. The Linux-only OpenCode helper cannot run on Windows. A project release therefore contains exactly these five files in the installer input directory.

```text
bin/kryzz.exe
bin/kryzz-desktop.exe
bin/kryzz-desktop.pair.json
notices/LICENSE
notices/THIRD-PARTY-NOTICES.txt
```

1. Follow the [staging instructions](../project-package/README.md) for the matched Windows pair. Pass `--installer-input` and a **new** target to the same maintainer staging command. Compare the full notice set against the installer, CLI and GUI dependency trees. The helper combines upstream license files, the original Apache license and both notices. No Python is needed on an installed computer.
2. In `desktop/rust-package`, run `cargo test --locked --offline --features project-pair` and `cargo build --release --locked --offline --features project-pair` on Windows x64. Set `SETUP` to the absolute path of that reviewed setup build. Set `PAYLOAD` to the absolute input directory and `RELEASE_VERSION` to the matched CLI and desktop version. Run `"%SETUP%" inventory "%PAYLOAD%" "%RELEASE_VERSION%"`. The generated v2 release manifest records the version, target and five digests. Inventory checks that the sibling pair file contains canonical UTF-8 JSON with sorted keys, two-space indentation, one final LF and both final binary hashes. Sign applications **before** pairing. Any byte change requires new review.
3. Independently confirm every digest and test this portable pair in a clean Windows x64 account. Include real GUI startup, provider selection and missing key behavior, a separate test-only build for a scripted HTTPS request confined to loopback, independent Docker verification, cancellation, export and preservation of existing legacy data. Never redirect the production transport. Inspect the actual capabilities and storage responses. Stop on mismatches. Never authorize a release from inventory alone.
4. After explicit review only, add the accepted version and manifest digest separated by one space to `reviewed-releases.txt`. Rebuild setup with the same feature, review the setup binary, then set `MANIFEST_SHA256` to the reviewed digest and `NEW_OUTPUT` to an absent directory. On Windows run `"%SETUP%" package "%PAYLOAD%" "%MANIFEST_SHA256%" "%NEW_OUTPUT%"`. The native gates run only local version, capability, desktop, storage and built-in library queries with an empty temporary home and cleared credentials. No program is downloaded, no model is contacted and no GUI is started during packaging.
5. Before release, separately verify the generated ZIP and the one-line CMD command, actual install, upgrade, rollback, PATH behavior and uninstall on Windows. Test with an existing v0.3 deployment. Verify that both application data directories and the earlier installation remain byte-for-byte intact. Cross-compilation does not establish those results.

The native edition uses its own user directory. It leaves the existing `desktop/windows` installer, Python runtime and projects in place. The optional one-line CMD bootstrap uses the Windows-provided PowerShell to verify the local archive and extract it before running setup.

## User workflow after release

Obtain the exact ZIP and the pinned command from a trusted release channel. From a CMD window in the ZIP folder, paste the single line from the authenticated `install-local.txt`. It copies the local ZIP into a fresh temporary directory, checks SHA-256 before extraction, runs the bundled setup and removes the temporary extraction. The digest must come from a trusted source. A command supplied by an untrusted archive can be changed along with that archive.

Alternatively, independently verify the ZIP, extract it into a **new private directory**, and run `install.cmd` there. For portable use, keep the folder together and run `KryzzEvolutionRust\bin\kryzz.exe` directly. `kryzz-rust-setup.exe verify` checks the payload in the adjacent portable folder without installing it.

Close Kryzz before changing an installation. No administrator rights are needed. In a new CMD window, run

```cmd
where.exe kryzz
kryzz --version
kryzz --json desktop --check
kryzz --json library list --scope builtin
kryzz
```

Exit the CLI and use `kryzz desktop` to launch the GUI. A new native user PATH entry precedes other **user** entries. The current directory or a system-wide installation may still take precedence. Check the first `where.exe` result. The direct path is `"%LOCALAPPDATA%\KryzzEvolutionRust\bin\kryzz.exe"`. A pre-existing entry for this directory keeps its original position.

| Operation | Command in the corresponding verified extraction |
| --- | --- |
| Install, repeat or update | `kryzz-rust-setup.exe install` from the desired release |
| Deliberate downgrade | `kryzz-rust-setup.exe rollback` from an earlier approved release |
| Remove managed program files | `kryzz-rust-setup.exe uninstall` |

Keep each verified ZIP. Back up private state independently and use matching builds for older evidence. Installer rollback restores program files only. These commands do not migrate, restore or delete projects. The generated `rollback-local.txt` and `uninstall-local.txt` support the same local ZIP workflow.

## Earlier four-executable design

The following historical design uses the default feature set and v1 manifests. It is retained for separate tool development only. Use the project edition above for the current desktop. Do not mix manifests or setup builds.

Use a clean checkout, Rust 1.91 or newer, a populated locked dependency cache and a trusted Windows x64 toolchain. From `desktop/rust-package` run

```cmd
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
cargo build --release --locked --offline --target x86_64-pc-windows-msvc
set "SETUP=%CD%\target\x86_64-pc-windows-msvc\release\kryzz-rust-setup.exe"
```

Adjust `SETUP` for an external Cargo target directory. Tests use the original `desktop/LICENSE` with LF line endings. Build all four future application binaries from independently reviewed sources. Inspect architecture, signatures, runtime imports and third-party notices. Include required texts for the installer, tools, fonts, embedded data and runtime dependencies. Finish any binary signing before hashing the application files. A packaged setup is a byte-for-byte copy of the executable running the packaging command.

1. Review the desktop's supported Rust CLI version, project format and JSON contracts. Update `desktop/src/runtime.rs` (`RUST_VERSION`) and the desktop Cargo package version to the same **new** version returned by the approved CLI's `--version`. Test GUI pairing and CLI launch in a clean Windows account. The original preview is blocked even if someone adds a digest for it.
2. Prepare a new local input directory with exactly the six files below. Use the official unmodified license. Keep the input, setup and output in separate directories. Set `PAYLOAD` to the absolute input directory and `RELEASE_VERSION` to the independently reviewed CLI version. Supported versions have three numeric fields and an optional lowercase dotted prerelease, with numeric fields up to 32 bits.
3. Run `"%SETUP%" inventory "%PAYLOAD%" "%RELEASE_VERSION%"`. Inventory creates the manifest exclusively and prints its digest. It does not execute the payload. Confirm all six hashes against the reviewed build records. Check the component versions and compatibility independently. Never auto-approve the output of inventory.
4. After review, add one line to `reviewed-releases.txt` containing the release version, one space and the lowercase manifest SHA-256. Rebuild setup from the reviewed source and rerun tests. This list is compiled into setup. For the package command, set `MANIFEST_SHA256` to that reviewed digest and `NEW_OUTPUT` to an absent path with an existing parent.
5. On Windows x64 run `"%SETUP%" package "%PAYLOAD%" "%MANIFEST_SHA256%" "%NEW_OUTPUT%"`. This operation does not install anything. The tool requires both the explicit digest and the built-in review record, stages the payload and runs offline compatibility checks. Only after success does it emit a versioned ZIP, `SHA256SUMS` and three local CMD command files.

The fixed paths under the payload root are

```text
bin/kryzz.exe
bin/kryzz-native-engine.exe
bin/kryzz-skills.exe
bin/kryzz-desktop.exe
notices/LICENSE
notices/THIRD-PARTY-NOTICES.txt
```

The generated `KRYZZ-RUST-RELEASE.json` has exactly four fields. `schema` is `kryzz.rust.windows/v1`, `target` is `x86_64-pc-windows`, `version` is the matched CLI and desktop version, and `sha256` maps those six literal paths to lowercase 64-character digests. Keep the generated JSON bytes intact. The GUI discovers this file one level above its executable directory and verifies its siblings. For development use only, an unbundled desktop can select a reviewed executable with `--core rust --rust-cli ABSOLUTE_PATH --rust-sha256 VERIFIED_DIGEST`.

The outer ZIP includes this directory as `KryzzEvolutionRust` beside the setup executable, `install.cmd` and `README.txt`. The outer ZIP digest protects the bootstrap and setup as well as the payload. Packaging uses a deterministic, uncompressed ZIP32 writer with fixed filenames.

## Native gates and recovery

Packaging and installation run the pinned CLI, engine and skill manager by absolute path with fixed argument arrays, isolated homes, null stdin and a minimal environment. CLI `--version` must return the release version. The engine and skills executable must each report a valid version. CLI `--json desktop --check` must confirm `state=installed` with matching `cli_version` and `desktop_version`. The CLI route `--json library list --scope builtin` must match the direct skills list with a nonempty offline `kryzz.library/v1` catalog. Each check has a 20-second deadline and a 4 MiB output limit. No GUI launch or engine inference occurs in setup. Confirm real desktop launch, engine behavior and user approvals separately before release.

Setup resolves the current user's Local AppData through Windows, verifies exact files and rejects links, reparse points, unowned folders and changed data. A managed marker records the manifest digest and ownership of the user PATH entry. Setup uses a directory lock, stages on the destination volume, preserves the previous directory during verification and restores it on a failed check or registry write. It preserves the registry string type and checks for concurrent PATH edits before writing. Uninstall removes only verified managed files and the entry setup added.

An interruption or locked file may leave a `KryzzEvolutionRust.previous` or `KryzzEvolutionRust.setup` directory. Stop active processes and preserve all copies. Review hashes against the original verified archives and compare the recorded PATH ownership before restoring a known-good directory or removing an empty abandoned lock. Setup refuses to overwrite unresolved recovery data. These checks assume a private account and trusted release source. They do not protect against a malicious process with equivalent write access.

Before any publication, test the pinned command, manual extraction, missing and altered files, clean install, CLI and GUI launch, an existing legacy PATH entry, update, rollback and uninstall on a clean Windows x64 account. Confirm existing private data and other PATH entries survive. Cross-compilation and temporary-directory tests cannot establish those native results.
