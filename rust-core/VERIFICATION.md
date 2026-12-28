# Kryzz Evolution 0.3.0-rust.1 • verification and parity

**Result** — The offline learning workflow runs in Rust, including the CLI, function checker, persisted evidence, comparison gate, approval, restart and rollback. The release is a staged implementation. App execution and the live engine integrations remain disabled. Python, the desktop launcher and their state formats are unchanged.

## What was verified

| Check | Observed result |
|---|---|
| Linux x86-64 release | Static PIE, 4,633,880 bytes. No dynamic libraries required. Rust 1.88.0, target `x86_64-unknown-linux-musl`. |
| Executable SHA-256 | `0403f967c2976c3f515f3c84129b4ff709477319ee33025be7eeac4f78dc9985` |
| Rust suite | 70 passed, 0 failed, 0 ignored on Linux. Includes 3 snapshot units and 67 integration tests. |
| Formatting and lint | `cargo fmt --all -- --check` and Clippy with warnings denied passed. |
| Windows | All targets passed `cargo check` and Clippy for `x86_64-pc-windows-gnu`. No Windows executable, installer or Windows runtime test. |
| Differential CLI run | 135 of 135 exit codes matched. All 100 JSON receipts matched after normalization. The other 35 calls blocked on both sides. All 16 patch files and both demo suites matched byte for byte. |
| Snapshot differential run | All 17 normalized JSON documents matched for the public workshop. All six frozen files were byte-identical. Manual packets, separate operator handoff, pending ticket membership and an explicit synthetic card were checked. |
| Desktop consumer probe | 16 tests passed on an isolated bridge adaptation. One test tied to the Python command line was excluded and a native route round trip was added. No desktop source or release was updated. |
| Provider registry | All 40 public records matched the v0.3 catalog digest. 214 role profiles matched the reference digest. The new-service filter returned 31 OpenCode routes. |
| Schemas | Seven JSON Schema Draft 2020-12 documents passed meta-validation. Positive fixtures included 26 persisted runs or proposals and five suites. Negative tests rejected 21 altered evidence cases and five malformed suites. The route schema also accepted 214 profiles and rejected 21 invalid variants. |

The CLI was run in separate processes with a deliberately unusable PATH and a fresh private home. The synthetic label fixture went from 0/1 to 1/1 on training and from 1/3 to 3/3 on both validation and final checks. A harmful rewrite lost the protected level task and stopped before holdout. The good rule was retrieved after a native process restart and on a separate kiosk task. The desktop retry fixture went from 7/10 to 10/10, then returned to 7/10 after rollback. These are deterministic fixture results. They establish no statistical or model-quality claim.

The [command trace](verification/command-trace.tsv) gives the arguments, expected and observed exit codes, and comparison for each differential step. [Machine-readable totals](verification/parity.json) bind the run to the release executable. The function scenarios used 32 calls for labels, 31 for thresholds, 31 for the pilot, 31 for retry, eight for manual exchange and two for demo. Exit codes were 87 successful, 13 verified failures or gate rejections and 35 blocks. The trace uses symbolic IDs and shortened fixture names. Blocked stderr wording was excluded.

For JSON comparisons, IDs were mapped by creation order and references, paths by temporary root, and dashboard runs by mapped ID. The comparison normalized timestamps, measured durations, runtime pins and context identifiers. It independently recomputed candidate, configuration and evidence hashes before normalizing derived hashes. It checked that every arm's pass flag matched its full Boolean vector. It also compared a manual request with its ticket normalized. The workshop comparison normalized ticket IDs, timestamps, runtime and context hashes, recomputed packet hashes and checked ticket membership separately. The fixed patch produced candidate digest `b7520aa24827bacffb59dab162fc3a3f84d35bdf9e8bafb94b97dddeab562023`. The native verifier returned an ungraded preflight. `app check` exited 2 with no review directory, code execution or ticket consumption.

