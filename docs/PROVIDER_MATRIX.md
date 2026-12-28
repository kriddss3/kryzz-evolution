# Kryzz Evolution 0.4.0 · Provider matrix

**OpenCode v2 is the recommended engine.** The 31 new services below are selectable through OpenCode or directly for any of the three roles. They use each provider's documented Chat Completions API. No model is preselected. The service names link to primary documentation. Kryzz is independent of OpenCode and these services.

[Native mode](NATIVE.md) supports only DeepSeek, OpenAI and Groq for a multi-turn, tool-using builder. Use `kryzz providers --via native`. Other entries below describe the structured-output adapters. The [Parallel search service](PARALLEL.md) has its own authorization and is independent of model selection.

## Find a service without connecting

```powershell
py -3 -m kryzz providers deepseek
py -3 -m kryzz providers kimi
py -3 -m kryzz providers --new --role build --via opencode
py -3 -m kryzz --json providers --via api
```

In the shell use `providers ID`, or enter `setup` and type `?deepseek` at the provider prompt. For the OpenCode engine select `opencode` and then `ID/MODEL`. For direct use select `ID` and then `MODEL`. Include the full publisher or account path when required. Use an exact available text chat model. The catalog never reads your account or downloads a model list.

## New API services

All 31 rows use HTTPS with a Bearer API key. The variable column names the one environment variable that Kryzz accepts for that service. Set it in the launching process through a trusted secret manager. Keep values out of commands, project files, notes and shared screenshots. The base URL is fixed. The worker appends `/chat/completions` and sends a single POST. The limit column specifies the field used for your selected output ceiling.

