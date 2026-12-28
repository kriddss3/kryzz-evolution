# Project desktop verification • 0.4.0-rust.4

**For integration review only.** The Rust desktop and CLI prepare a real project request, accept a single explicit API approval or a manual response, and gate export on independent checks. No external provider, account, model availability, billing or Windows runtime was tested. No user project, installed copy or PATH was touched. No end-user update is authorized.

## Scope and results

The overlay targets `desktop/` on `a6499464d97a5b89fd4cba5e223478cce41c56eb` and includes the unchanged project license. The baseline `desktop/MANIFEST.sha256` has SHA-256 `d0c220b06d2ce40ebb913b8db161469d114fd12b065b2b807ad539190984285a`. Use the separate, matching Rust core source archive with SHA-256 `016bf5bdbea00640178b2de9488e378c2b25f56e7c25c12ec85892e0c24e88e9`. No change to the core, skills crate, old Windows installer or external reference image is included.

| Check | Result |
| --- | --- |
| Release desktop test suite on Linux x86-64 | 79 passed, 0 failed. The one isolated HTTPS test was filtered out here. |
| Private test transport | One additional test passed across six local TLS scenarios. No nonlocal API call. |
| Linux build and launch | Rust 1.91.1 and eframe 0.32.3. Both versions matched. The CLI launched the verified executable on its own Xvfb display and it stayed alive through the three-second smoke check. |
| Windows x64 | GNU/LLVM cross-builds. GUI and console PE32+ x86-64 subsystems, imports, CLI digest, pair and file inventories checked statically. |
| Formatting and clippy | Rustfmt clean. Linux and Windows desktop and v2 setup target checks passed with warnings denied. |
| Staging | Four tests passed for exact inputs, version and platform, extra files, changed bytes and linked paths. Both real pairs staged and reverified. |
| Setup simulation | 15 project-pair and 14 historical tests passed on Linux. Temporary install trees, earlier install and state sentinels, simulated PATH, upgrade, rollback, uninstall, interrupted setup and recovery. |
| Release control | Generated and compared the five-file Windows setup input. The unapproved package request was correctly rejected. No installer distributed. |

### How the real workflow was tested

1. The reviewed stock Linux CLI prepared one-use tickets with all three real provider routes. Tests inspected exact transport bytes and authorization, checked withdrawal, rejected changed approval inputs and exercised manual and OpenCode handoffs. A fresh multi-file manual project ran the GUI worker, owner checks in Docker, verdict reload, export, patch save and rollback. The separate Linux helper supplied real replay diagnostics. No live capability was inferred from them.
2. The stock transport fixes its destination. In an isolated copy only, the core's existing test transport was compiled to use a pinned ephemeral certificate, synthetic authorization and IPv4 loopback. A separate desktop test copy pinned that CLI. The six scenarios used real Rust TLS, the desktop worker and egui approval controls. OpenRouter and OpenAI scripted answers passed four Docker checks each. OpenAI proposal files were also loaded through the separate import action. A DeepSeek HTTP 401, a cancelled stalled OpenAI request and an out-of-scope OpenRouter answer were blocked. A structurally valid DeepSeek answer failed independent grading and could not export. Tests checked no submission before approval, no retry, no owner data in requests and no raw error reflected. Production packages contain no test redirect or test credentials.
3. An interactive Linux window at 1320×826 used the private test transport with visible local-test labels. The task asked to keep ordinary costs, clamp negative charges to zero and add a USD label. The local endpoint received only `index.html`, `site.css` and `src/rate.js`. CSS was read-only. A fourth file and the private checks stayed local. The raw body matched the reviewed SHA-256 `bb0d31881362df4d70f5290cb861fa53154fec24252caacd0939c123c3534b20`. The server supplied the answer and usage numbers. No remote model was involved.
4. The graphical session lacked Docker access and correctly blocked with no score. The same session's displayed CLI arguments ran in the Docker-enabled command environment. Reloading the verdict in the original window showed **4/4** for build, currency, negative and usual. Run `app-13db07a466` had candidate SHA-256 `836fb7aa95558769c61047dd2a55145d55d8b089592632114eb0fb61cfbe39d8`. The exported copy matched the verified candidate and the saved patch matched `candidate.diff` with SHA-256 `ff63ee9beab40dd5b381a373c1afb7170c8031e2bc26a59c439870b58671127e`. The separate rollback copy matched all three originals. The automated worker tests also graded directly with Docker.
5. The verifier used local Docker Engine 29.9.2 and image `sha256:2375986e744fec94ee06da8e6978245a26807ca5916f2c78ec4291f312e53184` with Node v24.22.3, seccomp, UID 65534 and resource limits. Worker SHA-256 was `5e260e85ed88ed54d548262cad653f511ae9b75c0d9989ac1be7e78f5f90ddcb`. These identify local evidence only.
6. The 980×700 native Linux window paired with the unmodified CLI showed the missing key, exact DeepSeek destination, model and terminal approval review. The operator cancelled without approving a billable command and withdrew the ticket. The interactive captures preceded a final path-quoting fix. The updated builds passed the regression suite including the JSON fallback for punctuation. No Windows screenshot or authorized external terminal execution is claimed.
7. A disposable v0.3 demo provided six legacy files including `state.sqlite` with SHA-256 `22e1ec0da8c4f89c18d9e5decca2988e7354afbaad01112d192a4b223a53db2c`. All six legacy files and all four source files retained their names and hashes. State was separate under `.kryzz-native`. This verifies coexistence. There is no SQLite migration.

