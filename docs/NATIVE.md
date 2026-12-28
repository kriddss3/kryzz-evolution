# OpenCode native builder · 0.4

This is a bounded adapter for the official Linux OpenCode **2.6.7** executable. OpenCode runs its own session, keeps a multi-turn conversation and can read and change files in a disposable copy. Kryzz chooses the scope, brokers each turn, verifies the result outside that session and records a proposed lesson. The two projects are independent. No upstream program, image, account or model is bundled.

| Builder selection | Behavior | Network authority |
| --- | --- | --- |
| `native` | Containerized OpenCode with selected file tools, two to eight turns | One explicit DeepSeek, OpenAI or Groq API model via the host broker |
| `opencode` | Existing single structured answer with tools disabled | See [provider guide](PROVIDERS.md) |
| Service ID, `codex` or `claude` | Existing structured answer through the named route | Separate per-cycle permission |
| `manual` | Operator exchanges a task and full replacements | No automatic calls |
| `app native-demo` | Real CLI and tools with fixed handwritten responses | No model, search or account |

## Prepare two trusted local images

Use a disposable development host with a trusted **local** Docker Engine in Linux container mode. Keep production access, credentials and sensitive source out of the images. The grading image needs Node 24 and prlimit as in [the app guide](APPS.md). The independent engine image needs Linux, Python 3.13 at `/usr/bin/python3.13`, dash or equivalent at `/bin/sh`, `wc` on the standard system path, and the official single-file Linux executable at `/usr/local/bin/opencode`. Use the correct architecture, validate provenance and checksums separately and inspect image contents. It must have no preloaded profiles, credentials, entrypoint, health checks, volumes, plugins, startup hooks or extra environment settings. A runtime pin establishes byte identity, not publisher authenticity.

One **illustrative** image recipe is [Dockerfile.native](../tools/Dockerfile.native). Start in a new empty folder. Copy just that file and the independently verified Linux executable named `opencode` into it. Preload a reviewed, digest-pinned `python:3.13-slim-trixie` base with the standard Python layout, coreutils and a free `/usr/bin/python3.13` path. From that folder in PowerShell run the following commands. The release test used a locally assembled minimal image with the required paths. This alternative recipe and stock tags have not been tested.

```powershell
$base = Read-Host "Trusted local base name including its sha256 digest"
docker build --pull=false --network=none --build-arg "BASE=$base" -f Dockerfile.native -t kryzz-native:local .
```

Never give Docker a project or credentials folder as build context. The installer does not build or pull images. Return to the extracted source root. All following examples use the installed `kryzz` command. With source only, substitute `py -3 -m kryzz` on Windows or `python3 -m kryzz` on Linux. Use new names for each rehearsal.

## First run without a model

```powershell
kryzz -p rehearsal04 app runtime --image node:24-bookworm
kryzz -p rehearsal04 app native-runtime --image kryzz-native:local
kryzz -p rehearsal04 app native-demo workshop --out rehearsal04
kryzz -p rehearsal04 app panel
kryzz -p rehearsal04 --json app events --after 0
Get-Content rehearsal04/session/review/candidate.diff -Encoding UTF8
Get-Content rehearsal04/session/review/report.json -Encoding UTF8
```

The fixture accepts only the original workshop, its file contents and the supplied answers under a fixed hash. It uses six OpenCode turns, runs `wc -l count.js`, reads and edits the count module, writes the formatter and page, then stops. The independent Docker evaluator should pass eight checks. The three-file diff and a pending lesson are ready for inspection. Usage in this fixture is synthetic. No model has solved the task. The untouched originals stay in the workshop.

If the engine probe reports **offline fixture only**, this host did not prove the memory, CPU and process ceilings for a live tool session. The pinned workshop still requires all other isolation proofs and per-process limits. Use manual exchange or the [offline Python exercise](../README.md) where the prerequisites are missing. Do not relax the worker checks.

## Select a real project and builder

Start a fresh project. Prepare a work manifest with the owner-selected checks and source as in [APPS.md](APPS.md). The example below freezes the workshop to show the command sequence. Substitute your own manifest, path and approved model before authorizing a real task. Never include confidential data, account configuration, tests or evaluator files.

```powershell
kryzz -p studio04 app runtime --image node:24-bookworm
kryzz -p studio04 app native-runtime --image kryzz-native:local
kryzz -p studio04 app plan workshop/owner.json workshop/source --out plan04
kryzz providers --via native
$model = Read-Host "Exact tool-capable DeepSeek API model ID"
kryzz -p studio04 app route build native "deepseek/$model" --seconds 85 --tokens 48000 --output 4096
kryzz -p studio04 app route critic rules
kryzz -p studio04 app route reviewer rules
kryzz -p studio04 app routes
```

