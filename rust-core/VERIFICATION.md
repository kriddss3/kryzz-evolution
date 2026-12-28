# Kryzz Evolution 0.4.0-rust.5 · Codex handoff verification

**User-operated Codex is available through the CLI.** The desktop integration remains a documented contract. This is a separate opt-in preview built from the Rust 4 source with SHA-256 `016bf5bdbea00640178b2de9488e378c2b25f56e7c25c12ec85892e0c24e88e9`. The archive contains only `rust-core/`. It uses the [unchanged sibling skills crate](verification/skills-dependency.sha256). No GUI, installer, Codex binary or account data is included.

Read the [Codex workflow and official references](docs/CODEX.md) before use. Kryzz runs only version, help and login-status commands against an explicitly pinned native Codex executable. **No real account, model turn, subscription quota, purchase, live API or Windows runtime was exercised.** A subscription is subject to the selected workspace and usage rules. Eligible requests may consume credits after included limits. No portable included-only guarantee or sufficiently narrow unattended sandbox was established. Automatic Codex turns and API-key fallback stay disabled on both platforms.

## What was exercised

| Operation | Result |
|---|---|
| `codex status` | The static Linux release recognized official `codex-cli 0.172.0-alpha.2` with an isolated empty home as `login_required`. The real executable received only the four fixed version, help and status operations. No real session was opened. |
| Probe test double | A small compiled Rust fixture reported synthetic ChatGPT, API and signed-out states. Tested exact arguments, no prompt or credential forwarding, wrong pins, links, missing or busy binaries, invalid versions, unsupported help, conflicting streams, output limits, custom homes and an eight-second shared timeout with child reaping. The probe discards helper-alias warnings on stderr for version and help only. |
| `codex prepare` | Froze a selected two-file browser project, one prompt and an explicit `builtin/plan` reference. Verified request hashes, private check exclusion, excluded environment file and no default lesson or note sharing. Prepared packets are operator-local. |
| `codex handoff` | Bound the project, route, selected model, client, packet and limits. Missing grants, wrong digests, edited metadata, changed source or model and a simulated switch to API authentication were blocked. Both checked-client and explicit operator-check workflows were exercised. |
| `codex import` | Imported a synthetic single-turn event stream and a separate raw reply. Rejected malformed, incomplete, duplicate, tool-bearing and failed events, stale owners, over-budget changes, paths outside the editable set and reused or cancelled tickets. Imported answers are untrusted. External usage, provenance and cost cannot be certified. |
| Independent success | [Final executable trace](verification/codex-workflow.json). The [actual two-file diff](verification/codex-review.diff) passed 5/5 independent checks in the pinned local Node 24 Docker grader. Missing runtime and wrong-hash approval were rejected. Reviewed export matched the candidate. Rollback matched the frozen original. No in-place writes or lesson promotion. |
| Independent failure | [Protected regression](verification/codex-failed-verdict.json). A separate raw answer changed the hourly price. It passed 4/5 checks, failed the protected tariff check and returned exit 1. Approval with the correct diff hash still returned exit 2. No export was written. |
| Cancellation | Project cancellation blocked release, import or grading at their respective stages. A one-second return window expired. Local withdrawal cannot stop a separate process or undo sharing. |
| Direct APIs and launcher | [Regression results](verification/direct-regression.json). Release CLI prepared all three direct routes and refused invalid or absent credentials. Rust tests used loopback TLS with the real transport and Docker. A fixed test executable exercised the paired desktop launcher, synthetic X11 data and credential filtering. No graphical client was tested. |
| Existing projects | [Disposable upgrade](verification/codex-legacy.json). The reference 0.3 demo created a legacy SQLite project. The static CLI used separate native storage. Six legacy files, the inventory, modification times, database digest, snapshot and revision were preserved. No SQLite migration is provided. |

