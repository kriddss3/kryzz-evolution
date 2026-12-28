# Native engine events for the MAGI graph

## Current behavior

The native CLI ships the offline adapter. It emits no live agent events. Desktop stage results still come from CLI evidence. A route, plan, step count or successful check cannot create a child. The optional synthetic preview has a separate source and label.

[`NativeEvents`](src/native_events.rs) validates a stream and projects its children into [`Graph::reconcile`](src/graph.rs). It has no provider, process, file or network access. It cannot decide verification, billing, approval, promotion or rollback.

## Connecting a future supervisor

1. The trusted native supervisor must reserve the run ID before execution and supply it to the desktop over the authenticated launch channel. Today's function runner creates its ID after assessment. Live streaming requires that integration change. Never take the expected ID from the first frame.
2. Use a dedicated pipe controlled by the trusted supervisor. Keep it inaccessible to model processes and project code. The source field identifies a protocol and provides **no authentication**. Disregard any apparent records in stdout, stderr, prompts, responses, logs, project files or CLI snapshots.
3. For each actual invocation, bind a stable slot to its approved engine and role. Check the role on `EngineEvent::Started` against the invocation. Wrap only validated callbacks from [`EngineAdapter::run`](../rust-core/src/engine.rs). Assign sequence numbers at one serialized writer across all agents. Only the supervisor may report the terminal outcome after the adapter returns and optionally retire that child later.
4. Create one `NativeEvents::new(expected_run)` per trusted stream. On a worker, repeatedly call `read_next(&mut reader)`. Each `Ok(true)` permits a snapshot via `agents()`. Send bounded updates to the UI tagged with the active launch identity. Ignore stale workers. Keep deadlines and cancellation in the transport owner because a blocking reader can wait for bytes.
5. On the UI thread, reset the child graph when switching runs or leaving preview, then call `graph.reconcile(agents, now, reduced)`. Preserve primary stage observations. Disable preview during a live stream. On cancellation, invalid data, failed transport or a stale project, discard that stream and its children. Do not retry from a suffix or infer an agent outcome.
6. `Ok(false)` indicates validated EOF. For a transport that already preserves individual record boundaries, use `ingest(&bytes)` instead and call `finish()` once at EOF. EOF requires at least one started agent and a terminal event for every child. A failed agent can be part of a complete stream.

## Version 1 format

Each NDJSON record is a single UTF-8 object terminated by LF or CRLF. The 1,024-byte limit includes the terminator. An isolated `ingest` frame may omit the terminator. The reader consumes at most 1,025 bytes while detecting oversize records. A run allows at most 4,096 records and ten fixed-width child slots. Only the latest state per slot is kept. Invalid frames close the stream, clear the projection and return a fixed diagnostic without echoing external bytes.

| Required field | Accepted value |
| --- | --- |
| `source` | `kryzz.engine.v1` |
| `run_id` | The expected core ID, `r-` followed by ten lowercase hexadecimal digits |
| `seq` | Consecutive integer starting at 1, shared by all children in the run |
| `agent_id` | A stable display slot from `N01` to `N10`, never reused during the run |
| `engine` | `native_opencode`, `direct_api`, `codex` or `claude`, fixed for that slot |
| `payload` | Exactly one object from the table below |

The first three payloads match the core's serialized `EngineEvent`. The last two are supervisor-only records defined for this protocol. Reject unknown or duplicate fields, unexpected types, arrays and extra records. Use literal ASCII names and string values with the spelling shown.

| `event` | Other required fields | Graph effect |
| --- | --- | --- |
| `started` | `role` of `build`, `critic` or `reviewer` | Start a new child. Build attaches to Build. Critic and reviewer attach to Critique. Verify remains independent. |
| `step` | `index` as a strictly increasing unsigned 32-bit integer per child | Keep running. No percentage. |
| `usage` | `input_tokens` and `output_tokens` as unsigned 32-bit integers | Keep running. Store the latest observation without estimating cost. |
| `finished` | `outcome` of `completed` or `failed` | Mark the child Complete or Agent error exactly once. Only retirement may follow for it. |
| `retired` | None | Remove a finished child from the next graph snapshot. Its ID remains reserved until this run ends. Reject any further records for that slot. |

Only `started` creates a child. A completed invocation may still yield an invalid answer or fail trusted checks. The normal verification and human decision paths remain authoritative.

## Synthetic example for tests only

These invented records illustrate framing. They are never loaded by the app.

```jsonl
{"source":"kryzz.engine.v1","run_id":"r-0123456789","seq":1,"agent_id":"N01","engine":"native_opencode","payload":{"event":"started","role":"build"}}
{"source":"kryzz.engine.v1","run_id":"r-0123456789","seq":2,"agent_id":"N01","engine":"native_opencode","payload":{"event":"step","index":0}}
{"source":"kryzz.engine.v1","run_id":"r-0123456789","seq":3,"agent_id":"N01","engine":"native_opencode","payload":{"event":"finished","outcome":"failed"}}
```

From `desktop/`, run `cargo test --locked --offline native_events::` with dependencies already cached. Tests use only synthetic records.
