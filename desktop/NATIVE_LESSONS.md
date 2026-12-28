# Native learned lessons

The desktop reads approved **task lessons** from one selected native Kryzz project. Personal imports and bundled checklists stay in the skills library. The native port `0.3.0-rust.1` does not support app approvals. Candidates, quarantined references, app plans and proposed or eligible lessons never appear as learned rows.

## Bridge contract

Use `native_lessons::read(project, invoke)` from a worker. The callback takes a command suffix as a slice of arguments and returns one parsed `serde_json::Value` or a string error. A bridge with a project-bound JSON method can call it directly.

```rust
crate::native_lessons::read(&self.project, |args| self.json(args))
```

Bind the worker to the same trusted native executable, private home and selected project for every call. Supply the global arguments `--home DIR -p PROJECT --json` separately. Preserve the bridge’s output and time limits, validate the process result and parse the original JSON without filtering out fields. Keep the worker off the render thread and discard late results after project switches. The native CLI may create the project directory on first open, even for a read command. Use an existing project when discovery must leave the filesystem untouched.

The adapter performs no file access or writes. Its only requests are as follows.

| Arguments | Required result |
| --- | --- |
| `status` | Matching project, stop flag, active version pointers and proposal summaries |
| `skills` | Approved history counts and the core’s selected active documents |
| `inspect KEY` | Complete ordered array for that key, including approval IDs |
| `inspect PROMOTION_ID` | The selected approved candidate, suite and evidence receipt |
| `status` | Same status as at the start |

Each key has two inspection requests. The limit is 128 keys, matching the library view. An empty project requires three calls. The adapter rejects malformed IDs before using them as arguments. It only accepts the native release’s printable single-line ASCII lesson text and promotion IDs of the form `p-` followed by ten lowercase hexadecimal digits.

## Display and recovery

Replace any existing `learned` rows with this result. Leave `builtin`, `installed` and their pending approvals intact. Clear the learned note on success. On error remove stale learned rows and show the returned message in `learned_note`. A successful empty vector means there is no approved task history. An unavailable or inconsistent project returns an error.

| Active pointer | Display |
| --- | --- |
| Latest approved version | Active, with that version enabled |
| Earlier positive version | Active, with the restored version enabled and the rollback in its summary |
| Zero | Rolled back, with the last approved version shown as disabled history |

A stopped project can still have an active selection. The project stop flag continues to govern execution. Every row has key `learned/KEY` and is locked. Its pin is the native promotion ID. Its SHA-256 covers the display document, including the summary. It carries no change token, pending installation or personal rollback action. Approval, rejection and rollback remain separate actions in the project’s operator workflow.

## Limits of the evidence

The reader cross-checks the history against approved proposal summaries and active documents. For the displayed version it compares the complete candidate, checks the spent suite pin and gate summaries, and recomputes the native candidate and evidence digests. The native core owns the original deterministic verification. A display read cannot reconstruct the private suite checks or authenticate a modified local installation. Separate commands have no shared revision token. Matching initial and final status detects visible changes during a read but does not guarantee an atomic snapshot. Reload after any project action.

## Verification

Run `cargo test --locked --offline native_lessons::tests` from the desktop crate with cached dependencies. The synthetic callbacks exercise activation, both rollback forms, rejection of inconsistent or stale records, input limits and the native JSON digest format.

A separate Linux x86-64 check exercised the adapter against the released native CLI (SHA-256 `0403f967c2976c3f515f3c84129b4ff709477319ee33025be7eeac4f78dc9985`). In a disposable offline project using `fixtures/retry.json`, eligibility left the history empty. After explicit fixture approval the reader returned `learned/retry-bounds` active at version 1. After the separate fixture rollback it returned the same approval as disabled history. The reader issued only the five commands listed above for each populated read. The older-positive-version case was tested using synthetic responses.