## Reviewed private pairs

SHA-256 values for the staged bytes

| File | Linux x86-64 | Windows x64 |
| --- | --- | --- |
| CLI | `bf6621486cc4e79f29da73a8ac72d0c35b81d4a9f3f286b8c4ea76631a496dae` | `c299dd0cde67916f11ec5528372623d3d40f644df4da6228bea8d8b86bf62f57` |
| GUI | `bb652821019973f3ec0f6ec6c254390bc8ae29509d9912ca2658d72b1ef5ebfc` | `89ded5b6bff05aea87d992141874ba4de32b5913cb1fe0572d138a12b056944f` |
| `kryzz-desktop.pair.json` | `722808a68551d272f9854b8cd5bb98e3781a6f7c79f01cd01c0fe72ba62ef0f4` | `2b204a3b2b41d6d0c6ad0e02e51ae6a11be5fceda61871e19378bc19158054cc` |
| Stage `MANIFEST.sha256` | `4c57107c48acd9e03214daf7523f523e71a245a5d97da84226d369d5f1aa45dc` | `0b40c607e82a46e104377375a73edc54ab4c8f594123c335978be5e03641c133` |

The separate setup input inventory `KRYZZ-RUST-RELEASE.json` has SHA-256 `d146475e369c1b9588de49fa9580fdb2fe3b08aa6eff916bd61bcce1ad475fca`. This records bytes only. Both private stages retain the core and desktop notices, toolchain notices, skills and project licenses. Verify dependencies and notices again after any build or signature changes.

## Reproduction

Build beside `skills-core/`. For the optional Linux suite set `KRYZZ_TEST_PROJECT_CLI` to the pinned .4 Linux CLI, `KRYZZ_TEST_NATIVE_ENGINE` to the reviewed Linux 0.4.0 helper and `KRYZZ_TEST_ENGINE_IMAGE` and `KRYZZ_TEST_DOCKER_IMAGE` to the existing trusted builder and verifier images. Set `KRYZZ_TEST_RUST_CLI` to the older 0.3.0-rust.1 Linux CLI and `KRYZZ_TEST_HARNESS` to a clean v0.3 Python source tree for previous demo tests. Remove credentials from the test environment. Use private temporary storage.

```sh
cargo fmt --all --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --release --offline --locked -- --include-ignored --skip loopback_https
cargo build --release --offline --locked
cargo clippy --offline --locked --target x86_64-pc-windows-gnullvm --all-targets -- -D warnings
cargo build --release --offline --locked --target x86_64-pc-windows-gnullvm
cargo test --manifest-path rust-package/Cargo.toml --offline --locked --features project-pair
cargo test --manifest-path rust-package/Cargo.toml --offline --locked
```

Windows cross-checks require the target standard library, LLVM-MinGW compiler, archiver and linker. The internal build used `-C target-feature=+crt-static -C link-arg=-static -C link-arg=-Wl,--no-insert-timestamp` with path remapping. See [staging](project-package/README.md) and [setup](rust-package/README.md).

The ignored `loopback_https` test requires a separately reviewed, loopback-only CLI compiled with the upstream local test transport on `127.0.0.1:38174`, a new test certificate and a test-only desktop pin in a disposable copy. It expects a private `KRYZZ_TEST_TLS_DIR` holding `leaf.pem` and `leaf.key` for that endpoint and only the test sentinel variables checked in `src/studio_tests.rs`. Run `cargo test --offline --locked --release loopback_https -- --ignored --nocapture` in that copy only. Never run this test against production services or include test binaries, certificates or keys in a release.

## Remaining gates

- Test on a clean non-admin Windows account with an existing v0.3 deployment, local private paths, working graphics and Docker Desktop in Linux mode. Verify PowerShell checks, launching, credential isolation, manual work, a test-only HTTPS flow, stop, grade, review, export and recovery. Then review signing, ACLs, PATH precedence, SmartScreen, update, rollback and uninstall. No Windows execution or native installer behavior is established by these cross-builds.
- The direct flow uses a single explicit model and request. No automatic tool loop, arbitrary checkout editing, paid search, token stream or production subagent tree is enabled. The selected file types and private owner checks still constrain projects. No external API call should be made without separate authorization. See the [usage guide](PROJECTS.md).
