# Project desktop verification • 0.4.0-rust.3

**Status** — The Linux manual project workflow was exercised with actual Rust executables and Docker. The Windows x64 pair is an unsigned internal cross-build check. Keep the existing Windows installation. This is a source integration record, with no public release, automatic provider calls or migration.

## Inputs and boundaries

- The parent desktop baseline on `a6499464d97a5b89fd4cba5e223478cce41c56eb` has `desktop/MANIFEST.sha256` digest `d0c220b06d2ce40ebb913b8db161469d114fd12b065b2b807ad539190984285a`. The overlay changes only `desktop/` and includes the unchanged Apache-2.0 license. Existing Windows installer sources, CLI, native engine and sibling skills crate remain separate.
- Reviewed Rust core source archive SHA-256 `70e234216037ced848a1034d62a912a997d9ae2cfbee437cf5db1d25e5bb886c`. The GUI uses the desktop, project and engine contracts supplied with that source. A checkout with an older CLI requires the separate core integration before it can run this project mode.
- Linux x86-64, Rust 1.91.1, eframe 0.32.3, Docker Engine 29.9.2. The trusted local grader image was `sha256:2375986e744fec94ee06da8e6978245a26807ca5916f2c78ec4291f312e53184`. Its runtime proof reported Node v24.22.3, seccomp, UID 65534 and bounded resources. The worker digest was `5e260e85ed88ed54d548262cad653f511ae9b75c0d9989ac1be7e78f5f90ddcb`. These are local test inputs, not registry download instructions.
- The project CLI reports `live_coding=false`, zero calls, no automatic fallback or host execution. No external account, API secret or paid provider request was used. Desktop project operations use Rust with explicit arguments. Python was used for legacy tests, disposable test orchestration and packaging.

## What passed

| Check | Result |
| --- | --- |
| Release Rust tests including opt-in tests | 72 passed, 0 failed, 0 ignored |
| Formatting and clippy | Clean, Linux and Windows-target clippy with warnings denied |
| Release builds | Linux x86-64 and Windows x64 GNU/LLVM GUI |
| Private staging regressions | 4 passed, including wrong platform, subsystem, version, changed bytes, extras and links |
| Linux pair | Matching versions, `desktop --check` launchable. CLI child matched the reviewed file and stayed alive for three seconds on an isolated Xvfb display. |
| Native Linux window | Direct paired executable opened at 1320×826 and 980×700. Captures were produced in the running egui window. |
| Layout and controls | Frame tests at 700, 980, 1320 and 1560 pixels. Tests cover text alternatives, graph identity, one-time failure indications and reduced motion. |
| Migration safety | All six disposable v0.3 files and all five original project files retained identical relative names and SHA-256 hashes. |

### End-to-end evidence

1. **Integrated desktop controller.** An egui test drove the normal background worker and approval sheet against the release Rust core. A fresh two-file project had a nested JavaScript module and an HTML page. The test entered ordinary prose, constructed private checks through the guided editor and JSON, then imported a deterministic operator response. An excluded file and private check remained outside the request. The live Docker verifier passed four checks. The test restarted the review, compared its pin, approved a new copy, saved the patch, restored originals and verified legacy separation.
2. **Real graphical session.** A disposable five-file booking page had three editable and two read-only files. The owner goal contained a currency example that the separate CLI direction parser rejects. The desktop now keeps that owner goal intact and requests plain prose, with a regression test. The final run used “Limit the seat count and announce price changes to screen readers.” The operator copied the scoped request and loaded a known three-file JSON answer tied to the actual one-use ticket. Only the operator answer was simulated. Selection, snapshot, validation, grading, digest checks, export and rollback used the real CLI.
3. **Docker isolation and recovery.** The interactive Linux desktop had no access to the test Docker socket. Its direct attempt cleanly blocked without a score. The command environment shared the same workspace and had Docker. The operator ran the desktop's exact two verifier argument lists there, reloaded the same ticket's CLI verdict in the window, inspected the diff and approved the export, patch save and separate restore. The automated controller test also ran grading directly where Docker was available.
4. **Final run** `app-8719e600ea` passed build, announce, capacity, empty, event, existing, fraction and total. Candidate SHA-256 `b7520aa24827bacffb59dab162fc3a3f84d35bdf9e8bafb94b97dddeab562023`. The approved patch matched raw `review/candidate.diff` with SHA-256 `f420c88f640fc5e8918d5368af9231db696556c5d2871dbc0bcb96c0c610f69f`. The exported folder matched the checked candidate. The rollback folder matched the five source files. The original folder remained unchanged.
5. **Negative cases.** Tests exercised malformed replies, wrong tickets, traversal and unauthorized paths, credential-like content, changed source, changed patch, invalid review approval, failed Docker checks, missing dependencies and a stop during grading. The persistent stop flag was observed. A separate compact-window run withdrew a pending ticket using the real CLI. Reuse after withdrawal and attempts to supply spend flags were rejected in tests. The interactive Alibaba route was saved and withdrawn without calling a provider.
6. **Legacy upgrade rehearsal.** A v0.3 Python demo seeded a disposable `.kryzz-evolution` on Linux. Its `state.sqlite` SHA-256 was `22e1ec0da8c4f89c18d9e5decca2988e7354afbaad01112d192a4b223a53db2c` before and after the runs. `storage` returned `directory_present`, native home `.kryzz-native` and `sqlite_migration=false`. No existing user data was examined. This checks storage coexistence. Windows installer upgrade testing is still outstanding.
7. **Engine diagnostics.** The real optional Linux 0.4.0 companion returned its direct-API catalog via the CLI. Seven labeled replay events reconciled in the controller test. A local builder image probe returned `live_supported=false`. Separately, the pinned standalone OpenCode 2.6.7 Docker workshop used six scripted turns and five tools, generated 21 events and yielded an answer that passed 8/8 after independent grading. That workshop was an offline reference run. No live Windows, paid engine or production subagent result follows from it.