These steps make no model requests. The official [DeepSeek](https://api-docs.deepseek.com/guides/tool_calls/), [OpenAI](https://developers.openai.com/api/docs/guides/function-calling) and [Groq](https://console.groq.com/docs/tool-use/overview) chat tool protocols are supported through the fixed origins in [the matrix](PROVIDER_MATRIX.md). Use `deepseek/MODEL`, `openai/MODEL` or `groq/MODEL` and the respective direct API variable `DEEPSEEK_API_KEY`, `OPENAI_API_KEY` or `GROQ_API_KEY` set by your environment manager. Select a tool-capable exact model ID. Aliases, thinking modes and multiple simultaneous tool calls can be rejected. DeepSeek thinking is explicitly disabled for this path. Native sessions have no access to subscription login state. The Alibaba Token Plan stays interactive only.

**The following command authorizes a paid run.** Only proceed after inspecting the selected source, notes, guidance, service terms and account spending limits. Any allowed file can reach that model through a tool. No automatic retries or service fallback are implemented by Kryzz.

```powershell
kryzz -p studio04 app cycle plan04 --out round04 --allow-native --allow-live --allow-spend --steps 6 --max-calls 6
```

The final turn is reserved for a stop response. A separately selected live critic or reviewer adds one invocation each to the required call allowance. With both, reserve eight calls in this example. Each advisory role has its own model and limits. No model decides acceptance. A research receipt may be attached only with both `--references FILE.json` and `--share-references`. See [Parallel](PARALLEL.md).

Monitor from another terminal with `kryzz -p studio04 app panel --watch 60` or poll `kryzz -p studio04 --json app events`. Use `kryzz -p studio04 stop` to request a stop, then inspect the project before `resume`. An in-flight request can still incur a charge. Exit code 1 means the task failed checks. Code 2 indicates a block. Use a fresh output directory to try a separate authorized run.

```powershell
Get-Content round04/review/candidate.diff -Encoding UTF8
Get-Content round04/review/report.json -Encoding UTF8
```

Only after a passing result and your own review, export a new directory using `kryzz -p studio04 app approve plan04 round04/review --out accepted04`. Use the returned run ID in `kryzz -p studio04 app rollback plan04 RUN --out restored04` to export the earlier selection. Approval rechecks the plan, bytes and receipt. A pending lesson still needs matched validation and holdout wins, protection against regressions and separate human promotion. Read [the gates](APPS.md). An approved lesson is retrieved when a later task in the same project matches its tags.

## Security boundary and limitations

- Each session uses a pinned image ID, no bind mounts, no Docker socket, no published ports, no external network interfaces, read-only root, no capabilities, seccomp, no new privileges and UID/GID 65534. Two noexec temporary filesystems hold the CLI home and workspace. Supervisor, CLI and files disappear with the container. The host transfers selected bytes over stdio. The fixed loopback server streams validated tool calls. A separate isolated host process gets only the selected API variable and posts to one fixed HTTPS origin. Treat the host, local Docker daemon, OS, chosen images and binaries as trusted.
- Live runs must prove cgroup v2 ceilings of at most 1 GiB memory, two CPUs and 150 processes. Each process gets CPU, process, descriptor, file and core limits. The role timeout is at most 90 seconds. The supervisor also has a 100-second shutdown alarm. A retained pin is checked again at launch, before any source or generation. No fallback to host execution.
- The agent can read selected files, edit or rewrite existing editable files, and run only `pwd` or `wc -l PATH` for one selected file. No arbitrary shell, package installation, new files, deletes, external directories, MCP, subagents, automatic searches or plugin access. The host validates every call and reconstructs it from allowed fields. The worker checks paths, file types, link counts and final inventory. Local config and hidden evaluator checks are excluded.
- Native context is bounded to a 32 KiB task and a 128 KiB serialized model request. OpenCode handles the local conversation. The host rebuilds only the task and verified tool chain, omitting environment text. Unexpected context rewrites, compaction, extra messages or changed CLI formats can stop a session. This first version deliberately supports small snapshots. It has no unbounded continuation.
- Each turn reserves a conservative input allowance from UTF-8 bytes and applies the remaining output cap. Returned token usage is mandatory and checked again. Provider tokenization, internal charges and failed requests can differ from estimates. A local budget cannot guarantee a final bill. The host tracks reported cost separately, retaining unknown costs as null.
- Project state, generated source, review files and receipts are local sensitive artifacts. Heuristic secret filters can miss data. Never point the system at production, unsafe images or private material without authorization. The CLI never commits or publishes.

Engine references include [commands](https://opencode.ai/docs/cli/commands/), [agents](https://opencode.ai/docs/agents/), [permissions](https://opencode.ai/docs/permissions/) and [policies](https://opencode.ai/docs/policies/). See [portable contracts](CONTRACTS.md) for event fields and executable examples.