The static release ran with an empty PATH. The synthetic account fixture is used only in tests. A status result is never proof that the operator actually sent the request or received an answer from a specific provider. The independent grade is the sole source of a verdict. Hardware-level CPU, network and resource isolation still depend on the trusted local Docker host. The [inherited grader limitations](RUST4-VERIFICATION.md#sandbox-evidence-and-trust-boundary) continue to apply.

## Build and regression results

| Check | Evidence |
|---|---|
| Linux x86-64 | Static PIE, Rust 1.91.1, 10,313,504 bytes. SHA-256 `849f0597462f03462feb901ed4571d014f5b82ecccb894f3021023e0983f1cb7` |
| Rust suite | [161 distinct passing tests](verification/rust5-tests.tsv), including 144 ordinary, 14 opt-in Docker, 2 opt-in companion and 1 opt-in synthetic X11 handshake. The Codex addition accounts for seven event tests, five executable-probe tests and six project tests, including one Docker test. |
| Windows x86-64 | Unsigned GNU cross-build, 10,057,216 bytes. SHA-256 `456f046337ad9d36df04048049025fd58acd254bea00c135f1ca56eaec350cb9`. [Linked CLI and 16 test executables](verification/windows-codex-build.txt), zero Windows executions. A Windows install, login, sandbox, sign-in probe, TUI and desktop pairing still require platform testing. |
| Build quality | Locked offline Linux tests and release. Formatting and Linux and Windows all-target Clippy passed with warnings denied. An initial desktop-test build captured the prior pair schema before its version update. The corrected schema was rebuilt and the suite rerun. |
| Contracts | All 16 JSON schemas passed Draft 2020-12 meta-validation. Codex release checks exercised 29 schema assertions on valid data and rejected 29 mutations. Direct and desktop regressions added 11 positive and 36 negative checks. Some checks intentionally cover the same object with different mutations. |
| Reference function workflow | The new static binary ran [135 command comparisons](verification/rust5-command-trace.tsv) against the saved public v0.4 reference trace. All 135 exit codes, 100 normalized JSON results, 16 diffs and two demo fixtures matched. [Comparison summary](verification/rust5-parity.json). There were 35 blocked commands compared by exit. |

## Scope and remaining gaps

The [52-command inventory](verification/command-coverage.tsv) still classifies 33 reference operations as native, 16 as subsets and three as blocked. `app native-runtime`, `app native-demo` and `gamekit-pilot` remain blocked. The four `codex` commands are additions, outside that reference count. Use `providers --role build` to discover `project_build=codex_interactive`. `app engine-plan` reports `interactive_handoff_required` for a configured Codex project with two rules roles. `capabilities` reports `codex.automated=false`. The direct API route alone accounts for `live_coding=true`.

This is a focused handoff and import preview. It adds no automatic coding loop, hosted account integration, broad repository access or production writes. The project boundary still supports selected JavaScript, HTML, CSS and JSON files under an independent owner manifest. [Desktop guidance](docs/DESKTOP.md) and [Codex receipts](schemas/codex.schema.json) specify how a future matched GUI can present this route. Do not reuse the previous pair manifest. Do not install the Windows build check as an update.

The [Rust 4 report](RUST4-VERIFICATION.md) and its historical traces remain for comparison. Its earlier binaries, app parity traces and separate consumer tests describe that base release. Only the checks listed above were run for this version.

## Reproduce

From a reviewed source tree containing the sibling `skills-core/`, use the pinned lockfile and cached dependencies. Run the ordinary suite first. The executable probe test compiles a fixed Rust test double locally. The optional suite also requires the trusted existing local grader image, reviewed native companion and Linux X11 test tool. It makes no provider calls.

```sh
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --no-fail-fast
KRYZZ_TEST_IMAGE=REVIEWED_LOCAL_TAG KRYZZ_TEST_NATIVE=ABSOLUTE_REVIEWED_NATIVE_PATH cargo test --locked --offline -- --ignored --test-threads=1
cargo build --locked --offline --release --target x86_64-unknown-linux-musl
```

The Windows check used Rust 1.91.1, the GNU x86-64 Windows target and Zig 0.14.1 with MinGW tools. Cross-link `cargo build --release` and `cargo test --no-run` with the Windows target and run cross-target Clippy. A cross-build cannot verify an actual Windows user session. Shipping requires normal release review, Windows runtime and account testing, a compatible GUI, installer checks and signing.
