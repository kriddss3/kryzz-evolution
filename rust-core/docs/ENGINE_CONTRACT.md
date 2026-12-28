# Core, companion and event boundary

## Project and manual work

Use argument arrays and UTF-8, with no shell. Read one JSON value for each `--json` command, except the explicitly selected replay sequence below. Exit 0 indicates completion, 1 a failed verdict or gate, and 2 a block with a redacted diagnostic. Treat an interruption or broken pipe as terminal. Never retry automatically.

For an operator-directed change, follow the [scoped project workflow](PROJECTS.md). A `project prompt` job is bound to that selection and the explicit budget. It must use `project check` and `project approve`. A manual packet with an explicit `library` extension is for a human operator only. The separate engine's v0.4 native packet parser does not accept this extension.

Direct requests use the [fixed chat contract](PROVIDERS.md) in the Rust CLI. A direct project job starts prepared, reserves each HTTPS attempt durably while sending and enters pending only after an exact, scoped answer passes structural validation. The answer hash in the ledger is the canonical JSON digest. A blocked or cancelled dispatch grants no retry. A successful [proposal](../schemas/direct-proposal.schema.json) has no verdict or approval. The final receipt includes request and answer digests and token counts per turn. No provider text or tool stream is available through the manual event API. The native helper never receives this direct request or key.

For an independent manual learning cycle, issue `app handoff PLAN --out JOBS`. The public `kryzz.exchange/v2` packet contains the selected source, goal, task constraints, notes, advice and a one-use ticket. The operator preset and the owner checks stay private. Submit an unassisted reply with `app cycle PLAN --answer ANSWER --out SESSION --max-calls 0` for an independent rules-based review. Use `app check` on an ordinary reference-assisted app request. No live tool, search or engine callback occurs.

Poll `kryzz -p PROJECT --json app events --after 0` once for the latest manual cycle. Pin `cycle` for subsequent calls with `app events CYCLE --after CURSOR`. The [manual event schema](../schemas/events.schema.json) uses `kryzz.events/v1`. Resolve [route.schema.json](../schemas/route.schema.json) locally. Sequence numbers begin at one. The cursor is the full count, with at most 64 records. A manual cycle has zero attempts and no step cap. Every parent is null. The stages are `checking`, `complete` and `blocked`. Only the verdict carries named Boolean checks and the exact diff digest. A complete cycle can fail grading. Stop on a terminal stage or local deadline. A hard process termination can leave an old stage visible.

Events omit source, model text, expected values, notes, library content, search excerpts and raw engine streams. Never interpret a notification as approval. Check the [report](../schemas/app-review.schema.json), inspect `candidate.diff` and require a separate export decision. The CLI verifies the selected candidate and evidence again.

## Verified zero-call companion operations

On Linux x86-64 this CLI can call the separately distributed **kryzz-native-engine 0.4.0**. It requires the exact reviewed release, an absolute local path, a protected installation and a private temporary working directory. The CLI defaults to a sibling named `kryzz-native-engine`. To choose a different location, append `--executable ABSOLUTE_PATH`. No PATH search, shell or credentials are used. The adapter checks the version, executes the open file descriptor after hashing it, clears inherited variables, bounds input, output and elapsed time, and suppresses raw stderr. There is no generic command passthrough.

| Artifact | Raw SHA-256 |
|---|---|
| Linux helper | `3828f7fca0df840babdd94fdb1bf87a33202f660c1ecd8156ecff1c04625e9ba` |
| Linux container worker | `06fd677641797354ef724adadf256a4917c7cab38f7f102ae9d58800c40ce5b5` |

```sh
kryzz --json native catalog
kryzz --json native replay
kryzz --json native replay --events
kryzz --json native probe --image IMAGE_ID --worker-sha256 WORKER_SHA256
kryzz --json research web --request web.json --dry-run
kryzz --json research images --request images.json --dry-run
```

* `catalog` returns the reviewed `kryzz.native-catalog/v1` for DeepSeek, OpenAI, Groq and both Parallel endpoints. The larger provider directory includes other saved configurations. A service listing cannot grant network access.
* `replay` calls the real helper's synthetic two-turn protocol test. The CLI compares all seven incremental envelopes to the terminal feed and pins the full deterministic vector after validating the variable cycle, timestamps and elapsed time. The response is `kryzz.native-replay/v1` with `fixture=true`, `calls=0`, `approved=false`, a verified feed and two hashes. There is no candidate, project, learning evidence or Docker execution. `--events` returns the seven verified `kryzz.events/v1` lines followed by that summary, **after** reconciliation. This is buffered replay, with no live stream or project cursor. The manual event schema applies only to `app events`.
* `probe` requests a local image by immutable `sha256:` ID and the reviewed worker digest. A missing or mismatched image blocks. The helper's successful `kryzz.native-probe/v1` describes that sandbox only. Even `live_supported=true` there would not enable live operations in this CLI. The core reports `features.native_live=false`. Its separate `live_coding=true` describes direct HTTPS support only.
* `research` accepts the helper's public query file, for example `{"objective":"Find accessible navigation examples","search_queries":["keyboard menu patterns"]}`. A dry run returns the normalized request, approved endpoint and zero calls. No network access or URL fetching occurs. Search documents and engine results are never added to a project automatically.

Windows and other platforms have no reviewed helper artifact in this build. They reject all companion commands. The core's Linux package does not bundle the helper, worker, OpenCode, Docker or an image. The catalog, replay and dry runs need only the reviewed helper. The probe additionally needs the operator's trusted local builder image.

## Conditions before native OpenCode live integration

This companion adapter has no paid path. `app native-runtime`, `app native-demo`, automatic cycles, live research and `native run` are blocked. The live `EngineAdapter` remains rejecting. No earlier approval carries over to a later request. The following records the boundary for a separate, tested integration.

1. Verify the reviewed helper, compiled worker and OpenCode 2.6.7 binary, trusted local container image and cgroup v2 proof of CPU, memory and process quotas. Require the proof on every live operation before sending a real packet. Keep the builder image separate from the grader. No host project mounts, external worker network, account storage or evaluator data.
2. Validate the saved native build route against the helper catalog and require explicit per-run native, live and spending consent. Reserve calls before dispatch. The helper needs 2–8 steps, equal steps and calls, 1–90 seconds, up to 8,192 output tokens and a total at least that large, at most 100,000. Forward only the selected credential to the approved host process. No automatic provider selection or retry.
3. Send only a reviewed `kryzz.exchange/v2` packet on stdin, never an owner file, private path, credential, library extension or hidden grader. Keep the parent-side scope, ticket, budget, route and original hashes authoritative. Bound the input to 1,200,000 bytes and each output line to 1,600,000 bytes. Reject unexpected fields, duplicate keys and inconsistent usage, cycles, tool calls, cursors or final feed.
4. Require `kryzz.native-result/v1` with `kind=run`, `status=requires_independent_check`, `proof.fixture=false`, `approved=false`, `grade=null`, matching scope, ticket, approvals, route, runtime and proof digests. Forward only the untrusted `reply` to the independent app grader. Recompute the patch from frozen files. A synthetic reply, feed or provider verdict cannot authorize export or learning.
5. Live Parallel use needs a separate search budget and consent. Revalidate any shared `kryzz.research/v1` references explicitly. Never implicitly share sources, query results or image links. Rehearse cancellation, interrupted sessions, positive and failed quota proofs, secret filtering and Windows behavior before advertising live support.
