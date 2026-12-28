# Portable CLI contracts · 0.4

These contracts let a separate core or GUI replay the boundary without installing upstream services. Both [native](native.contract.json) and [search](parallel.contract.json) examples contain only synthetic data. They are executable specifications exercised by `tests/test_native.py` and `tests/test_parallel.py`. They grant no authorization. Implementations should reject unknown actions, unrecognized schema versions, repeated JSON keys and nonfinite numbers.

Use UTF-8 JSON over stdout and argument arrays with no shell. A CLI call writes one JSON value with global `--json`. Status 0 means the command completed, 1 means a failed verdict or gate, 2 means blocked and 130 means interrupted. Treat error text as diagnostic only. Never use stdout as a command. Compare hashes of binary files over raw bytes. Object hashes use compact sorted-key JSON, ASCII escapes including UTF-16 surrogate pairs, no whitespace or trailing newline, UTF-8 encoding and lowercase SHA-256. String hashes use direct UTF-8 bytes.

## Project events

Poll `kryzz -p PROJECT --json app events CYCLE --after N`. Omit the cycle ID on the first call to get the most recently recorded cycle, then pin it. Start at zero. Do not use a previous cycle's cursor. Poll only while viewing a running cycle and stop when it reaches a terminal state or a local deadline. A hard process termination can leave a stale stage. Never start a replacement run automatically.

| Envelope field | Value |
| --- | --- |
| `schema` | `kryzz.events/v1` |
| `cycle`, `state`, `fixture` | Local cycle ID, current stage and Boolean. Fixture usage is synthetic. |
| `routes` | Build, critic and reviewer objects with role, provider, model, seconds, tokens, output and optional endpoint or port configuration. No credentials. |
| `attempts`, `call_cap`, `step_cap` | Reserved attempts consumed, authorized invocation ceiling and optional native step ceiling. Fixture attempts and live call cap are zero. |
| `run`, `proposal` | Nullable owner check receipt ID and pending lesson ID. Neither is approval. |
| `events`, `cursor` | Events after the supplied index and total count for the cycle. Use the returned cursor for the next read. At most 64 records per cycle. |

Each event has positive, one-based `seq`, UTC `at`, `kind`, `stage`, `agent` and nullable `parent_id`. The native session has one build agent and no spawned children. This release rejects subagent activity and always emits null parents. A front end must not invent nested activity. A stage can be `build`, `checking`, `critic`, `reviewer`, `complete` or `blocked`. Offline advisory rules can finish without an additional live stage.

| Kind | Additional fields |
| --- | --- |
| `stage` | Stage transition. Complete means processing ended. Inspect the verdict before showing a pass. |
| `request` | Native `turn` counted from one. Recorded before external dispatch. |
| `response` | Native `turn`, `usage` containing `input_tokens`, `output_tokens` and nullable `cost_usd`. |
| `tool` | Native `turn`, `tool`, canonical `target` and `status` of completed or error. CLI observations can arrive after a later request. Join by turn. |
| `verdict` | `passed`, a `checks` map of check ID to Boolean, and `diff_sha256` for the exact candidate diff. |

Never serialize model text, hidden cases, source, search excerpts, keys or raw CLI streams into the event feed. The local output directory contains the review artifact under `review/candidate.diff` with `review/report.json` beside it. The fixture puts that directory under `session`. Inspect the receipt and diff before separate export. Use `app approve` to revalidate the candidate. No UI event authorizes a write. A checked run can still have a blocked later advisory role.

## Native session protocol

Host and worker use bidirectional, bounded Docker stdio. The host first sends the exact pinned supervisor source bytes to an isolated Python interpreter. Then exchange compact newline-terminated JSON records of at most 1,600,000 bytes each. The host reads at most 72 worker records. No external network interface, account storage, evaluator, source mount or secret is passed through Docker. The host owns all policy and credentials. The supervisor and binary are trusted, pinned dependencies.

1. Worker sends `{type:ready,version,cgroup}` after verifying sandbox conditions and the pinned OpenCode 2.6.7 flags. A probe receives `{type:probe}` and exits. Any live task needs a true quota proof, even on a previously pinned image.
2. Host sends `{type:run,files,model,config,prompt,fixture}` only after the proof. Only the immutable demonstration admits a false cgroup result. Application-level input is `kryzz.exchange/v2` with task, selected source map, relevant advice and notes. The CLI gets a fresh configuration, approved prompt and selected source files. No grader or acceptance tests enter the session.
3. The CLI requests streamed chat completions at a loopback-only address inside the container. Worker sends `{type:request,request}`. The host reconstructs the allowed task and tool history, filters schemas and drops CLI environment prose. One isolated HTTPS request per authorized turn goes to the exact selected model. The host accepts one matching choice with usage, a single allowed tool call or a stop response. No tool is offered on the last turn. Invalid tools, finish reasons, model substitutions or usage abort. Host sends `{type:response,sse}` containing validated chat completion chunks and a final DONE marker. Neither the API key nor arbitrary provider text is returned to the CLI.
4. CLI observations arrive as `{type:event,event,session,message}` with event in step_start, tool_use, step_finish or text. Tool events carry call ID, tool name and status. Finish events carry reason. Validate a single session, consistent step IDs and exact agreement between the tool calls, observations and stop. Reject missing or extra events.
5. Worker returns `{type:result,files}` with an exact file inventory. The host derives sorted `{ticket,changes:[{path,content}]}`, validates scope and text, then runs the independent grader. Abort on nonzero worker exit or a mismatched inventory. Persist hashes, route, tool count, elapsed time and usage. The fake two-turn vector replaces one file. Each rejected-call tuple must fail before reaching OpenCode. The six-turn workshop integration is separate.

## Parallel protocol

The search worker gets only `{kind,request}`. Map web to `POST https://api.parallel.ai/v1/search` and images to `POST https://api.parallel.ai/v1/images/search`. Use JSON and the selected `x-api-key` header. The portable vector gives the exact body, synthetic API response and expected accepted rows for each route. Always place `max_results` and optional `source_policy` inside `advanced_settings`. The optional web-only `include_image_url` and web `max_chars_total` stay at the top level.

A live receipt uses `schema=kryzz.research/v1`, `kind`, `endpoint`, `mode`, `request_sha256`, `source_policy`, `calls=1`, `cost_usd=null`, `notice`, `results` and integer `omitted`. A preview instead returns endpoint, request and zero calls. Only approved fields survive revalidation. A web preview link is distinct from an image reference. Do not download links or pass them to a vision endpoint. See [scope and limits](PARALLEL.md). The command does not open project state.