The desktop probe used the supplied desktop's catalog and diff code, plus a temporary bridge copy with its process constructor redirected to the release executable and an empty environment. The original harness-presence check was retained after the first experimental redirect omitted it and failed that guard test. The final probe covered load, route save, failed run, comparison, interruption and resume, approval, rejection, diff expansion, replay, rollback and foreign-suite rejection. The shipping desktop still invokes Python. This probe demonstrates the JSON boundary, without claiming installer or GUI integration.

## Exact v0.3 command inventory

Each v0.3 leaf command appears below. **Native** means implemented locally for the stated contract. **Subset** identifies restrictions or user-visible differences. **Blocked** means no execution path. The Rust parser rejects unavailable commands and live flags with exit 2. The table describes capability, independent of the number of scenarios exercised.

| v0.3 command | Rust status | Scope and differences |
|---|---|---|
| no command, `shell` | Subset | Interactive terminal with setup, help, palette, routes, view and exit. Simplified formatting and quoting. |
| `desktop` | Subset | `--check` and optional absolute `--executable` only. No launch. The version field names the Rust build. |
| `providers` | Native | Offline search, role, transport and new-provider filters. |
| `demo` | Native | Fresh synthetic project, rejection, explicit demo-only approval, subprocess reuse and transfer. |
| `status` | Native | JSON dashboard with native state path, engine pin and audit events. |
| `task` | Subset | Pins suite bytes and native engine. Validates supported shapes during registration. |
| `extract` | Subset | Plain local .py module with supported functions, simple comments and optional first-line docstring. |
| `run` | Subset | Training only. Repair, fixture, manual, explicit manual card, new diff and selected-module exports. No Codex or live mode. |
| `review` | Native | Suggested tactic, explicit tactic, operator lesson or relevant reviewed reference. Advice alone cannot qualify offline. |
| `benchmark` | Subset | One matched offline pilot per proposal. No live backend. |
| `evolve` | Subset | Offline paired repair or fixture arms. No Codex or manual comparisons. |
| `gamekit-pilot` | Blocked | Requires a live signed-in engine and private-card sharing. |
| `inspect` | Subset | Native receipts, suites, tickets, skill history, candidates, quarantine and pinned card. No live pilot receipts. |
| `approve` | Native | Explicit promotion after evidence, context, version and gate revalidation. |
| `reject` | Native | Closes proposed, evaluating or eligible function lessons. Resume first if stopped. |
| `rollback` | Native | Previous version or explicit earlier `--to`, including 0. |
| `remember`, `forget` | Native | Six bounded project notes and one-based removal. |
| `skills` | Native | Active function versions, history counts, candidates, quarantine and synthetic card summary. |
| `search` | Native | Exact active tags, `--candidates` or pinned sample `--gamekit`. Complete reference-array byte cap. |
| `import result` | Subset | One-use verified manual ticket. Strictly bounded checker shapes only. |
| `import seed` | Native | Inert audited JSONL, independent digest pin, quarantine, duplicate and conflict checks. |
| `import gamekit` | Native | Exact public one-card synthetic pack only. The pack is intentionally omitted from the distribution. |
| `stop`, `resume` | Native | Project marker checked at work and save boundaries. No live child jobs to signal. |
| `app providers` | Native | Same registry as the top-level command. |
| `app route`, `app routes` | Native | Persist settings and check role, model, endpoint, port and ceilings. No credentials or authority stored. |
| `app panel` | Subset | JSON snapshot and bounded human refresh with `--ascii`, `--width` and `--watch`. Different terminal presentation. |
| `app plan` | Native | Explicit source selection, owner constraints, path safety, exact frozen tree and pins. |
| `app request` | Subset | Manual packet, optional explicit synthetic card. No live request or `--from-project` advice. |
| `app handoff` | Subset | Manual and interactive Alibaba presets, two separate exports. One native audit revision. |
| `app check` | Blocked | Validates input then refuses grading. No trusted sandbox adapter. |
| `app status`, `app inspect` | Subset | Plans, pending tickets and available native app records. No graded runs or live cycles can be created. |
| `app skills`, `app search` | Subset | Read-only app skill projection. Empty in native projects until app promotion exists. |
| `app runtime`, `app cycle`, `app demo` | Blocked | No Docker proof, runtime pin, generated-code execution, build cycle or workshop grading. |
| `app approve`, `app rollback` | Blocked | No verified app export or restoration. Function skill approval and rollback remain available. |
| `app review`, `app pair`, `app score` | Blocked | App lesson creation, four-packet comparison and sealed grading remain on v0.3. |
| `app promote`, `app reject`, `app revert` | Blocked | No native app lesson lifecycle transitions. |

