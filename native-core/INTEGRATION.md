# Native helper contract · 0.4.0

This document defines the standalone Rust process boundary. `contracts/CONTRACTS.md` and its two JSON vectors preserve the upstream portable v0.4 reference. Those documents also describe the original Python host, persistent cycle polling and a supervisor bootstrap. This helper implements the wire operations in Rust. It streams one cycle directly to its parent, installs a compiled worker inside the image and leaves application storage, nonfixture grading and approval with the caller.

## Invocation and trust

Use a verified executable by absolute path, argument array and fresh environment. Never evaluate strings as commands. Pass only the selected account variable when the operator explicitly approves a paid operation. Treat input, file paths, model metadata, links and final output as sensitive. Keep network and credentials out of the worker. Use a disposable development host with a trusted local Docker installation and independently checked engine, worker, OpenCode, base and grader bytes.

| Arguments after `kryzz-native-engine` | Stdin | Output |
| --- | --- | --- |
| `--version` or `--help` | None | Plain text |
| `catalog` | None | `kryzz.native-catalog/v1`, three direct model services and two research routes |
| `replay [--events]` | None | `kryzz.native-result/v1` with `simulated_protocol` |
| `probe --image ID --worker-sha256 HEX` | None | `kryzz.native-probe/v1` with image, worker, CLI, CLI SHA-256 and `live_supported` |
| `demo --image ID --worker-sha256 HEX --grader ID [--events]` | None | `kryzz.native-result/v1` with `offline_fixture` and independent `grade` |
| `run` with every routing, limit and approval flag below | One approved exchange | `kryzz.native-result/v1` with `requires_independent_check` and null `grade` |
| `research web\|images --dry-run` | One public query | `endpoint`, normalized `request` and `calls=0` |
| `research web\|images --allow-live --allow-spend --allow-search --max-search-calls 1` | One public query | `kryzz.research/v1` |

An ID is a local image ID `sha256:` followed by 64 lowercase hex digits. HEX is the raw lowercase SHA-256 of the Linux worker. No tags, remote Docker contexts, environment-selected images, flags from input, or default operations are accepted. `--events` is optional only on replay, demo and run. Duplicate or unknown options fail. Use `--name value` as two arguments.

Write one UTF-8 JSON value, close stdin, and drain stdout and stderr concurrently. A leading UTF-8 BOM on stdin is tolerated. Reject duplicate JSON keys, nonfinite numbers and malformed frames. Input caps are 1,200,000 bytes for a run and 8,192 for research. The stdin deadline is at most 20 seconds inside the operation deadline. Each stdout JSON line is bounded at 1,600,000 bytes including LF. A normal operation emits one terminal object. Streaming prepends incremental events. Parse only complete lines and require the matching terminal object and exit status.

| Exit | Handling |
| --- | --- |
| 0 | Operation finished. Check kind, fixture, grade and scope before display or storage. |
| 1 | Workshop verdict failed. Keep the failure visible. |
| 2 | Blocked or invalid. Normally `{"schema":"kryzz.error/v1","error":"code","feed":null}` or an error with a partial feed. |
| 130 | Cooperative cancellation. Discard pending candidates. |

No output, malformed output, a broken pipe, inconsistent IDs, signals or other exits are failures. Never retry or switch accounts on an error.

## Native build

The following **potentially billable** argument vector requires per-run approval. Replace uppercase placeholders with independently selected values. Do not include angle brackets. Add `--share-references` only after reviewing a receipt.

```json
["run","--image","ID","--worker-sha256","HEX","--provider","deepseek",
 "--model","EXACT_MODEL","--seconds","85","--tokens","48000","--output","4096",
 "--steps","6","--max-calls","6","--allow-native","--allow-live","--allow-spend","--events"]
```

Feed the public `kryzz.exchange/v2` export from the project owner. Keep its immutable source, job ticket, original scope, hidden checks, budgets and expected hashes on the parent side. Provide no project paths on the command line. The following is a structural example. Replace `TICKET` with the real issued ticket.

```json
{
  "schema":"kryzz.exchange/v2",
  "ticket":"TICKET",
  "task":{"goal":"Show the first item by default.","steps":["Initialize count to one."],
          "tags":["index"],"editable":["view.js"]},
  "source":{"view.js":"export const count = 0;\n"},
  "advice":[],
  "project_notes":[]
}
```

