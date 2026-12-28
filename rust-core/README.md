# Kryzz Evolution · native Rust core

This independently buildable Cargo workspace contains the `kryzz` executable and the `kryzz_core` library. It runs an offline learning loop, keeps evidence across restarts, validates provider settings and freezes selected browser-app sources. The checker implements a small set of typed operations in Rust. Python-shaped function snippets are input data. No Python installation, provider login, Docker image or background process is needed for the demo.

**This is a staged port of v0.3.** Live models, app execution, app approvals and desktop launch are disabled. See [the exact command inventory and verification report](VERIFICATION.md) before substituting it for another CLI. Existing Python projects stay on their original runtime.

## Run the Linux archive

Extract the archive, enter its directory and use a private local home. The executable is statically linked for Linux x86-64. The demo uses a fresh project each time and reopens this binary through the Linux process filesystem.

```sh
sha256sum -c MANIFEST.sha256
./kryzz --version
./kryzz demo
./kryzz providers deepseek
./kryzz -p studio shell
```

The first label fails on repeated spaces. Removing separators loses a protected check, so the first proposal stops at validation. The second proposal preserves separators, improves validation and holdout, and becomes eligible. The synthetic demo alone approves its own fixture, starts another copy of the native CLI and checks a new kiosk task. It prints the project, comparison, patch and evidence location. Regular projects require a separate approval command. The result measures deterministic edits on these fixtures. No model weights change.

## Build from this directory

Use Rust 1.88 or newer and a compatible platform linker. The checked-in lockfile pins the dependencies. Fetch once when preparing an offline build machine.

```sh
cargo fetch --locked
cargo test --locked --offline
cargo build --release --locked --offline
./target/release/kryzz demo
```

For a static Linux release, install the `x86_64-unknown-linux-musl` target and pass `--target x86_64-unknown-linux-musl` to the release build. On Windows use a native Rust toolchain and run `.\target\release\kryzz.exe demo`. Windows-target checks passed here. The Windows executable and installer have not been tested on a Windows host. The workspace declares `publish = false` and has no dependency on a parent Cargo workspace or files outside this directory.

## Inspect and approve a threshold rule

Run from the extracted Linux directory or replace `./kryzz` with your freshly built executable. Use a new project. The first run intentionally exits with status 1 and prints a run ID. Substitute that ID for `RUN_ID`, then use the returned proposal ID for `PROPOSAL_ID`. Each line is a separate command.

```sh
./kryzz -p scoring task examples/limits.json
./kryzz -p scoring run examples/limits.json eligible
./kryzz -p scoring review RUN_ID
./kryzz -p scoring benchmark examples/limits.json PROPOSAL_ID
./kryzz -p scoring evolve examples/limits.json PROPOSAL_ID
./kryzz -p scoring --json inspect PROPOSAL_ID
```

Review the per-check results and candidate diff. A pilot cannot approve a lesson. An eligible proposal stays inactive until the operator approves it. Use `reject PROPOSAL_ID` to close it or use the following commands to activate it, verify retrieval and restore the previous selection.

```sh
./kryzz -p scoring approve PROPOSAL_ID
./kryzz -p scoring search thresholds
./kryzz -p scoring run examples/limits.json eligible --out corrected.diff
./kryzz -p scoring rollback thresholds
./kryzz -p scoring inspect thresholds
```

The diff is a new file for human review. Nothing applies it. Rollback moves the active pointer and retains the version history. The next run after deactivation reproduces the original threshold failure.

## Manual function exchange

```sh
./kryzz -p handoff task examples/limits.json
./kryzz -p handoff run examples/limits.json eligible --backend manual --out request.json
```

Inspect the local packet. Review all notes, source and guidance before sharing anything. A reply contains only its issued ticket and a complete replacement function. For this example, substitute the real ticket and save a new UTF-8 file named `answer.json`.

```json
{"ticket":"m-0123456789","code":"def eligible(points, threshold):\n    return points >= threshold\n"}
```

```sh
./kryzz -p handoff import result examples/limits.json answer.json --out answer.diff
```

The original v0.3 prompt is preserved for interchange and describes a broader grammar than this checker. Restrict replies to the forms below. Unsupported input blocks verification. Only a verified result consumes the ticket. Unknown external price and token usage are JSON null. Manual generation cannot supply matched arms.

* Use one ASCII function with one to six plain parameters, four-space indentation, a final return and at most 16 fields, guards and return steps combined. There are no tabs, annotations, default arguments, comments in the function, imports or loops.
* Supported shapes include immutable bindings, guarded returns, simple comparisons, numeric membership, integer products, two-operand min or max and selected string transformations. Supported labels use optional trimming and lowercase or case folding with a literal space replacement or split-and-join. The parser in `src/evaluator/` is authoritative. Unicode folding uses Unicode 9 tables and can differ on newer characters.
* The checker consumes up to 24 tasks per suite and 20 checks per task. Suite input is capped at 512,000 bytes and each function at 4,096 bytes. Training inputs and expected answers never enter the prompt. The operator must still inspect the task text for leakage.

