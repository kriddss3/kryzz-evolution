# Provider support

The 41-entry directory describes the public v0.4 routes. Read `project_build` on each `providers --role build` or `app providers --role build` row to decide what the current project workflow can use. The `via` and `roles` arrays record configuration compatibility only. Selecting a preset sends nothing and reads no account.

| `project_build` | Available action |
|---|---|
| `direct_api` | OpenRouter, DeepSeek and OpenAI Chat Completions with explicit model, packet, call and spending approval. |
| `manual` | Manual reply or interactive Alibaba handoff. The default manual builder also offers `project prompt --opencode`. |
| `codex_interactive` | [Official Codex CLI](CODEX.md), separate ChatGPT session and operator-supplied answer. Approve sharing, subscription usage and read-only controls each time. |
| `blocked_native` | Preferred native OpenCode tool loop requires a separate, verified sandbox and end-to-end integration. It remains disabled in this build. |
| `unavailable` | Stored preset only for this workflow. No automatic replacement or fallback. |

## Direct coding

Use the [project workflow](PROJECTS.md) to select a trusted owner and freeze the source first. Both advisory roles must be `rules`. Select **one** provider and a current exact model ID independently of the checkout or model output. No route accepts an arbitrary API base URL, port or model-supplied redirect.

| Builder | Compiled HTTPS destination | Credential variable | Required model syntax |
|---|---|---|---|
| `openrouter` | `https://openrouter.ai/api/v1/chat/completions` | `OPENROUTER_API_KEY` | Explicit `vendor/model`. A `:free` variant must also be echoed exactly. |
| `deepseek` | `https://api.deepseek.com/chat/completions` | `DEEPSEEK_API_KEY` | Exact JSON-capable chat model ID. |
| `openai` | `https://api.openai.com/v1/chat/completions` | `OPENAI_API_KEY` | Exact Chat Completions model ID, preferably a dated snapshot. |

Supply the key privately in the sending process environment using an approved secret manager. No key flag, key file, OS vault reader, subscription automation or generic compatible URL is supported. Never paste credentials into arguments, prompts, settings, skills, owner files or the checkout. Avoid exporting keys into a long-lived shell. The CLI does not need a key for preparation, review or grading. API billing is separate from browser or CLI subscriptions. Set an account-side spending limit first. A token limit is not a dollar ceiling.

### Wire contract for `kryzz.direct/v1`

This implementation supports a restricted, non-streaming subset of the linked vendor contracts. Local TLS integration tests use synthetic bodies. No external service, commercial model or current model availability was tested.

* [OpenRouter Chat Completions](https://openrouter.ai/docs/api/api-reference/chat/create-a-chat-completion) uses `max_completion_tokens`. [Provider selection](https://openrouter.ai/docs/guides/routing/provider-selection) sets `allow_fallbacks=false`, `require_parameters=true` and `data_collection=deny`. OpenRouter may still choose an upstream provider for the selected model. Review its privacy terms. The CLI does not select a second provider or alternate model.
* [DeepSeek Chat Completions](https://api-docs.deepseek.com/api/create-chat-completion/) uses `max_tokens` and `thinking.type=disabled`.
* [OpenAI Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) uses `max_completion_tokens` and `store=false`.
* Older GPT-3.x and GPT-4 families omit explicit reasoning controls. Other OpenAI and [OpenRouter](https://openrouter.ai/docs/guides/best-practices/reasoning-tokens) families must accept the corresponding reasoning effort of `none`. Unsupported parameters, differing model IDs, missing usage, tool activity, nonempty reasoning, truncated answers, duplicate keys, unexpected fields or multiple choices block the job. A service may bill even a rejected reply. There is no retry or parameter downgrade.
* Each request uses `stream=false`, `response_format.type=json_object`, no tools, a fixed system message and a user message containing the public `kryzz.exchange/v2` packet. The first compact JSON body is saved verbatim as `transport.json`. Two approved calls send the same public data again with the first validated answer and a fixed request to review it. The second answer replaces the first in full. A malformed first answer terminates the job.
* The transport uses rustls with WebPKI roots and the fixed HTTPS host, no inherited proxy, cookies, compression, redirects or connection reuse. It accepts HTTP 200 JSON only. Request limit 65,536 bytes per call. Response limit 524,288 bytes including at most 262,144 bytes of answer text. Error bodies, authorization headers and raw provider responses are discarded. Reviewable file replacements remain untrusted.
* Select one or two calls, 1–90 seconds over both calls, 1–8,192 output tokens per answer and 1–100,000 total reported tokens. The output ceiling must fit the total. The preflight reserve counts each serialized input byte plus 512 framing units and the output ceiling against the remaining token budget. Provider tokenization and billing are external. The CLI verifies reported usage before proceeding. A second turn that no longer fits is blocked. A completed proposal has `cost_usd=null` because charges are unknown.

## Offline role planning

```sh
kryzz providers --via native --role build
kryzz providers --new --via opencode
kryzz providers openrouter
kryzz -p studio app route build native deepseek/example
kryzz -p studio app route critic rules
kryzz -p studio app route reviewer rules
kryzz -p studio --json app routes
kryzz -p studio --json app engine-plan --steps 4 --max-calls 4
```

`native` denotes the separate OpenCode tool loop. Its catalog supports DeepSeek, OpenAI and Groq. `opencode` denotes a separate structured-answer preset. The planner counts 2–8 native steps plus one call per automatic advisor, or one call per ordinary automatic role. It marks direct builds with both rules advisors as `project_approval_required`. A Codex build with an exact supported model identifier and two rules roles reports `interactive_handoff_required`. Its estimate counts one user submission, while Kryzz dispatches zero calls. This is an estimate for the configured roles only. A directed project job defines its own one- or two-call allowance. All other automatic plans remain blocked. Manual and rules roles use zero automated calls.

Use `app route build manual` to explicitly restore the default. See the [route schema](../schemas/route.schema.json) and [companion conditions](ENGINE_CONTRACT.md).
