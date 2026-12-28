# Kryzz Evolution · Rust CLI and learning core

**0.4.0-rust.5 is an opt-in preview.** The native `kryzz` CLI and `kryzz_core` library manage projects, check a bounded function language, grade selected browser-app files in Docker and promote lessons only from verified evidence. The shared Rust skill manager handles local reference documents. The CLI has no Python runtime dependency. The first demo needs neither Docker nor a network connection.

**Direct API proposals and manual projects are available.** Choose OpenRouter, DeepSeek or OpenAI explicitly and review the exact packet before consenting to a potentially billable request. The CLI can produce a diff without Docker. Grading and approved export require Docker. Live accounts, Windows execution and GUI integration were not tested. Native OpenCode execution and paid search remain disabled. Follow the [project workflow](docs/PROJECTS.md) to scope a real checkout, confirm the owner checks, prepare a prompt, grade an answer and export a reviewed copy. See the [desktop contract](docs/DESKTOP.md) for the matched launcher and [engine contract](docs/ENGINE_CONTRACT.md) for the optional verified Linux catalog, offline replay, sandbox probe and Parallel dry runs. The GUI and companion are separate artifacts. Check the [command inventory and results](VERIFICATION.md) before integrating.

**Using a ChatGPT subscription?** Follow the [Codex CLI handoff](docs/CODEX.md). Check a trusted client, review and authorize one packet, submit it yourself in a separate read-only session and import the answer for independent review. Kryzz has no unattended Codex mode or API-key fallback. Check eligibility, usage and any credit charges in Codex yourself.

### Upgrading from 0.3

Earlier projects remain in `~/.kryzz-evolution` or the previously selected root. The Rust default is `~/.kryzz-native`. On Windows these directories are under `%USERPROFILE%`. There is **no SQLite migration**. Keep the previous install for its project history. A new native project with the same ID has separate evidence and settings. An inherited `KRYZZ_HOME` pointing at the legacy default is skipped. Explicitly selecting the legacy default as an output or home is blocked. For a custom legacy location, choose a separate private native root with `--home`.

Use `kryzz --json capabilities` and `kryzz --json storage` to check this build before opening a project. The second command checks for the old directory without opening SQLite or scanning its contents.

## Run the Linux archive

Extract the archive, enter its directory and use a private home. The executable is static Linux x86-64. Start with a fresh project.

```sh
sha256sum -c MANIFEST.sha256
./kryzz --version
./kryzz --json capabilities
./kryzz --json storage
./kryzz demo
./kryzz -p studio library list --scope builtin
./kryzz -p studio shell
```

The function demo rejects a rewrite that loses a protected check. A second tactic improves both validation and holdout, gets approved in the synthetic project, and is reused by a new process and a second task. These measurements concern deterministic fixtures. No model weights change.

## Build the source preview

Keep `rust-core/` and the unchanged `skills-core/` version 0.1.0 beside one another. The overlay contains only `rust-core/`. From the repository root check the shared dependency before building. Cargo uses `rust-core/Cargo.lock`. The shared crate requires a C toolchain for its bundled SQLite and TLS dependencies.

```sh
sha256sum -c rust-core/verification/skills-dependency.sha256
cd rust-core
cargo fetch --locked
cargo test --locked --offline
cargo build --release --locked --offline
./target/release/kryzz demo
```

Use Rust 1.91 or later. For a static Linux release, install the `x86_64-unknown-linux-musl` target and use a matching C compiler and archiver. Pass `--target x86_64-unknown-linux-musl` to the release build. For Windows use the corresponding native Rust and C toolchains and run `.\target\release\kryzz.exe demo`. The x86-64 Windows CLI and test executables were cross-linked. Windows execution, GUI startup and installer verification remain outstanding.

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

The reference prompt is preserved for interchange and describes a broader grammar than this checker. Restrict replies to the forms below. Unsupported input blocks verification. Only a verified result consumes the ticket. Unknown external price and token usage are JSON null. Manual generation cannot supply matched arms.

* Use one ASCII function with one to six plain parameters, four-space indentation, a final return and at most 16 fields, guards and return steps combined. There are no tabs, annotations, default arguments, comments in the function, imports or loops.
* Supported shapes include immutable bindings, guarded returns, simple comparisons, numeric membership, integer products, two-operand min or max and selected string transformations. Supported labels use optional trimming and lowercase or case folding with a literal space replacement or split-and-join. The parser in `src/evaluator/` is authoritative. Unicode folding uses Unicode 9 tables and can differ on newer characters.
* The checker consumes up to 24 tasks per suite and 20 checks per task. Suite input is capped at 512,000 bytes and each function at 4,096 bytes. Training inputs and expected answers never enter the prompt. The operator must still inspect the task text for leakage.