| ID | Service and official contract | API base | Key variable | Limit field |
|---|---|---|---|---|
| `deepseek` | [DeepSeek](https://api-docs.deepseek.com/api/create-chat-completion) | `https://api.deepseek.com` | `DEEPSEEK_API_KEY` | `max_tokens` |
| `openai` | [OpenAI](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) | `https://api.openai.com/v1` | `OPENAI_API_KEY` | `max_completion_tokens` |
| `anthropic` | [Anthropic Claude](https://platform.claude.com/docs/en/cli-sdks-libraries/libraries/openai-sdk) | `https://api.anthropic.com/v1` | `ANTHROPIC_API_KEY` | `max_tokens` |
| `gemini` | [Google Gemini](https://ai.google.dev/gemini-api/docs/openai) | `https://generativelanguage.googleapis.com/v1beta/openai` | `GEMINI_API_KEY` | `max_tokens` |
| `xai` | [xAI Grok](https://docs.grok.com/developers/model-capabilities/legacy/chat-completions) | `https://api.grok.com/v1` | `XAI_API_KEY` | `max_completion_tokens` |
| `mistral` | [Mistral AI](https://docs.mistral.ai/api/endpoint/chat) | `https://api.mistral.ai/v1` | `MISTRAL_API_KEY` | `max_tokens` |
| `groq` | [Groq](https://console.groq.com/docs/openai) | `https://api.groq.com/openai/v1` | `GROQ_API_KEY` | `max_completion_tokens` |
| `cerebras` | [Cerebras](https://inference-docs.cerebras.ai/resources/openai) | `https://api.cerebras.ai/v1` | `CEREBRAS_API_KEY` | `max_completion_tokens` |
| `together` | [Together AI](https://docs.together.ai/docs/inference/openai-compatibility) | `https://api.together.ai/v1` | `TOGETHER_API_KEY` | `max_tokens` |
| `fireworks` | [Fireworks AI](https://docs.fireworks.ai/api-reference/post-chatcompletions) | `https://api.fireworks.ai/inference/v1` | `FIREWORKS_API_KEY` | `max_tokens` |
| `nvidia` | [NVIDIA NIM](https://docs.nvidia.com/nemo/microservices/26.3.1/troubleshooting/guardrails.html) | `https://integrate.api.nvidia.com/v1` | `NVIDIA_API_KEY` | `max_tokens` |
| `moonshot` | [Moonshot AI Kimi](https://platform.moonshot.ai/docs/api/chat) | `https://api.moonshot.ai/v1` | `MOONSHOT_API_KEY` | `max_tokens` |
| `zai` | [Z.ai GLM](https://docs.z.ai/api-reference/llm/chat-completion) | `https://api.z.ai/api/paas/v4` | `ZAI_API_KEY` | `max_tokens` |
| `minimax` | [MiniMax](https://platform.minimax.io/docs/api-reference/text-openai-api) | `https://api.minimax.io/v1` | `MINIMAX_API_KEY` | `max_completion_tokens` |
| `cohere` | [Cohere](https://docs.cohere.com/docs/compatibility-api) | `https://api.cohere.ai/compatibility/v1` | `COHERE_API_KEY` | `max_tokens` |
| `sambanova` | [SambaNova](https://docs.sambanova.ai/docs/api-reference/chat-completions/create-chat-based-completion) | `https://api.sambanova.ai/v1` | `SAMBANOVA_API_KEY` | `max_tokens` |
| `nebius` | [Nebius Token Factory](https://docs.tokenfactory.nebius.com/quickstart) | `https://api.tokenfactory.nebius.com/v1` | `NEBIUS_API_KEY` | `max_tokens` |
| `siliconflow` | [SiliconFlow](https://docs.siliconflow.com/en/api-reference/chat-completions/chat-completions) | `https://api.siliconflow.com/v1` | `SILICONFLOW_API_KEY` | `max_tokens` |
| `novita` | [Novita AI](https://docs.novita.ai/fr/guides/llm-api-keys) | `https://api.novita.ai/openai/v1` | `NOVITA_API_KEY` | `max_tokens` |
| `hyperbolic` | [Hyperbolic](https://www.hyperbolic.ai/docs/overview/about) | `https://api.hyperbolic.ai/inference/v1` | `HYPERBOLIC_API_KEY` | `max_tokens` |
| `deepinfra` | [DeepInfra](https://docs.deepinfra.com/chat/overview) | `https://api.deepinfra.com/v1/openai` | `DEEPINFRA_API_KEY` | `max_tokens` |
| `chutes` | [Chutes](https://chutes.ai/docs/inference/chat-completions/) | `https://llm.chutes.ai/v1` | `CHUTES_API_KEY` | `max_tokens` |
| `baseten` | [Baseten](https://docs.baseten.co/reference/inference-api/chat-completions) | `https://inference.baseten.co/v1` | `BASETEN_API_KEY` | `max_tokens` |
| `scaleway` | [Scaleway](https://www.scaleway.com/en/docs/generative-apis/api-cli/using-chat-api/) | `https://api.scaleway.ai/v1` | `SCALEWAY_API_KEY` | `max_tokens` |
| `ovhcloud` | [OVHcloud AI Endpoints](https://docs.ovhcloud.com/en/guides/public-cloud/ai-machine-learning/ai-endpoints-function-calling) | `https://oai.endpoints.kepler.ai.cloud.ovh.net/v1` | `OVHCLOUD_API_KEY` | `max_tokens` |
| `upstage` | [Upstage Solar](https://console.upstage.ai/api/chat) | `https://api.upstage.ai/v1` | `UPSTAGE_API_KEY` | `max_tokens` |
| `inception` | [Inception Mercury](https://docs.inceptionlabs.ai/get-started) | `https://api.inceptionlabs.ai/v1` | `INCEPTION_API_KEY` | `max_tokens` |
| `featherless` | [Featherless AI](https://featherless.ai/docs/quickstart-guide) | `https://api.featherless.ai/v1` | `FEATHERLESS_API_KEY` | `max_tokens` |
| `venice` | [Venice AI](https://docs.venice.ai/api-reference/endpoint/chat/completions) | `https://api.venice.ai/api/v1` | `VENICE_API_KEY` | `max_tokens` |
| `friendli` | [FriendliAI](https://friendli.ai/docs/guides/model-apis/quickstart) | `https://api.friendli.ai/serverless/v1` | `FRIENDLI_API_KEY` | `max_tokens` |
| `morph` | [Morph](https://docs.morphllm.com/general-inference) | `https://api.morphllm.com/v1` | `MORPH_API_KEY` | `max_tokens` |

## Account and model details

- **DeepSeek**. Use a current DeepSeek API model. The worker requests a JSON object and disables thinking.
- **OpenAI**. Chat Completions models only. Use API billing, separate from a Codex subscription.
- **Anthropic Claude**. Anthropic's OpenAI compatibility layer. Use an API key and an exact Claude model id.
- **Google Gemini**. Gemini Developer API compatibility endpoint. Use an AI Studio API key.
- **xAI Grok**. Choose a Grok model supporting the legacy Chat Completions API.
- **Mistral AI**. Use an enabled chat model in your Mistral workspace.
- **Groq**. GroqCloud inference. Choose a text chat model.
- **Cerebras**. Choose a supported Cerebras Inference model.
- **Together AI**. Default Together endpoint. Preserve the model owner prefix.
- **Fireworks AI**. Copy the complete accounts/.../models/... inference id.
- **NVIDIA NIM**. Select a hosted NVIDIA API Catalog text model, including its publisher.
- **Moonshot AI Kimi**. International Kimi API account. Use its matching regional key.
- **Z.ai GLM**. General GLM API account only. Coding Plan credentials are excluded.
- **MiniMax**. Global API endpoint. Use a model that returns plain final content.
- **Cohere**. Cohere compatibility API for single-turn text chat.
- **SambaNova**. Choose a currently hosted SambaNova Cloud model.
- **Nebius Token Factory**. Use an inference model enabled for the Token Factory project.
- **SiliconFlow**. International endpoint. Use the corresponding account and full model path.
- **Novita AI**. Use the current OpenAI-style LLM endpoint and full model id.
- **Hyperbolic**. Serverless model inference. Use an inference-enabled API key.
- **DeepInfra**. Use the full deployed chat model id.
- **Chutes**. Choose a text model served by the shared LLM endpoint.
- **Baseten**. Baseten Model APIs shared inference only. Uses the documented Bearer option.
- **Scaleway**. Use the secret key authorized for Generative APIs.
- **OVHcloud AI Endpoints**. Shared OpenAI-compatible endpoint. Use an AI Endpoints token.
- **Upstage Solar**. Use the current Solar chat model id.
- **Inception Mercury**. Use a Mercury model with standard chat content.
- **Featherless AI**. Specify the complete supported model path and respect account concurrency.
- **Venice AI**. API key auth only. Avoid automatic routing aliases.
- **FriendliAI**. Friendli Model APIs serverless text inference.
- **Morph**. Choose a general inference model with a text response.

## Existing choices

| ID | Role and restrictions | Authentication |
|---|---|---|
| `opencode` | Official v2 CLI. Any role. Use one of the 31 IDs, `local` or `orcarouter` as the model prefix. | Selected service only. The new integrations send OpenCode a one-use loopback credential. |
| `codex` | Official Codex CLI, any role. | Existing eligible ChatGPT CLI session. No API key fallback. |
| `claude` | Official Claude Code print mode, any role. | Separately billed API using `ANTHROPIC_API_KEY`. |
| `local` | Direct or via OpenCode. Trusted local server on 127.0.0.1, default port 11434. | No API key. Use a local-only model. |
| `orcarouter` | [OrcaRouter](https://docs.orcarouter.ai/getting-started/quickstart) at `https://api.orcarouter.ai/v1`. Select an explicit vendor/model. | `ORCAROUTER_API_KEY` |
| `openrouter` | [OpenRouter](https://openrouter.ai/docs/guides/routing/provider-selection) at `https://openrouter.ai/api/v1`. Direct route only. Provider failover disabled. Requires the declared parameters. | `OPENROUTER_API_KEY` |
| `manual` | Human-operated builder handoff. | Outside the application. |
| `alibaba` | Alibaba Token Plan builder handoff only. No automatic API calls. | Supported interactive client only. |
| `rules` | Offline critic and lesson reviewer. No model. | None. |

## Evidence and limits

Version 0.3.0 exercised all 31 new services through both modes with simulated replies. Separate tests used the real Linux OpenCode v2.6.7 binary in a network-disabled container for local streaming and for DeepSeek, Groq and Fireworks with mocked HTTPS. No hosted service, account, model, subscription, price or quota was tested. These are protocol results. The 31 services are distinct account destinations. A provider may itself serve models published by another company.

The worker expects a single stopped assistant response, one JSON object matching the role contract, exact model identity and reported usage. Chat models can reject options or return an alias, reasoning markup, a refusal, a tool call, multiple choices or missing usage. Kryzz then blocks that attempt. The service may still bill it. There is no automatic retry or alternate provider. A provider's internal routing, retention and charges are outside the application's control.

Use a clean account and the official CLI where selected. See `docs/PROVIDERS.md` in the release for setup, [OpenCode providers](https://opencode.ai/docs/providers/), [CLI flags](https://opencode.ai/docs/cli/commands/), [agents](https://opencode.ai/docs/agents/), [permissions](https://opencode.ai/docs/permissions/) and [policies](https://opencode.ai/docs/policies/).
