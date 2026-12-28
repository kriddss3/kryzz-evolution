# Rust desktop integration verification

**Source preview for public base `aa5305181afe6a7db8629891cf7e0b50f15a98b0`.** This overlay modifies only `desktop/`. It includes the existing, byte-identical Apache-2.0 `desktop/LICENSE`. Keep the repository license, core crates, skill catalog, third-party notices and existing Windows preview in place. No binaries, private records or screenshots are in the source ZIP.

## Tested inputs

| Input | SHA-256 |
| --- | --- |
| Base `desktop/MANIFEST.sha256` | `8587a07ba50576e5fe8e24ae2f407f73387866eccd14b9d152384bc7b120aa52` |
| Rust CLI `0.3.0-rust.1` source ZIP | `6d187ef2c45dcd068716f27658bf4916265f87931bbe27fd03cdb88cbd351627` |
| Rust CLI Linux x86-64 tar.gz | `7afe5ee4ff1829c57cc883b73b48db7e28ef192662e5546b202aed8cb495be19` |
| Extracted `kryzz` executable | `0403f967c2976c3f515f3c84129b4ff709477319ee33025be7eeac4f78dc9985` |
| Embedded `desktop/fixtures/retry.json` | `8d1ed3f8cf854d606366212fb1e4072a0d41caf563f66445b6421338a79450ef` |

The public base and core source manifests were checked before integration. The CLI was executed from the supplied archive. The desktop embeds the existing `kryzz-skills` 0.1.0 Rust library. Running the skills executable directly returned schema `kryzz.library/v1`, online false and 11 built-in skills.

## Results

| Check | Result |
| --- | --- |
| Linux x86-64, Rust and Cargo 1.91.1 | Locked offline release build, formatting and Clippy with warnings denied passed |
| Desktop suite including opt-in integrations | 47 passed, 0 failed, 0 ignored. Three tests exercised the actual Rust CLI in fresh projects. The legacy cases used the v0.3.0 Python harness separately. |
| Native-only process trace | Six `native_tests::` cases passed. The test runner executed the pinned Rust CLI 222 times and no other program. Zero `socket`, `connect`, `sendto` or `sendmsg` syscalls were observed. This trace covers the selected tests only. |
| Provider and safety checks | The native catalog contained 40 entries. Saved an OpenCode preset for `local/fixture` and inspected a plan for `native_opencode` with `requires_spend=false`. No engine was executed. Stop, resume, reject, wrong digest, stale proposal and changed suite cases passed. |
| Learned adapter | An eligible proposal produced no learned row. After approval the row was active and locked. Reading it left the ledger byte-identical. Rollback retained the same promotion as disabled history. Restoring an earlier positive version used synthetic responses only. |
| Engine events | Eight synthetic protocol tests and a worker-to-UI test covered identity, retirement, limits, sequencing, stale launches and invalid or truncated streams. No live native agent stream was available. |
| Windows packaging crate | 14 Linux tests passed, including temporary-directory install, failed update recovery, rollback, uninstall, ownership and metadata checks. Formatting and Clippy passed. Windows test binary compiled. |
| Windows x64 cross-build | Desktop and setup compiled and linked for `x86_64-pc-windows-gnullvm`. Verified PE32+ AMD64, entry points, GUI and console subsystems and direct DLL imports. Neither executable ran on Windows. |

The first GNU LLVM link imported `libunwind.dll`. Rebuilding both with `-C target-feature=+crt-static -C link-arg=-static -C link-arg=-Wl,--no-insert-timestamp` removed that direct import. The binaries still rely on Windows system libraries. Future release checks must cover the final signed artifacts, dependencies, notices and actual Windows behavior. The source overlay ships no executable.

## Running GUI evidence

The Linux desktop was opened against a fresh private `retry-lab` project. The operator reviewed proposal `p-04d270151c`, clicked **Approve & replay**, closed and reopened the application, inspected the learned record, confirmed **Disable lesson** and replayed. An independent CLI read of the same project confirmed all three receipts.

| Run | Active lesson used | Passed checks |
| --- | --- | --- |
| `r-60fa156603` | None | 7 of 10 |
| `r-5b8d63900a` | `retry-bounds@1` | 10 of 10 |
| `r-e8f0a531fc` | None after rollback | 7 of 10 |

The paired train comparison improved from 0/1 to 1/1. Validation and holdout each improved from 1/2 to 2/2. All five candidate tasks passed. The approved replay changed two boundary comparisons. Rollback set the active version to 0 and retained one approved history entry. These measurements describe the synthetic fixture only.

Five separate PNGs came from the running GUI's F10 framebuffer capture. Runtime, Approval, Replay and Learned are 1320 × 826. Rollback is 980 × 700. They contain only the app window. Test installation paths in Settings belong to the isolated Linux environment. Captures preceded the final error-path checks for a failed version request, incompatible packaged versions and stale skills after a read error. The successful workflow is unchanged.

## Reproduce from a clean checkout

1. Check out the public base in a fresh working directory. Verify the base manifests before applying the overlay. `skills-core/CHANGESET.sha256` is a historical inventory for the earlier overlay and includes desktop files that have now changed. Keep it intact.
2. Verify the source ZIP against the separately supplied digest. Inspect its paths and extract it at the repository root. Run `sha256sum --check /path/to/Kryzz-Rust-Desktop-Source-Files.sha256` from the root and `sha256sum --check MANIFEST.sha256` from `desktop/`. The first covers the overlay. The second covers the resulting desktop tree.
3. Use a populated Cargo cache, a trusted v0.3.0 harness for the legacy cases and the exact executable listed above for the Rust integration cases. From the repository root run the following.

```sh
export KRYZZ_TEST_HARNESS="$PWD"
export KRYZZ_TEST_RUST_CLI="$HOME/Kryzz-Evolution-0.3.0-rust.1-linux-x86_64/kryzz"
cd desktop
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline --release
cargo test --locked --offline --release -- --include-ignored
cargo test --locked --offline --release native_tests:: -- --include-ignored
cargo test --locked --offline --manifest-path rust-package/Cargo.toml
```

For the native-only trace, pass the compiled test executable printed by Cargo directly to `strace -f -e trace=execve,socket,connect,sendto,sendmsg` with arguments `--include-ignored native_tests::`. Keep both environment variables set. Follow `desktop/NATIVE_BRIDGE.md` to exercise the running GUI.

## Outstanding release gates

The supplied core cannot launch the GUI, dispatch the personal skills library, execute a native live engine or stream child agents. This work does not enable arbitrary project execution, live model calls, Docker app validation or app approvals. No account, model subscription or paid API was used. The installer refuses the current preview and its release approval list is empty. A matched future set needs the integration and Windows checks in `desktop/rust-package/README.md`. No public release or installation took place.
