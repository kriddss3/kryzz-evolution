# Pair the desktop with the Rust CLI

This source preview connects the existing Rust desktop and skills library to the verified `0.3.0-rust.1` CLI. It runs one offline retry-policy experiment. The checker treats the Python-shaped example as data and evaluates its supported operations in Rust. No Python process is involved on the Rust path. The standalone Rust CLI does not launch the desktop yet.

## Run the verified Linux pair

Use a trusted checkout with `desktop/` and `skills-core/` side by side. Build on Linux x86-64 with Rust 1.91 or later, the normal eframe system libraries and a populated dependency cache. The CLI binary must already be extracted in a private directory. The example assumes the release folder is under your home directory. Verify the release digest independently before extraction.

```sh
cd desktop
cargo build --locked --release --offline
CLI="$HOME/Kryzz-Evolution-0.3.0-rust.1-linux-x86_64/kryzz"
PIN=0403f967c2976c3f515f3c84129b4ff709477319ee33025be7eeac4f78dc9985
printf '%s  %s\n' "$PIN" "$CLI" | sha256sum --check - &&
  ./target/release/kryzz-desktop --core rust --rust-cli "$CLI" \
    --rust-sha256 "$PIN" --project retry-lab --wide
```

Adjust the desktop path if using `CARGO_TARGET_DIR`. The digest above identifies the **executable** supplied for this preview. A locally rebuilt program needs its own independently reviewed digest. Do not derive a trust decision from a checksum included with an unknown download.

1. Open **Settings → Project runtime**. Check the selected CLI file, expected SHA-256, verified core version and available capabilities.
2. Start **Run offline** in a fresh project. The baseline misses three checks. Inspect **Evaluations** and select **Review** for the exact rule, train, validation and holdout results. Eligibility leaves the lesson inactive.
3. **Approve & replay** activates the eligible project lesson. **Reject** closes it without activation. The desktop verifies the displayed proposal again immediately before the CLI decision. Approval and replay are separate operations. Reload if an interruption occurs.
4. After approval, open **Skills → Learned by Kryzz**. Inspect the active version, promotion ID and evidence. **Knowledge → Roll back lesson → Disable lesson** deactivates this fixture's rule. **Replay** measures the baseline again. The approved record remains as disabled history.

## Choose a runtime

| Selection | Behavior |
| --- | --- |
| `--core rust` | Requires an absolute local `--rust-cli` and a lowercase `--rust-sha256`. Missing or mismatched pairing blocks the native operation. There is no automatic fallback. |
| `--core legacy --harness /trusted/checkout` | Keeps the legacy workflow. Python 3.11 or later and the v0.2 or v0.3 harness are required. |
| Both pairing arguments and `--harness` | Enables switching in Settings. `--core` selects the initial runtime. Without it the Rust pairing takes precedence. |
| No Rust arguments or paired manifest | Preserves legacy startup for the existing distribution. |
| Future managed Windows release | The adjacent reviewed manifest binds the installed components. The GUI requires matching CLI and desktop versions and disables runtime overrides. This combination is currently blocked. |

Changing the runtime clears the loaded receipt, graph, form values and pending decision. Refresh or load a project to probe it. A switch cannot interrupt an in-flight command or library operation. The choice is session-local. `--project ID` requests a load at startup. `--skills` opens Skills directly.

### Keep the stores separate

- Native state defaults to `~/.kryzz-native/project-ID`. Use `--rust-home /absolute/private/directory` to change the root. Pass that same root to the Rust CLI using `--home`. If the standalone CLI uses `KRYZZ_HOME`, specify its path explicitly with `--rust-home` in the desktop. No implicit migration occurs.
- Legacy desktop state defaults to `~/.kryzz-desktop`. The reference library uses `~/.kryzz-evolution`. Existing `KRYZZ_DESKTOP_HOME` and `KRYZZ_HOME` overrides for the library retain their precedence. Use separate, private directories outside the executable and checkout trees.
- The desktop rejects a foreign project format, unrelated suite, changed fixture or conflicting receipt before a decision. The GUI writes only the embedded suite, temporary candidate and verified diff files in the project. The CLI owns the ledger, decisions and stop flag. The skills manager owns personal checklists.
- For independent readback, use `"$CLI" --home "$HOME/.kryzz-native" -p retry-lab --json status` and replace `status` with `skills` or `inspect ID`. The published CLI's `skills` command reports task lessons. It has no `library` dispatcher yet. The GUI embeds the existing Rust library for built-in and personal skills.

## Protocol and trust boundary

The bridge checks the absolute native file and its digest before each launch. It rejects redirects and script entry points. Use a trusted private installation. Path checks cannot protect against a process that can replace an executable between verification and launch. A digest protects integrity relative to its trusted source.

The only text request is `--version` and it must succeed. Other calls use explicit argument arrays prefixed by `--home DIR -p PROJECT --json` with null stdin, a cleared environment and a private working directory. On Windows only system and temporary-directory variables needed for the child are restored. CLI stdout and stderr are individually capped at 2 MiB. Each process has a 35-second deadline, or 195 seconds for `evolve`.

| Purpose | CLI requests and checks |
| --- | --- |
| Probe | Check exact version, `providers` directory, project `status`, `app routes`, `skills` and `app engine-plan --max-calls 3` against the required JSON fields. The preview has no generic capabilities command. |
| Evaluate | Pin `task`, run the fixed `repair` backend on `retry`, inspect the result, request `review`, then `evolve`. Check source, suite and code hashes, split sizes and check booleans before showing a decision. |
| Decide | Re-read status and proposal. Match the reviewed digest and eligibility, then use `approve` or `reject` only after confirmation. A rollback targets the reviewed active version 1 of `retry-bounds` and sets its pointer to 0. |
| Manage | Use `stop` and `resume` on the selected project. `app route` stores a preset only. The engine plan is metadata. No provider or live search command is callable from this bridge. |
| Read lessons | [The read-only adapter](NATIVE_LESSONS.md) uses only `status`, `skills` and bounded `inspect` requests. It cross-checks the active pointer, history, approval and evidence. No direct ledger parse or mutation. |

A failed `run` and `inspect` of that failed run both return 1 with `passed=false`. A rejected comparison returns 1 with `state=rejected`. Success and failure have to match the command and receipt. Incomplete results, inconsistent state and unexpected codes block further decisions until a reload. The CLI remains the authority for checking and promotion.

## Before enabling additional components

1. Revalidate the CLI version, JSON fixtures, offline behavior, project home and independent readback whenever the core changes. Do not extend this exact-version adapter by matching a prefix.
2. Connect [the engine event reader](NATIVE_EVENTS.md) only to the dedicated, trusted supervisor channel once it provides a preassigned run ID and a complete lifecycle. The private `follow_engine` worker has a tested UI handoff and no live transport in this preview. Do not turn plans or provider counts into nodes.
3. Keep app approvals, Docker jobs and paid inference disabled until the corresponding operator controls and verifier paths have actual integration tests. Keep personal skill updates subject to review. A learned record cannot grant execution authority.
4. Complete [the native Windows release gates](rust-package/README.md) with the matched CLI, engine, skill manager and desktop, verified notices and a clean Windows x64 test account. Keep the earlier Python-based installer intact.
