# Kryzz Evolution 0.4.0-rust.2 · verification and parity

**Staged Rust preview.** The core implements offline learning, manual browser-app cycles, Docker grading, paired promotion and shared reference management. Keep existing production defaults. Automatic model execution, native OpenCode, Parallel and the desktop launcher are outside this tested scope.

## Results from this build

| Check | Observed result |
|---|---|
| Linux executable | `x86_64-unknown-linux-musl`, static PIE, 9,506,528 bytes. No ELF interpreter. Rust 1.91.1. |
| Executable SHA-256 | `a88b653748a15bf126a5aa1b565c2f25dafbd1862bc54fe8cd87e57be5ec81cd` |
| Native Rust suite | 94 ordinary tests passed. All 9 opt-in Docker tests also passed. 103 distinct passing tests, zero failures in the final runs. |
| Build and lint | Locked, offline build after dependency fetch. Formatting and Linux Clippy passed with warnings denied. |
| Windows build checks | All targets checked and linted for `x86_64-pc-windows-gnu`. No Windows link, execution, desktop installer or Docker Desktop verification. |
| Function CLI comparison | 135 of 135 exit codes and 100 of 100 normalized receipts matched. Both CLIs blocked the remaining 35 calls. All 16 patch files and both demo suites matched byte for byte. |
| App plan and request comparison | 17 normalized JSON documents and all 6 frozen files matched. Request hashes and pending membership checked. No runtime meant exit 2, no code execution and no review export. |
| Docker CLI comparison | 29 of 29 exits and normalized receipts matched. All 44 compared files matched byte for byte. Includes handoff, cycle, event cursors, sealed evaluation, promotion, reversion, rejection, export and restoration. |
| Workshop | Both the native and reference demos scored 6/8 then 8/8. The static release ran again with an empty PATH. The fixed candidate and restored source hashes matched the fixture. |
| Providers | All 41 public entries, added-service and OpenCode filters and 215 role presets matched canonical reference hashes. Native provider planning accepted three service prefixes. No model or search calls. |
| Skill manager | 11 bundled documents. Library and shell tests covered separate scopes, import, approval, enable, change, rollback, update pinning, explicit context and read-only native lesson history. |
| Real terminal | Linux pseudo-terminal exercised bare startup and `shell`. Each offered review once. Declining left no proposal. Accepting offered the newer inbox version and retained the active version. Approval disabled the new version. Redirected input produced no offer. |
| Schema validation | All 10 schema documents passed Draft 2020-12 meta-validation. Checked 267 positive and 46 negative instances across function, app, route, library and event shapes, plus 17 library responses during the terminal rehearsal. |
| Desktop consumer preview | 16 tests passed against a temporary adapted consumer. One Python-specific process invocation test was filtered. The consumer changed only in scratch, outside the archive. |

The desktop consumer probe redirected the process constructor to the static executable, accepted the v0.4 version, recognized `native` in the transport list and expected 41 entries. It exercised load, saved routes, failed checks, comparison, interruption, approval, rejection, diff expansion, rollback and foreign-suite rejection. The existing desktop still needs a reviewed integration. Its previous version check and provider parser cannot be assumed compatible.

## Reference and comparison method

The command inventory comes from the v0.4 parser at public source revision `aa5305181afe6a7db8629891cf7e0b50f15a98b0`. The comparisons ran public reference modules on Python 3.12.14 separately from the Rust executable. Only public synthetic examples, the workshop and the desktop retry fixture were used. The earlier 153-test count, including 5 Docker tests, describes the v0.3 Python suite. The Rust test count is separate. No claim is made that every Python test was ported or rerun.

* [Function trace](verification/command-trace.tsv) and [totals](verification/parity.json) cover labels, thresholds, a pilot, retry, manual handoff and demo. The native subprocess received an unusable PATH. IDs were mapped by creation and references, paths by temporary root and run lists by mapped ID. The comparator normalized clocks, elapsed measurements, engine pins and context IDs. It checked candidate, pair configuration and evidence hashes before normalizing derived values. It also checked each arm verdict against its Boolean vector. Stderr wording was excluded.
* [App trace](verification/app-command-trace.tsv) and [file digests](verification/app-parity.json) cover two test-only task variations, capacities 13 and 17. They derive from the public workshop, with distinct source and call fingerprints. The synthetic responder supplied handwritten baseline and corrected answers. An operator-attestation flag exercised the eligible path. This measures the gate, with no evidence of model improvement. The release used an empty PATH and a trusted installed Docker CLI at a fixed absolute path.
* The app comparison normalized minted work IDs, UTC timestamps, local root guards, engine and context fingerprints, elapsed time and derived receipt seals. It recomputed the public request digest, proposal hash and sealed pair hash where present. Each review report was compared with its own stored receipt. The runtime image, worker, candidate hashes, diffs, Boolean checks, gains, losses, packet IDs and four blind packet files were compared directly.
* App event tests covered latest and pinned cycle reads, pagination, failed verdicts, blocked attempts and rejection of unexpected data even in a checksummed ledger. The manual feed has no model or tool events. A hard process kill can leave a stale stage.
* Native tests exercised stale owner, source, worker, approval and reference pins, case collisions, protected paths, symlink and hard-link rejection, malformed or swapped replies, tampered review artifacts, repeated ticket use, changed trial context and protected regressions. A STOP issued after the durable four-answer seal left the pair incomplete. Resume and another score request could not reopen it.

