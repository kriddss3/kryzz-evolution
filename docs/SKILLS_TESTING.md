# Kryzz Skills • verification and release handoff

**Result** — Linux source preview tested against a clean copy of the public v0.3.0 harness and the proposed CLI hooks. Both Rust crates also passed Windows x64 cross-checks. The live GitHub metadata service was unavailable here. No new binary distribution or release was produced.

## Scope

Baseline public commit `3b19a6d8cca4f3904af84e5fb1f3a8da364e2f29`. The source overlay adds the independent `skills-core/` crate, the native desktop section, `kryzz/skill_registry.py`, isolated tests, notices and integration instructions. The original engine, shell, CLI parser, package configuration, installers and release wheel are outside the overlay. A text patch for the CLI and console is included for review. It applies to the specified v0.3 source hashes. Rebase its small changes against the final core before releasing.

The catalog contains six original Apache-2.0 references and five edited MIT adaptations, including authorized static review and four anti-slop topics. The associated metadata includes commit pins, source paths, SHA-256 values and full MIT notices. No third-party scripts were installed or run. New and updated skills are inert reference text. Approval leaves them disabled. There is no automatic routing into model prompts and no claim of measured effectiveness.

## Checks run

| Check | Observed result |
| --- | --- |
| Linux x86-64, Rust 1.91.1 | `cargo build --release --locked --offline` succeeded for manager and native desktop. |
| Rust skills manager | 11 unit and 8 integration tests passed. Coverage includes malformed input, file links, quotas, locks, stale approvals, separate namespaces, opt-in, caching, bounded timeouts, mixed batches, rollback and the read-only lesson reader. |
| Native desktop | 25 tests passed with `--include-ignored` against the patched harness copy. These include real offline CLI verification, promotion and rollback, provider controls, graph behavior and AccessKit labels for the three sections. |
| Formatting and lints | `cargo fmt --check` and `cargo clippy --locked --offline --all-targets -- -D warnings` passed in both crates. |
| Windows x64 | `cargo check --locked --offline --target x86_64-pc-windows-gnullvm --all-targets` passed for the Rust manager and desktop with LLVM MinGW. This did not link, install or run a Windows application. |
| Shell integration | `git apply --check docs/skill-hooks.patch` and application succeeded in a separate clean copy. Python discovery ran 161 tests with 156 passing and 5 skipped. All 8 adapter tests passed. |
| Interactive startup | A real pseudo-terminal ran bare `python3 -B -m kryzz` with a private home and project. It offered the offline check once. Answering yes ran a local check, then `library list --scope builtin` returned 11 entries and `exit` completed. Redirected input skipped the question. |
| Live public metadata | Two explicit checks in separate disposable homes returned offline for both fixed endpoints in about 4.9 and 4.8 seconds. One retry used network access outside the sandbox. A repeated check reused the offline cache. Controlled responses verified the success, changed HEAD, invalid response and timeout cases. A live positive result remains unverified. |

The parallel release tests surfaced transient lock contention. The code now unlocks explicitly and retries a contended writer lock for up to ten 10 ms sleeps. The eight-test integration suite then passed 16 consecutive runs. Editing harness inputs during a separate initial run invalidated two real verification contexts. The unchanged gate rejected those contexts. A stable copy with the hooks applied passed all 25 desktop tests, including fresh verification.

### Real cross-component exercise

1. Used the patched CLI with the local release-mode Rust executable and a disposable home containing a copy of the offline retry project's previously approved SQLite ledger. The registry displayed the approved `learned/retry-bounds` lesson. The ledger compared byte-for-byte equal before and after this exercise.
2. Staged a synthetic personal checklist through the CLI from a filename with spaces. Inspected and approved its exact digest, then enabled it separately. Added version 1.1.0 to the private inbox for that skill. Check produced one update. No upstream metadata or model service was needed.
3. Launched the native desktop, used the startup Review action, selected Installed by you, ran Check all and opened Review all. The dialog showed the old version, proposed text, hashes and line counts. Confirming the isolated example left version 1.1.0 disabled with 1.0.0 as its saved predecessor. The patched CLI independently read that result.
4. Restored the previous version through the native confirmation dialog. The CLI read version 1.0.0, disabled and pinned, with no previous version. A further local check proposed zero updates despite the newer file remaining in the inbox. Filtering by `anti-slop` on desktop displayed the four matching built-ins.
5. No paid service, provider credentials, external installer, model, private seed, or arbitrary imported code was used. The network probe was a separate opt-in test.

### Screenshots supplied separately

All six images are direct PNG framebuffer captures from the running Rust GUI on Linux. The disposable personal entry is labeled Demo. The project lesson is an actual approved result of the local synthetic retry fixture. The release examples and their data are excluded from the source overlay. The launch image was taken before a final spacing adjustment within the Skills panes. No image was generated or retouched.

| PNG | Size | What to inspect |
| --- | --- | --- |
| `Kryzz-Skills-01-Launch.png` | 1320 × 826 | Update-check offer in the session |
| `Kryzz-Skills-02-Built-in.png` | 1320 × 826 | Static review, adjacent anti-slop entries and source pin |
| `Kryzz-Skills-03-Anti-slop.png` | 1320 × 826 | Search results and layout review |
| `Kryzz-Skills-04-Installed.png` | 980 × 700 | Compact personal tab, existing version and pending update |
| `Kryzz-Skills-05-Learned.png` | 1320 × 826 | Approved lesson, gate and provenance |
| `Kryzz-Skills-06-Review.png` | 1320 × 826 | Explicit update summary and confirmation |

## Reproduce and integrate

Start with a clean copy of the baseline and verify the separate ZIP digest. After extraction, from the repository root run

```sh
sha256sum -c skills-core/CHANGESET.sha256
(cd desktop && sha256sum -c MANIFEST.sha256)
git apply --check docs/skill-hooks.patch
git apply docs/skill-hooks.patch
python3 -B -m unittest discover -s tests
cargo test --release --locked --manifest-path skills-core/Cargo.toml
cargo build --release --locked --manifest-path skills-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
KRYZZ_TEST_HARNESS="$PWD" cargo test --release --locked --manifest-path desktop/Cargo.toml -- --include-ignored
```

Use a separate temporary user home for interactive checks. Read [the Rust contract](../skills-core/README.md) for the JSON schema, update restrictions and supported ledger. Read [the CLI hook guide](SKILL_HOOKS.md) for the exact binary location and installer changes. For a new Rust CLI, link the Rust crate directly and bring over the interactive proposal behavior. The optional Python glue can then be retired. Keep learned records behind the final core's verified promotion and rollback API.

Before distributing an updated bundle, coordinate the final CLI and desktop versions, verify the new ledger schema, regenerate platform notices including [the new dependencies](SKILL_DEPENDENCIES.md), preserve [upstream notices](SKILL_PROVENANCE.md), build and hash the matched payload, and exercise install, upgrade, startup and uninstall on Windows. Verify the live positive metadata path on a network that can reach the two endpoints. AccessKit tree checks do not substitute for a screen-reader walkthrough. No deployment, repository push or release publication was performed.