The two additional Rust commands are `app engine-plan` for read-only invocation and spend planning and `app validate-reply` for ungraded structural verification. Live OpenCode, provider HTTP transport, Codex and Claude invocation, tool-loop events and Parallel web or image search remain unavailable. The default engine enum selects native OpenCode. The initial saved-role defaults preserve manual build and offline reviewers. The skill catalog interface can project approved function references. It has no tool authority or external discovery.

## Reference test coverage

Discovery found 153 tests in the supplied v0.3 public source. Five require Docker. The reference inventory and Rust test count measure different suites. The 70 Rust tests combine multiple cases in some tests and add Rust-specific negative tests. The comparison harness used only supplied public inputs and was kept outside the distributable.

| Public v0.3 module | Cases | Native checks and remaining gaps |
|---|---:|---|
| test_evolution | 28 | Learning, scopes, versions, protected carry-forward, attribution, interrupted holdout burn, per-check veto and byte caps in learning, evaluator and CLI tests. Narrower parser. |
| test_boundaries | 29 | Manual ticket, redaction, file, seed, demo and argument checks. No live protocol doubles, subprocess kill or paid usage tests. |
| test_apps | 26 | Snapshot policy, drift, manual handoff and reply preflight. App lifecycle and three Docker tests remain outside this port. |
| test_catalog | 41 | Full offline directory and validated profile comparisons. No 31 simulated remote service flows or mixed Docker cycle. |
| test_routes | 17 | Configuration, spend planning, budgets, dashboard and terminal checks. No transport, automatic cycles or three-route Docker test. |
| test_desktop | 8 | Metadata-only inspection and a separate consumer probe. Launcher behavior is outside the crate. |
| test_cards | 4 | Exact synthetic pin and manual packet checked separately against reference. No private pack or text-aware pilot. |

## Reproduction and limits

Run `cargo test --locked`, `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` from the extracted source. With targets installed, use `cargo check --locked --all-targets --target x86_64-pc-windows-gnu` and `cargo build --locked --release --target x86_64-unknown-linux-musl`. The supplied release used cached dependencies, offline mode and path remapping. Its SHA-256 identifies these exact bytes. Rebuilds can differ by toolchain or build path.

The public source archive used for comparison had SHA-256 `e844c77119c3f15e2cc62b1be5a4cb1d01b511ca85fe803ae2fbe72a8e0363a0`. The supplied desktop source archive had SHA-256 `a5ef6417f98ac5dad2ceb8053b65c152f7ad5e9a72bd63e8e952c18df2332f8a`. Python 3.12.14 served only as the external v0.3 test oracle. No Python sources or interpreter ship as the Rust implementation. No live provider, paid model, Docker grading, public deployment or repository push was performed.

Rust keeps a separate local JSON ledger. It does not read or convert v0.3 SQLite state. Linked paths, malformed stored roles, unknown providers, unsupported checker syntax and unavailable execution boundaries fail closed. The manual v0.3 prompt retains a broader list of operations than the native checker accepts. See the README for the supported forms, Unicode caveat and local trust assumptions. Credential screening is heuristic. Independent review is still required before sharing a packet or applying a patch.