## Grade the bundled browser app

Use an existing, trusted, local Linux Node 24 Docker image with `/usr/bin/prlimit` and `/usr/local/bin/node`. Replace the example tag if needed. The CLI never pulls an image or uses host Node. A missing image or invalid isolation proof blocks grading.

```sh
./kryzz -p rehearsal app runtime --image node:24-bookworm
./kryzz -p rehearsal --json app demo tests/fixtures/workshop --out rehearsal-output
```

The broken patch passes 6 of 8 checks. The corrected patch passes all 8. Compare `broken/candidate.diff` and `fixed/candidate.diff` inside the output directory. The rehearsal exports `accepted/` and `restored/` automatically only for the pinned workshop and both exact patches. It leaves the lesson proposed. The real review flow below requires an explicit export decision.

## Manual project work

Use new paths outside the selected source and project state. The owner manifest names the exact editable scope, goals and private acceptance checks. Inspect the request locally before sharing it. Only `jobs/request.json` is intended for the responder. Keep `operator.json`, the owner manifest, checks and project state private.

```sh
./kryzz -p workshop app runtime --image node:24-bookworm
./kryzz -p workshop app plan tests/fixtures/workshop/owner.json tests/fixtures/workshop/source --out plan
./kryzz -p workshop app handoff plan --out jobs
```

A reply file contains exactly the issued `ticket` and a `changes` array of full UTF-8 file replacements. For this exercise `tests/fixtures/workshop/fixed.json` supplies that array. The initial preflight leaves the ticket pending. A cycle consumes one current manual handoff and independently grades it. The default critic and reviewer use local rules.

```sh
./kryzz -p workshop app validate-reply plan answer.json
./kryzz -p workshop --json app cycle plan --answer answer.json --out session --max-calls 0
./kryzz -p workshop --json app events --after 0
./kryzz -p workshop app panel --ascii
```

Inspect `session/review/report.json` and `session/review/candidate.diff`. A completed cycle can contain a failed verdict. Export only an unchanged passing review. Replace `RUN_ID` with the actual run ID. Both commands write to fresh directories.

```sh
./kryzz -p workshop app approve plan session/review --out approved
./kryzz -p workshop app rollback plan RUN_ID --out restored
```

For a standalone manual exchange, use `app request plan --out request.json` and `app check plan answer.json --out review`. Use `app review RUN_ID` for an independent lesson proposal. `--from-project OTHER` on a request retrieves only approved app advice. External references and cross-project advice are excluded from earning learning credit.

## Compare app lessons

An app proposal can become active only through an independent, blind comparison. Freeze separate validation and holdout owner plans with the appropriate `split`. Use distinct source, goals and behavioral cases. Replace capitalized IDs, directories and the common model label below with the reviewed values.

```sh
./kryzz -p workshop app pair LESSON_ID VALIDATION_PLAN HOLDOUT_PLAN --out packets
./kryzz -p workshop app score PAIR_ID VALIDATION_PLAN HOLDOUT_PLAN ANSWERS --attest-matched --model MODEL_LABEL
./kryzz -p workshop app inspect PAIR_ID
./kryzz -p workshop app promote LESSON_ID
./kryzz -p workshop app revert quantity
```

Each packet goes to a separate fresh session. Keep settings, model and budget identical. The answers directory must contain only the four matching ticket filenames. Use `--attest-matched` only if you can confirm those conditions. Otherwise omit both flags and obtain a measurement only. The public `sample` lesson always remains measurement-only. The CLI reserves blind cases at export, commits all four answer hashes before the first grade and never retries an interrupted sealed trial. A candidate needs a strict gain and a full pass with no loss on **each** split. Approval revalidates the hashes and arm results. `app reject` closes an unresolved proposal. `app revert` moves the active version back without erasing history.

## Reference library

The terminal offers one local update review on an interactive launch. The default answer declines. Redirected input or output, JSON mode and one-shot commands skip the offer. Metadata checks default to offline. With `library settings online` the startup offer displays pending local proposals. A separate `library check` can then query the two pinned public sources for metadata only. No provider key, install, download of new instructions or model call is needed for startup.

```sh
./kryzz -p studio library list --scope builtin
./kryzz -p studio library list --scope installed
./kryzz -p studio library list --scope learned
./kryzz -p studio library show builtin/plan
./kryzz -p studio library make draft.json
```