## Sandbox evidence and trust boundary

The test host used rootless Docker 29.9.2 with no cgroup driver. A disposable local test image was assembled from the available Node v24.22.3 binary, `prlimit` and their shared libraries. Neither that image nor Docker is bundled. The local test tag in the trace is illustrative. The exact image and proof are recorded in [the app comparison](verification/app-parity.json).

The CLI pinned the local image ID, inspected its configuration, supplied an empty Docker configuration and environment, and forced the fixed local daemon socket. There was no image pull, network, host volume, IPC, host JavaScript evaluation or model access. Every observation used a fresh container with a read-only root, all capabilities dropped, no new privileges and a fixed `prlimit` and Node entry point. The exact worker SHA-256 was `5e260e85ed88ed54d548262cad653f511ae9b75c0d9989ac1be7e78f5f90ddcb`.

The worker checked UID 65534, seccomp filtering, privilege state, denied child processes, worker threads and ordinary filesystem access. It checked soft and hard limits of 4 CPU seconds, 64 descriptors, 16 processes, 805,306,368 bytes of address space, zero file growth and zero core size. Output is limited to 65,536 bytes per observation. The tests rejected a forbidden module import, inaccessible host globals and oversized output. An image digest establishes identity after binding. The operator must trust the image, daemon, CLI installation and local filesystem. These results provide no aggregate cgroup proof for a live native engine.

## All 52 reference leaf commands

**33 Native, 15 Subset, 4 Blocked.** These labels describe implemented scope. They do not claim identical formatting, error wording, storage, Unicode behavior or exhaustive parity. A native command runs the stated workflow in this core. The grader uses Docker for isolated observations. A subset has listed restrictions. A blocked command returns exit 2. See the [machine-readable inventory](verification/command-coverage.tsv).

| v0.4 command | Rust status | Scope and differences |
|---|---|---|
| `app panel` | Subset | One JSON snapshot or bounded terminal refresh. Presentation and size bounds differ. |
| `app providers` | Native | Same public v0.4 registry as the top-level command. |
| `app route` | Native | Persist and validate one role preset. Includes native builder configuration only. |
| `app routes` | Native | Revalidate all saved roles. Defaults remain manual, rules and rules. |
| `app handoff` | Native | Manual and interactive Alibaba packets and separate operator preset. One native audit save. |
| `app cycle` | Subset | Manual handoff and local rules only. No native, live, advisory-model or research execution. |
| `app native-runtime` | Blocked | Separate OpenCode image and quota proof unavailable. |
| `app native-demo` | Blocked | No separate six-turn engine fixture linked. |
| `app events` | Subset | Redacted manual stage and verdict events, offset cursor and cycle ID. No live engine turns or tool events. |
| `app runtime` | Native | Validate and pin trusted local Linux Node 24 image, metadata, worker and resource proof. |
| `app plan` | Native | Freeze explicitly selected files, checks, private owner digest, split guards and engine fingerprint. |
| `app request` | Subset | Manual packet, explicit card or read-only approved advice from another native project. Live model flags blocked. |
| `app check` | Native | Fresh review after isolated grading. Preflight, owner checks, exact inventory and ticket checks. |
| `app approve` | Native | Only an unchanged, passing candidate with matching report, origin and diff. Creates a separate tree. |
| `app rollback` | Native | Restore selected frozen files into another new tree. Retain the decision record. |
| `app review` | Native | Propose a lesson from an independent checked work run. Reference-assisted runs excluded. |
| `app pair` | Native | Four blind, deterministic manual packets. Reserve distinct validation and holdout fingerprints. |
| `app score` | Native | Seal all four trees before Docker grading. Only attested, non-sample improvements on both splits can qualify. |
| `app promote` | Native | Recheck hashes, runtime, routing, complete per-check gains, provenance and version before activation. |
| `app reject` | Native | Close proposed, eligible or measured-only app lessons. |
| `app revert` | Native | Move back one approved app version or deactivate the first. |
| `app inspect` | Subset | Native tickets, plans, runs, pairs, proposals, versions and manual cycles. No engine-session receipts. |
| `app status` | Native | Local pins, pending tickets, runs, proposals, pairs, active versions and cycle states. |
| `app skills` | Native | Read approved active app advice and evidence IDs. |
| `app search` | Native | Retrieve by comma-separated tags under the 1,800-byte escaped advice budget. |
| `app demo` | Subset | Two graded patches, proposal, export and restore. Automated export only for the exact public workshop. |
| `research` | Blocked | No Parallel web, image or dry-run implementation. Explicit failure without opening a project. |
| `providers` | Native | 41 entries with exact ID, role, transport, search and new-service filters. |
| `demo` | Native | Offline learning, protected regression rejection, fixture approval, fresh-process reuse and kiosk transfer. |
| `shell` | Subset | Also the bare entry point. Native review offer, setup, help, routes, view and exit. Simplified prompting and quoting. |
| `desktop` | Subset | Installed-file inspection with --check and optional --executable. Legacy marker inspection only. No launch. |
| `status` | Native | Native state path, summaries and recent audit entries. |
| `task` | Subset | Pin exact suite bytes and evaluator. Strict supported task shapes. |
| `extract` | Subset | Plain supported Python function text, simple module comments and initial docstring. |
| `run` | Subset | Repair, fixture and manual training, explicit manual card, patch export. No Codex or live mode. |
| `review` | Native | Propose from training evidence with a suggested tactic, operator lesson, reviewed reference or fixed tactic. |
| `evolve` | Subset | Matched repair or fixture trials with final retirement. No Codex or manual model comparison. |
| `benchmark` | Subset | Single-use validation-only offline pilot. No live backend. |
| `gamekit-pilot` | Blocked | No live signed-in engine or private-card exposure. The parser rejects this command. |
| `inspect` | Subset | Native records, candidates, tickets, suites and version history. No live pilot receipts. |
| `approve` | Native | Explicit acceptance after checking current evidence and gate eligibility. |
| `reject` | Native | Close pending function proposals. Resume before changing stopped state. |
| `rollback` | Native | Earlier approved version, optionally --to 0. Keeps history. |
| `remember` | Native | Bounded, inert, project-local notes. |
| `forget` | Native | Remove by one-based note position. |
| `skills` | Native | Active function versions, history counts, candidates and synthetic card summary. |
| `search` | Native | Relevant active advice, candidates and pinned public synthetic cards. |
| `import result` | Subset | Single-use ticket, bounded function checker and optional diff. No host Python execution. |
| `import seed` | Native | Inert reviewed JSONL with independent pins, quarantine, duplicates and conflicts. |
| `import gamekit` | Native | Exact public synthetic pin only. No card pack bundled. |
| `stop` | Native | Set STOP. Checked during work, worker transport and before ledger saves. |
| `resume` | Native | Clear STOP explicitly. A sealed trial remains consumed. |