- A ticket matches `^job-[a-f0-9]{10}$`. The task needs a goal up to 4,096 bytes, 1–24 steps, 1–16 tags and 1–12 distinct editable names in the selection. Only `instructions`, `profile` and `reply_format` are tolerated as extra top-level metadata. They give no authority and are excluded from the model prompt.
- Supply 1–32 selected relative paths and UTF-8 text, each ending in LF without CR, up to 48 KiB apiece and 192 KiB total. Supported suffixes are `.js`, `.mjs`, `.json`, `.html` and `.css`. No path aliases, collisions, parent traversal, hidden files, control files, tests, credentials or dependency inputs. Use empty arrays for absent notes or skills. An already selected public skill is exactly `key`, positive integer `version`, `body` up to 700 bytes and `tags` including a task tag. Advice is bounded to 1,800 ASCII-serialized bytes. Provide at most six prose notes of 240 bytes each.
- Redaction checks can miss secrets or reject legitimate code. Only supply reviewed, shareable data. Keep private examples, credentials, hidden cases, repositories and evaluator policy outside the exchange. A selected file may reach the chosen model through a read, edit or other tool result.
- `--seconds` is 1–90, `--steps` is 2–8, `--max-calls` must equal steps, `--output` is 1–8,192 per turn and `--tokens` is at least output and at most 100,000 across input and output. Each turn reserves the ASCII request byte length plus 256 and 64 per message before allocating output. The builder prompt is limited to 32 KiB and the reconstructed context to 128 KiB. A reserve is an estimate. The broker validates exact positive reported usage after each response. A blocked response or interruption can still incur a charge. Set provider-side spend limits as well.
- The parent must budget across invocations. Each live request consumes one attempt before dispatch. No requests are sent by replay, probe or demo. No automatic fallback is defined.

| Native provider ID | Host environment | Fixed HTTPS POST target |
| --- | --- | --- |
| `deepseek` | `DEEPSEEK_API_KEY` | `https://api.deepseek.com/chat/completions` |
| `openai` | `OPENAI_API_KEY` | `https://api.openai.com/v1/chat/completions` |
| `groq` | `GROQ_API_KEY` | `https://api.groq.com/openai/v1/chat/completions` |

Direct API billing only. This helper does not use an OpenCode account, Codex subscription, Alibaba plan, generic URL, local API, automatic router or additional v0.3 service. Use the separate existing structured or manual workflows for other routes. An exact model must support the compatible single-choice tool protocol, report the identical ID and supply usage. An alias resolved to another ID will be rejected after the request. DeepSeek uses `max_tokens` with thinking disabled. The other two routes use `max_completion_tokens`. HTTPS uses a fresh TLS client, no proxy, no redirects, a 32 KiB response header limit and at most 512 KiB of response data for a model. The model receives rebuilt chat messages and restricted schemas. Unapproved CLI metadata is discarded.

## Session isolation

The host launches the fixed Docker client at `/usr/bin/docker` or `/usr/local/bin/docker` with a fresh configuration directory and the local Unix socket. A Windows build selects the standard Docker Desktop executable under Program Files and its local named pipe. The worker requires Linux containers. Only Linux was tested. Use a dedicated, trusted daemon. A compromised daemon, image or upstream binary is outside the trust model.

- No host source mounts, socket passthrough, project on disk, evaluator, API key or external network in the builder. The image must pass inspection. A read-only root, non-root UID and GID 65534, no capabilities, no new privileges, active seccomp, no IPC, local loopback only, fresh noexec tmpfs and explicit rlimits are mandatory. Docker receives 1 GiB memory with swap combined at 1 GiB, two CPUs and 150 PIDs. The worker checks cgroup v2 memory, CPU and PID ceilings on every invocation. Missing proof blocks real input before the run frame or model request. Only the immutable workshop can continue without this proof.
- The worker checks CPU time 45 seconds, 150 processes, 1,024 descriptors, 32 MiB file size and zero core size. An independent 100-second alarm bounds the session. The host requires the expected worker SHA-256, OpenCode 2.6.7 and supported flags. It records the CLI hash. Confirm the CLI digest against your verified copy during provisioning, then pin the whole image. The reported digest relies on a trusted image.
- The compiled worker sends `ready` with `version`, `cgroup`, `worker` and `cli_sha256`. No interpreter is bootstrapped. The host sends `probe` or `run`. Subsequent `request`, `response`, `event` and `result` frames follow [the portable sequence](contracts/CONTRACTS.md). There are at most 72 inbound records. Only the Rust host talks to the selected external service. A loopback bridge inside the worker accepts local chat completion requests and returns SSE chunks constructed from validated responses over Docker stdio.
- OpenCode runs `run --standalone --model kryzzroute/MODEL --agent kryzz --format json --title "Kryzz workspace"`. The host permits exactly one approved call per nonterminal turn. It offers no tools on the final allowed turn. Only `read` of selected files, `edit` and `write` of existing editable files, literal `pwd` and `wc -l SELECTED_PATH` are available. No arbitrary shell, web tool, MCP, plugin, subagent or model-chosen endpoint. The worker checks the final inventory, link count, file types, configuration and size. The host checks every changed file. No additions, removals, renames or production writes.

## Desktop events and review

With `--events`, each complete incremental line is a `kryzz.events/v1` envelope with one new event and its cumulative cursor. Pin `cycle` on first receipt. Require `seq=previous_cursor+1`, deduplicate by `(cycle, seq)` and reconcile with the complete final `feed`. The feed is in memory. If the caller persists it, store only reviewed metadata in project scope. Event targets can include selected filenames. Never log a full candidate, a provider response or raw stdin.

