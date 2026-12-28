# OpenCode and role routing

**Recommended engine: the official OpenCode v2 CLI, with a model you choose.** Kryzz Evolution is independent and unaffiliated with OpenCode. The CLI is a separate prerequisite for this route. No upstream source or provider binaries are bundled. Offline examples and manual exchange work without a model.

## First run with a local model

Use a trusted machine without production access. Follow [OpenCode's CLI guide](https://opencode.ai/docs/cli/) to install the native v2 executable on PATH, outside the application and source folders. On Windows use an actual `opencode.exe`. Check `opencode --version` and `opencode run --help`. Version 2.6.7 printed `opencode v2.6.7` in the integration probe. Kryzz rejects major version 1, prerelease version strings and missing flags. Confirm the exact model is already served by a **local-only**, non-forwarding OpenAI-compatible endpoint with streaming usage. The loopback port defaults to 11434. No model is pulled or started for you.

These commands configure a route without contacting any provider. Replace the example model with one your local service actually exposes. Prepare the Docker image as described in [the app guide](APPS.md).

```powershell
py -3 -m kryzz -p ceramics app runtime --image node:24-bookworm
py -3 -m kryzz -p ceramics app plan workshop/owner.json workshop/source --out kiln
py -3 -m kryzz -p ceramics app route build opencode local/qwen3-coder --seconds 75 --tokens 24000 --output 4096
py -3 -m kryzz -p ceramics app route critic rules
py -3 -m kryzz -p ceramics app route reviewer rules
py -3 -m kryzz -p ceramics app routes
```

If you intend to invoke the selected local CLI and endpoint, run one cycle. The first command is the **only** generation command in this example. For an offline-only test use `app demo` in a fresh project instead.

```powershell
py -3 -m kryzz -p ceramics app cycle kiln --out round1 --allow-live --max-calls 1
py -3 -m kryzz -p ceramics app panel
Get-Content round1/review/candidate.diff -Encoding UTF8
Get-Content round1/review/report.json -Encoding UTF8
```

The builder gets the public task, selected files, approved matching skills and allowed notes in a JSON prompt. It returns a ticket and complete text replacements. The importer validates paths, scope, sizes, content and secrets. The owner then grades the proposed copy in Docker. The critic sees public goal, tags, changed filenames and coarse measured signals. The optional reviewer sees this same limited evidence and the critic's observation. Neither gets answer keys or tools. The reviewer can propose a lesson. Only the deterministic comparison and explicit human approval can activate it.

Use `app inspect CYCLE_ID` to see the exact route for each role, costs where available, timings, budgets and input/output digests. Manual model usage stays unknown. A blocked critique never overwrites an already verified result. To approve only a reviewed passing copy, use `app approve kiln round1/review --out accepted`. Use `app inspect LESSON_ID` to read the proposed diff and `app reject LESSON_ID` to decline it. [The paired gate](APPS.md) requires two independent projects before promotion.

## Mix routes

In the shell, type `setup` to select a role, provider and explicit model. Use `routes` to inspect the saved settings and `view` to refresh. Use `?` for the command palette. For precise budgets, use `app route`. Selection persists, and authorization expires at the end of each command.

```powershell
$critic = Read-Host "Exact model available on the existing Codex plan"
$review = Read-Host "Exact Claude model billed by the chosen API account"
py -3 -m kryzz -p ceramics app route critic codex $critic --seconds 45 --tokens 6000 --output 512
py -3 -m kryzz -p ceramics app route reviewer claude $review --seconds 30 --tokens 3000 --output 384
py -3 -m kryzz -p ceramics app routes
```

A mixed cycle with three automatic roles requires `app cycle kiln --out round2 --allow-live --allow-spend --max-calls 3`. **This can consume subscription allowance and API funds.** Run it only after checking the receiving accounts, selected models, service controls and source-sharing permission. Use a second terminal with `app panel --watch 60` to observe saved stage changes. The gate never delegates scoring to a provider. No missing route silently switches to another provider.

| Route name | Contract and prior setup |
|---|---|
| `opencode` | First choice for build. Also usable for critic and reviewer. Select `local/MODEL` with optional `--port`, or `orcarouter/VENDOR/MODEL` with the dedicated OrcaRouter environment variable. The latter incurs provider charges and requires both flags. |
| `codex` | Official signed-in ChatGPT CLI with explicit model, ephemeral read-only JSON mode and shell disabled. See [Codex setup](CODEX.md). This route does not reuse a gateway key or sign in. |
| `claude` | Official Claude Code print mode. Requires the native CLI and a separately managed `ANTHROPIC_API_KEY` environment variable. This is an API-billed option. The adapter uses bare mode, no built-in tools, strict MCP selection, dontAsk, one turn, no session persistence, JSON output and a USD 1 client-side estimate ceiling. See [Claude Code CLI flags](https://code.claude.com/docs/en/cli-reference). Exact structured content is checked locally. Use a clean unmanaged account without additional services. |
| `orcarouter` | Direct HTTPS chat completions at `https://api.orcarouter.ai/v1`, with `ORCAROUTER_API_KEY` and an explicit provider-qualified model. [OrcaRouter quick start](https://docs.orcarouter.ai/getting-started/quickstart). |
| `openrouter` | Direct HTTPS at `https://openrouter.ai/api/v1` with `OPENROUTER_API_KEY`. The request disables provider failover and requires parameter support. [Authentication](https://openrouter.ai/docs/quickstart) and [routing controls](https://openrouter.ai/docs/guides/routing/provider-selection). |
| `local` | Direct uncredentialed HTTP chat completions only on IPv4 loopback. Use an explicit model, optional `--port` and a trusted local service such as [Ollama](https://docs.ollama.com/api/openai-compatibility). Do not use an account-backed proxy or a cloud model alias. |
| `manual` | Human-operated build. Transfer just the inspected question. Native tools without a dedicated adapter, including Gemini, may be used independently. There is no automated Gemini integration in this release. |
| `alibaba` | Interactive human handoff only. The [Token Plan usage policy](https://www.alibabacloud.com/help/en/model-studio/token-plan-permissions-and-usage) rules out scripted and noninteractive API use. Use a supported coding tool and [documented base URL](https://www.alibabacloud.com/help/en/model-studio/base-url). |
| `rules` | Offline critic or reviewer. Uses only fixed templates linked to actual check categories. |

For direct gateways, Kryzz sends one non-streaming POST to the fixed `/chat/completions` path under the selected base, without redirects, custom hostnames, tool definitions or fallback. It requires JSON-object mode, reported usage, a single stopped answer and the exact model label. An alias rewritten by the provider can result in a refusal **after** a billed response. Only the selected key is inherited by the corresponding worker. Never put a key in your command, model name, files or notes. No Kryzz command reads a saved account token from disk.

## OpenCode restrictions

The adapter uses [run, standalone, model, agent and JSON format](https://opencode.ai/docs/cli/commands/), a fixed title and stdin. It creates an isolated temporary home and a dedicated [primary agent with one step](https://opencode.ai/docs/agents/). A [custom OpenAI-compatible provider](https://opencode.ai/docs/providers/) is fixed to loopback or OrcaRouter. It denies every other provider. The [V2 permissions](https://opencode.ai/docs/permissions/) deny all actions globally and on the agent, explicitly including external directories, shell, subagents, reads, edits, network tools and MCP resource operations. [Hard policies](https://opencode.ai/docs/policies/) deny tool use, MCP, skills, plugins, web search and connection setup. Unsupported event sequences, tool events, multiple steps, missing usage and denied output fail closed.

Use the official trusted executable and a clean account with no inherited managed policies or extensions. The program rejects discovered ancestor configuration and known system configuration folders. It cannot attest every OS management setting. The CLI itself can perform ordinary startup and provider discovery traffic. A disposable directory and CLI permissions alone cannot contain a compromised client. **Only the separate Docker checker executes generated JavaScript.** For strictly offline use, stay with manual import or the included demos. The isolated real-binary test ran the CLI in a container without external networking against one synthetic loopback streaming response. Its simulated usage and patch are not live model evidence.

## Manual and interactive plans

Use `app route build manual` or `app route build alibaba MODEL`. The Alibaba preset defaults to the Singapore Token Plan endpoint. It also recognizes the separately documented legacy Coding Plan endpoint through `--endpoint https://coding-intl.dashscope.aliyuncs.com/v1`. Choose the endpoint and model your plan actually lists. No request or credential is supplied by Kryzz.

```powershell
py -3 -m kryzz -p ceramics app route build manual
py -3 -m kryzz -p ceramics app route critic rules
py -3 -m kryzz -p ceramics app route reviewer rules
py -3 -m kryzz -p ceramics app handoff kiln --out exchange
py -3 -m kryzz -p ceramics app cycle kiln --answer answer.json --out round3 --max-calls 0
```

Before the last line, inspect `exchange/operator.json` locally. Copy only `exchange/request.json` to a fresh approved session of native OpenCode or another supported interactive client. Use a disposable project with no tools or access to the source tree. Save the returned ticket and changes as `answer.json`. A manual run can instead use the simpler `app request` and `app check` pair, independent of role settings.

## Limits

Each selected automatic role gets one generation invocation, 1–90 seconds, up to 8,192 output tokens and 100,000 combined tokens. Requests are limited to 64 KiB. Gateway and non-Codex CLI responses are capped at 512 KiB. The Codex event cap for app changes is 1.4 MB. The reported token gate is checked after the invocation. The direct HTTP adapter also requests the chosen output limit. Internal client retries, model routing inside a service, retention and billing remain external. Some clients estimate token counts. A token, timeout or client-side cost limit cannot guarantee an exact bill. Stop with Ctrl+C or a project `stop` command. A later request always needs new authorization.
