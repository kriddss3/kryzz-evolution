# Optional signed-in Codex

Kryzz defaults to offline execution. Live mode sends the selected function, task description, tags, project notes and retrieved advice to the official Codex CLI. It can consume your available usage. Check your plan, remaining allowance, data controls, credit settings and selected model first. A ChatGPT login alone cannot establish free capacity. If uncertain, stay offline or choose the manual exchange.

## Prerequisites

1. Use the [official CLI installation guide](https://developers.openai.com/codex/cli/). For Windows select the native standalone installation that places `codex.exe` on PATH. For macOS or Linux use the official binary or a trusted CLI installation on PATH. The adapter does not execute Windows batch wrappers. Use a trusted local account and official binary with no unrelated managed integrations.
2. In a new terminal, run `codex --version`, `codex login status` and `codex exec --help`. The session must already report `Logged in using ChatGPT`. If it does not, stop here. Authentication is external to Kryzz. [OpenAI's authentication guide](https://developers.openai.com/codex/auth/) explains account setup. Never give credentials to Kryzz.
3. Confirm the CLI supports read-only sandboxing, ephemeral sessions, ignoring user configuration, JSON events and an output schema. Use a dedicated, trusted account with an operational sandbox and no production access. Some managed environments restrict nested CLI sessions even when the login check succeeds.
4. Choose an explicit model id available within the existing allowance. Do not paste an API key or access token. The adapter does not switch to paid API credentials. Program arguments, provider configuration or model selection that the installed CLI does not support cause a blocked run.

## A single optional call

In PowerShell, register the sample and choose a model id using the prompt below. Run the last command only after checking your allowance. The command requests one answer.

```powershell
py -3 -m kryzz -p live-example task examples/limits.json
$model = Read-Host "Model ID available on my existing Codex plan"
py -3 -m kryzz -p live-example run examples/limits.json eligible --backend codex --allow-live --model $model --max-calls 1 --out proposal.diff
```

## Four paired tasks, validation only

Use a fresh project. This example deliberately makes the equality convention visible to both arms. A competent model can solve all four on its own. A tie is a valid result. This pilot cannot approve a skill or expose the final split.

```powershell
py -3 -m kryzz -p arcade-pilot task examples/pilot.json
$r = py -3 -m kryzz -p arcade-pilot --json run examples/pilot.json checkpoint | ConvertFrom-Json
$p = py -3 -m kryzz -p arcade-pilot --json review $r.id | ConvertFrom-Json
$p.diff
```

The first local attempt intentionally fails. The next step is optional and live. It allows **up to eight CLI invocations**, one per arm per task. If you require a strict provider-side cap on all requests, including any internal retries, do not run live mode. Kryzz cannot enforce such a cap inside another client.

```powershell
$model = Read-Host "Model ID available on my existing Codex plan"
py -3 -m kryzz -p arcade-pilot benchmark examples/pilot.json $p.id --backend codex --allow-live --model $model --max-calls 8 --seconds 600 --max-tokens 120000
py -3 -m kryzz -p arcade-pilot inspect $p.id
```

For an offline check of the pilot workflow, omit the live arguments and use `--backend repair`. Each proposal gets one pilot. A full `evolve` is a separate experiment and requires separate authorization for live usage. It needs two invocations per task across all splits, fourteen for this example at most. The live opt-in never persists between commands.

## Adapter behavior

Kryzz invokes local `codex login status` and `codex --version` without a shell, checks the login method, and requests a structured JSON answer through `codex exec` with stdin. The CLI receives a clean working directory with an output schema. It is configured for read-only access with approval set to never, ephemeral execution, ChatGPT authentication and the OpenAI provider. User configuration, web search, shell tools, hooks, apps and multi-agent work are disabled for generation. Output other than recognized message, reasoning and completion events fails the comparison. The CLI itself is a trusted dependency. Kryzz cannot sandbox a malicious replacement binary or control the provider's own retention.

Raw CLI JSONL, stderr, chat transcripts and authentication data are excluded from project state. Successful completions must include usage. Costs absent from the stream remain unknown. A failure closes the batch without promotion. A partially opened pilot remains marked incomplete. The host sees model usage after the CLI finishes each call, so a single call can exceed a reported-token budget. No automatic retry, sign-in, key fallback or purchase is performed by Kryzz.

The sample CLI executable in the tests is an offline protocol double. Its simulated token counts and responses are only assertions about the adapter. The application has no switch to present that test executable as a live session.