To import an existing local Markdown document, use `library drop-in PATH` with a directory containing `SKILL.md` or the file itself. Only that file is staged. Use the supported name and description front matter and inert prose. Scripts, assets and linked files are never included. Inspect the proposed body. Confirm its `approval` digest with `library approve DIGEST` before separately enabling the reviewed document. No startup action installs or enables a new document.

Edit the draft locally. `library stage draft.json` proposes it. Inspect `library review all` and approve the exact review digest with `library approve DIGEST`. Approval leaves the document disabled. Use `library enable installed/ID --expect SHA256` with the current document hash from `library show installed/ID`. Disable, pin, unpin, rollback and removal also check the current hash. Dismissal checks the review digest. Put newer versions of existing imports in `HOME/skill-library/inbox/ID.json` under the chosen Kryzz home.

Use repeatable `--skill builtin/plan` or `--skill installed/ID` only when intentionally exporting an enabled document. Function `run --backend manual` shares the `--skill-tokens` byte cap, up to 2,000. App `request` and `handoff` allow 8,192 escaped bytes including notices. References are inert data. Revalidating the issued packet binds the selected versions. Grade assisted app replies with `app check`. These runs cannot seed a learned lesson. `learned/KEY` and `learned/app/KEY` are read-only views of the native ledger. Library commands cannot promote, enable or roll them back.

## Providers and desktop clients

See [provider planning](docs/PROVIDERS.md) and the [integration contract](docs/ENGINE_CONTRACT.md). The registry contains 41 v0.4 entries. The saved defaults remain a manual builder with offline advisory rules. Check `project_build` on each catalog row. Engine planning is offline. Only `project send` can dispatch an approved direct coding request. The manual `--opencode` option describes a user-operated handoff. For the official Codex CLI, select `app route build codex MODEL` and use `codex prepare`, `codex handoff` and `codex import`.

Global options precede the command. Use `--home PATH -p NAME --json`. A completed call emits one JSON value on stdout except for explicit `native replay --events`, which uses verified JSON Lines. Exit 0 indicates success. Exit 1 carries verified failure or gate rejection. Exit 2 reports a block on stderr. Check the receipt and exit together. `--version` emits the bare version. The [schemas](schemas/) describe the public shapes. Only a checked ledger transition can grant approval.

## State and trust

* `--home` overrides a non-legacy `KRYZZ_HOME`, which overrides `~/.kryzz-native`. Native projects live under `project-NAME/`. The CLI refuses legacy SQLite projects and their sidecars before using the shared manager. Project data lives in `native-state.json`, a checksummed, unencrypted JSON snapshot capped at 32 MB. A short writer lock, revision check and atomic replacement protect saves. Use private local storage with project mode 0700 on Unix and a private ACL on Windows. Protect the trusted directory against concurrent replacement. Checksums detect drift but cannot authenticate a malicious administrator.
* The engine fingerprint covers source, provider data, the shared skill code and catalog, Cargo configuration, compiler version and target. Keep older projects with their matching executable. A changed runtime requires fresh evidence. No automatic state conversion runs.
* Function requests allow 1–48 invocations, 1–1,800 seconds, up to 500,000 model tokens and 16,384 prompt bytes. Offline arms use zero model tokens. Manual usage remains external. Validation must preserve protected tasks, credit a relevant change and avoid all losses. The final holdout is retired on disk before its first arm. Both split summaries and all evidence hashes are rechecked on approval.
* The app grader trusts the administrator-selected image and local daemon. It uses an isolated Docker CLI configuration, no network or IPC, no mounts, a read-only root, no capabilities, no new privileges, seccomp and a fixed unprivileged entry point. Each observation proves resource limits inside the worker. Host-side checks retain expected answers. Link and behavioral calls run only inside disposable containers. Literal checks and comparisons run in Rust.
* `stop` blocks new work and interrupts direct requests and Docker grading at checkpoints. A submitted request can still incur charges. Inspect failures before `resume`. A hard process kill can leave a stale event stage or an incomplete new output directory. Use fresh paths. A failed export cannot authorize production writes.
* Only the public synthetic card pin is recognized for GameKit. No private reference packs are included. Keep secrets and sensitive text out of all inputs. Pattern filters can miss disguised credentials and reject valid text. No general host interpreter or shell evaluates submitted code.

## License

Original code and synthetic fixtures use the [Apache License, Version 2.0](LICENSE). This port adapts public Kryzz function and app contracts, the pinned Node worker and synthetic workshop and retry fixtures. Dependencies and edited catalog checklists retain their licenses. Keep [third-party notices](THIRD-PARTY-NOTICES.txt) and the archive runtime notices with redistributions.