## Matched private artifacts

SHA-256 of the exact bytes staged for integration checks

| File | Linux | Windows |
| --- | --- | --- |
| CLI | `e5241f01407f2314e5be4f4b575f712449477b714c0ab14a5ba136307272cd85` | `1fabd8e4d014e4ffb730c22665b6bfbdb0e37714b6f2ac9d9f16679b8921cce8` |
| GUI | `999d9569cc06aed74c9eef80823ed6f9c5ab2e11b8154b834392907394b76f93` | `ca0fec6d8a476d4c8941c62ce560ffedb3ae13849c9d76e4c6eae0cd149eb52e` |
| `kryzz-desktop.pair.json` | `4693dcbd03af18e7d38577a7c31eb0077a649231e26efac83f5ccb28e8e4e3a3` | `2af16554d14b86deb7ffde81ab0a513d2ca49c63ca724e451516cd31fccd44d7` |
| Stage `MANIFEST.sha256` | `b184e0ccd40b99a5fc39088d6f88d38ff79408bf49fd92040d6378802ab4ecac` | `af18c5a5abd5335815a780d07b10319de5f66ff94df09859824a6738189a01f7` |

The staging verifier re-read every input and output. Both inventories retain the core, project and skills licenses and notices. Comparing the Cargo dependency names and versions for each target with the union of the retained desktop and core inventories found coverage of all external packages. Reconcile notices and code signing again whenever the binary, target, toolchain or dependency versions change.

## Reproduction

Build beside the existing `skills-core/`. For the full Linux test suite, configure the following explicit trusted inputs. The Docker tests use existing local images and temporary project data.

| Environment variable | Value |
| --- | --- |
| `KRYZZ_TEST_PROJECT_CLI` | Reviewed Linux 0.4.0-rust.3 `kryzz` path |
| `KRYZZ_TEST_NATIVE_ENGINE` | Linux 0.4.0 `kryzz-native-engine` path, SHA-256 `3828f7fca0df840babdd94fdb1bf87a33202f660c1ecd8156ecff1c04625e9ba` |
| `KRYZZ_TEST_ENGINE_IMAGE` | Local pinned OpenCode builder image ID with worker `06fd677641797354ef724adadf256a4917c7cab38f7f102ae9d58800c40ce5b5` |
| `KRYZZ_TEST_DOCKER_IMAGE` | Trusted local Linux Node 24 image tag or ID |
| `KRYZZ_TEST_RUST_CLI` | Earlier Linux 0.3.0-rust.1 executable for the previous demo's tests |
| `KRYZZ_TEST_HARNESS` | Clean v0.3 Python public source root or unpacked wheel for compatibility tests |

```sh
cargo fmt --all --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --release --offline --locked -- --include-ignored
cargo build --release --offline --locked
cargo clippy --offline --locked --target x86_64-pc-windows-gnullvm --all-targets -- -D warnings
cargo build --release --offline --locked --target x86_64-pc-windows-gnullvm
```

The Windows checks require the target standard library, a matching LLVM-MinGW compiler, archiver and linker. The internal build linked the C runtime statically with `-C target-feature=+crt-static -C link-arg=-static -C link-arg=-Wl,--no-insert-timestamp` and remapped build paths. The Windows executable headers showed x86-64 PE32+ GUI and console subsystems. No Python runtime or separate engine is bundled. Use [the private test procedure](project-package/README.md) for staging, installation isolation, hash validation and smoke checks.

## Remaining release gates

- On this authenticated X11 host the .3 launcher reported a PID but the window never initialized. Reproduction with the launcher's cleared variables returned `XOpenDisplayFailed`. Direct start from the existing graphical session worked. The launcher forwards a restricted display name and omits `XAUTHORITY`. Its owner should review safe propagation of the local display authorization path and retest a real authenticated session. Do not turn off access controls. The isolated display smoke covers process launch only.
- Test Windows on a clean, non-admin machine with graphics support, standard-path Docker Desktop in Linux container mode, a trusted local Node 24 image and a disposable v0.3 installation. Verify direct and CLI launches, private storage, ACLs, failures, stop, retry policy, export, rollback, update, uninstall and old-data preservation. PowerShell smoke execution, signing, SmartScreen, PATH changes, the final installer and Windows runtime behavior remain unverified.
- The application scope is limited to selected browser-app files with independent owner checks. There is no inline editing of a checkout, automatic provider execution, token stream or real agent tree in these project commands. Keep live routes blocked until a future reviewed CLI contract, platform isolation, billing limits and human consent are tested end to end. No project check promotes a learned rule.