Use `stage` for progress and `request`, `response` and `tool` grouped by `turn`. A tool observation may arrive after a later request. Show `attempts/call_cap` and `step_cap` separately. One build agent runs. `parent_id` stays null. Critic and reviewer route slots are reserved for parent actions. They do not signal execution. Only the built-in workshop reports `checking` and `verdict` here. `complete` means processing ended. No stage or event grants approval.

The final `kryzz.native-result/v1` includes `kind`, `status`, `feed`, `proof`, `reply`, `diff`, `diff_sha256`, `grade` and `approved=false`. `proof` includes the selected route, service, fixture flag, step count, tool count and errors, usage, elapsed milliseconds, hashes and per-turn receipts. `cost_usd=null` means unavailable. Fixture usage is simulated. A successful real run supplies the exchange and output hashes, pinned runtime identities and selected endpoint. The exact diff digest uses raw UTF-8 bytes including trailing LF. Object digests use the reference's compact, sorted, ASCII-escaped JSON encoding. Hash the original approved packet including any allowed metadata.

For a real run require `kind=run`, `status=requires_independent_check`, `proof.fixture=false`, `approved=false`, `grade=null` and the original ticket. Verify all hashes and role limits. Hand **only** `reply`, shaped as `{"ticket":"TICKET","changes":[{"path":"view.js","content":"..."}]}`, to the separate trusted application checker. Re-derive the delta from the frozen source, review its scope and run immutable tests outside the builder. Require regression checks and explicit approval before any export or learning. The synthetic replies from replay and demo are never project submissions. The helper creates no persistent cycle record.

Cancel on Linux with SIGINT or SIGTERM addressed to the host. The signal handler sets a stop flag. Blocking worker reads and HTTPS waits poll that flag at most every 40 ms. The host stops the child and requests force-removal by its own random container name, allowing up to six seconds for that cleanup command. Drain stdout during shutdown. If cancellation wins, expect a blocked feed when available, exit 130 and no reply. A very late cancellation can race completion. The parent should suppress any result after a local stop. A forced OS kill or daemon crash can prevent cleanup. Inspect that isolated daemon before reuse. Never silently resume, rerun or assume an in-flight request was free.

## Parallel research

Read `examples/web.json` and `examples/images.json` for exact stdin. `research` takes the kind in argv and the raw request object over stdin. It does not open a project or run OpenCode. Use `--dry-run` before considering the four consent arguments above. A separately authorized request sends a single POST with `x-api-key` from `PARALLEL_API_KEY` to `https://api.parallel.ai/v1/search` or `https://api.parallel.ai/v1/images/search`. Limit the parent to the approved total across processes. HTTP timeout is 15 seconds inside a 16-second worker cap and a 20-second operation deadline. Maximum response size is 256 KiB. There is no URL fetch or extract operation.

- Supply a public, goal-style `objective` of 3–25 words up to 180 ASCII bytes and 1–3 `search_queries` of 2–6 keywords up to 80 bytes each. Use a verb such as Find, Compare or Identify. Do not paste a private prompt or project data. Both routes accept `fast` and `advanced`. Web also accepts `basic` and `turbo`. Default mode is `fast`.
- `advanced_settings.max_results` is 1–8, default 4. Place `source_policy` beside it with `include_domains` and/or `exclude_domains`, each up to eight lowercase public hostnames. Includes apply to source pages. Exclusions apply to pages and image hosts, including subdomains. No URLs, wildcard names, IP addresses, fragments, query strings or ports. Only web accepts top-level `include_image_url` or `max_chars_total`. The character cap is at most the smaller of 6,000 or 1,000 times the result limit.
- The receipt preserves the endpoint, query digest, mode, policy, one call, unknown cost, notice, retained rows and omission count. Web rows contain `url`, optional title, up to two 360-character excerpts and optional `web_preview_url`. Image rows contain `image_url` and `source_page_url` plus title and dimensions when supplied. Image links are untrusted visual references. Check rights and attribution independently. No image is fetched, shipped, interpreted or passed to a vision endpoint.
- For reviewed sharing only, append `--share-references` to the native run and send exactly `{"packet":EXCHANGE,"references":RECEIPT}`, substituting actual JSON objects. Remove unwanted results first. Revalidation accepts 1–8 rows with at most 12,000 ASCII-serialized bytes. The builder receives filtered plain text and links. Web preview URLs are dropped. This adds zero search calls. A receipt is editable and does not authenticate sources. Prompt-injection filtering is heuristic.

## Protocol references

- OpenCode [commands](https://opencode.ai/docs/cli/commands/), [agents](https://opencode.ai/docs/agents/), [permissions](https://opencode.ai/docs/permissions/) and [policies](https://opencode.ai/docs/policies/)
- [DeepSeek tools](https://api-docs.deepseek.com/guides/tool_calls/), [OpenAI function calling](https://developers.openai.com/api/docs/guides/function-calling) and [Groq tools](https://console.groq.com/docs/tool-use/overview)
- Parallel [quickstart](https://docs.parallel.ai/search/search-quickstart), [web search](https://docs.parallel.ai/api-reference/search/web), [image search](https://docs.parallel.ai/api-reference/search/image-search) and [source policy](https://docs.parallel.ai/resources/source-policy)