## Rust-specific additions

These commands and options are separate from the reference counts.

| Surface | Availability |
|---|---|
| `library list`, `show`, `reference`, `launch` | Local inventory, scopes, body, version, provenance, license notices and launch snapshot. |
| `library make`, `stage`, `review`, `approve`, `dismiss` | Create-only drafts and digest-bound proposals. A new installation or approved update starts disabled. |
| `library enable`, `disable`, `pin`, `unpin`, `rollback`, `remove` | Digest-bound actions on the appropriate reference namespace. No learned-state mutation. |
| `library settings`, `check` | Offline by default. The opt-in public GitHub metadata path belongs to the shared manager and was not exercised online. |
| `--skill` | Manual function and app request or handoff only. Enabled documents require explicit selection. Their versions are revalidated. Assisted runs are excluded from learning. |
| `app validate-reply` | Structural and scope checks without grading or ticket consumption. |
| `app engine-plan` | Role and step budgeting. Automatic execution is reported as blocked. |

The shared dependency remains unchanged. The adapter checks the actual project path, rejects legacy SQLite state and sidecars before calling the manager and uses `Project::open_read` for native task and app lessons. It never constructs a legacy database. The manager still includes its own file-existence check. The project ledger and the shared library store are separate. Settings checks and scans are separate operations. Use trusted private directories and avoid concurrent changes to settings or inbox files during review. Neither file checksums nor version pins protect against hostile administrators.

## Reproduction

Use the verified sibling `skills-core/` source. Run the first command from the repository root. The last line requires a trusted local Node 24 image already installed. Choose its local tag explicitly.

```sh
sha256sum -c rust-core/verification/skills-dependency.sha256
cd rust-core
cargo fetch --locked
cargo fmt --all --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
KRYZZ_TEST_IMAGE=node:24-bookworm cargo test --offline --locked -- --ignored --test-threads=1
```

The verification build used Rust 1.91.1 and Zig 0.14.1 as the cross C toolchain for the bundled dependencies. With appropriate targets and C toolchains, run `cargo check --locked --all-targets --target x86_64-pc-windows-gnu` and `cargo build --locked --release --target x86_64-unknown-linux-musl`. The supplied executable uses build-path remapping. Hashes describe this artifact, with no guarantee of bit-identical builds on other hosts.

The source archive contains only `rust-core/`. The runtime archive contains the executable, documentation, verification records, schemas, public fixtures, licenses and checksums. Neither contains a private ledger, user credentials, provider session, live result, personal skill, external engine, Python implementation or installer. Keep this preview separate from production defaults until the outstanding workflows and launchers have been verified.