## Plan an app without executing it

The archive includes a synthetic five-file workshop. Use a new output directory and filenames. Keep state, exports and frozen checks outside the selected source.

```sh
./kryzz -p workshop remember "Keep the count visible."
./kryzz -p workshop app plan tests/fixtures/workshop/owner.json tests/fixtures/workshop/source --out plan
./kryzz -p workshop app request plan --out workshop-request.json
./kryzz -p workshop app panel --ascii
```

To inspect a reply, use `app validate-reply plan reply.json`. The reply maps its ticket to a changes array. The synthetic `tests/fixtures/workshop/fixed.json` contains just that array. Preflight checks paths, edit scope, content, size, context and ticket against the pinned plan. Its output has `graded: false` and no pass field. The ticket stays pending. The `app check` command always blocks before execution. There is no host JavaScript fallback.

## Providers and future desktop use

```sh
./kryzz providers --new --via opencode
./kryzz -p studio app route build opencode local/demo-model
./kryzz -p studio app route critic rules
./kryzz -p studio app route reviewer rules
./kryzz -p studio --json app engine-plan --max-calls 1
```

The model is an illustrative label. The registry lists 40 public v0.3 providers, supports filtering and validates role, service, model, endpoint, port and ceilings. No credentials are requested or read. The displayed environment variable names and documentation links are public metadata. The setup defaults are manual build and offline rules for both reviews. When OpenCode is selected the planned engine is its normal native tool loop, implemented externally in the future. Planning never authorizes a request.

The engine traits accept a filtered packet and reply schema, expose approved skill references and define a progress event sink. The supplied adapter rejects every execution and both optional Parallel search modes. A future adapter must run the separate trusted OpenCode CLI within an independently verified boundary, keep credentials out of packets and events, enforce opt-in and budgets, and send untrusted replies through independent verification. This build implements no engine event transport or search. The existing desktop launcher still targets Python.

Global options precede the command. Use `--home PATH -p NAME --json` for the bridge. Valid operations emit one JSON value on stdout. Exit 0 indicates success. Exit 1 carries a verified failure or an evolution rejection. Exit 2 carries a blocked operation or invalid arguments on stderr. Check the receipt and exit together. `--version` emits the bare version. See [schemas](schemas/) for structural contracts. Schema validation alone cannot approve evidence.

## State and trust

* State defaults to `~/.kryzz-native/project-NAME`, with `KRYZZ_HOME` and then `--home` taking precedence. Existing Python SQLite state and its sidecars block opening a project. The Rust ledger is a checksummed JSON snapshot with a short writer lock, revision comparison and atomic replacement. It is unencrypted and limited to 32 MB. Use private local directories, with project mode 0700 on Unix and a private ACL on Windows. Direct local administrator tampering and adversarial directory replacement races are outside the trust model.
* The suite pin covers exact input bytes. The engine fingerprint covers Rust sources, provider data, the manifest, lockfile, build script, compiler version and target. Retain the matching build for older projects. A changed runtime requires fresh evidence. Duplicate keys, unsupported shapes, linked inputs, reused split fingerprints and stale contexts block work.
* Each paired run preflights the budget and candidate retrieval. The two arms use identical task, configuration and notes, with alternating order. A lost check, protected failure, uncredited win or failure of the source task blocks eligibility. Both validation and holdout need strict gains. Active protected validation tasks must carry forward. Holdout inputs are retired on disk before the first final arm, even on interruption. Final labels are pseudonyms. Approval recomputes digests, summaries, metrics and pinned pair shapes.
* Function requests allow 1–48 invocations, 1–1,800 seconds, 1–500,000 reported model tokens and 0–2,000 escaped reference bytes. Prompt size is capped at 16,384 bytes. Offline arms use zero model tokens. Manual usage is external and cannot be metered here. A stop marker blocks work at checkpoints. Use `status`, `inspect`, `reject` and `resume` to resolve interruptions.
* Generic reviewed references stay in a separate namespace. Validate independent pins before importing. Missing or mismatched pins quarantine entries by digest. The sample card importer only recognizes the exact public v0.3 synthetic file. No reference packs are bundled. Imported advice never authorizes execution or earns an offline tactic score.
* Credential and unsafe-prose filters are conservative pattern checks with possible false positives and omissions. Keep all private keys and sensitive data out of inputs. No shell or general interpreter is used for candidates. The only runtime child process is the demo's fixed native self-invocation.

## License

The original Kryzz code and synthetic fixtures are provided under the [Apache License, Version 2.0](LICENSE). This port adapts the project's public v0.3 task contracts and synthetic cases, including the desktop retry fixture. Dependencies retain their own terms. Preserve [third-party notices](THIRD-PARTY-NOTICES.txt) and the binary archive's runtime notices when redistributing.
