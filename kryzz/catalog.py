"""Fixed public inference API contracts. No credentials, remote discovery or executable settings."""

from types import MappingProxyType
from typing import NamedTuple


class Endpoint(NamedTuple):
    id: str
    title: str
    origin: str
    variable: str
    docs: str
    note: str
    token_field: str = "max_tokens"
    json_mode: bool = False
    engine: bool = True

    @property
    def host(self):
        return self.origin.removeprefix("https://").partition("/")[0]

    @property
    def path(self):
        return self.origin.removeprefix("https://" + self.host) + "/chat/completions"


# Each id is a billing service, never an alternate model, domain alias or region.
# The compatibility subset is a single user message, no tools, one stopped text answer.
COMPLETION = "max_completion_tokens"
ADDED = (
    Endpoint(
        "deepseek",
        "DeepSeek",
        "https://api.deepseek.com",
        "DEEPSEEK_API_KEY",
        "https://api-docs.deepseek.com/api/create-chat-completion",
        "Use a current DeepSeek API model. The worker requests a JSON object and disables thinking.",
        json_mode=True,
    ),
    Endpoint(
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        "OPENAI_API_KEY",
        "https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create",
        "Chat Completions models only. Use API billing, separate from a Codex subscription.",
        COMPLETION,
    ),
    Endpoint(
        "anthropic",
        "Anthropic Claude",
        "https://api.anthropic.com/v1",
        "ANTHROPIC_API_KEY",
        "https://platform.claude.com/docs/en/cli-sdks-libraries/libraries/openai-sdk",
        "Anthropic's OpenAI compatibility layer. Use an API key and an exact Claude model id.",
    ),
    Endpoint(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "GEMINI_API_KEY",
        "https://ai.google.dev/gemini-api/docs/openai",
        "Gemini Developer API compatibility endpoint. Use an AI Studio API key.",
    ),
    Endpoint(
        "xai",
        "xAI Grok",
        "https://api.grok.com/v1",
        "XAI_API_KEY",
        "https://docs.grok.com/developers/model-capabilities/legacy/chat-completions",
        "Choose a Grok model supporting the legacy Chat Completions API.",
        COMPLETION,
    ),
    Endpoint(
        "mistral",
        "Mistral AI",
        "https://api.mistral.ai/v1",
        "MISTRAL_API_KEY",
        "https://docs.mistral.ai/api/endpoint/chat",
        "Use an enabled chat model in your Mistral workspace.",
    ),
    Endpoint(
        "groq",
        "Groq",
        "https://api.groq.com/openai/v1",
        "GROQ_API_KEY",
        "https://console.groq.com/docs/openai",
        "GroqCloud inference. Choose a text chat model.",
        COMPLETION,
    ),
    Endpoint(
        "cerebras",
        "Cerebras",
        "https://api.cerebras.ai/v1",
        "CEREBRAS_API_KEY",
        "https://inference-docs.cerebras.ai/resources/openai",
        "Choose a supported Cerebras Inference model.",
        COMPLETION,
    ),
    Endpoint(
        "together",
        "Together AI",
        "https://api.together.ai/v1",
        "TOGETHER_API_KEY",
        "https://docs.together.ai/docs/inference/openai-compatibility",
        "Default Together endpoint. Preserve the model owner prefix.",
    ),
    Endpoint(
        "fireworks",
        "Fireworks AI",
        "https://api.fireworks.ai/inference/v1",
        "FIREWORKS_API_KEY",
        "https://docs.fireworks.ai/api-reference/post-chatcompletions",
        "Copy the complete accounts/.../models/... inference id.",
    ),
    Endpoint(
        "nvidia",
        "NVIDIA NIM",
        "https://integrate.api.nvidia.com/v1",
        "NVIDIA_API_KEY",
        "https://docs.nvidia.com/nemo/microservices/26.3.1/troubleshooting/guardrails.html",
        "Select a hosted NVIDIA API Catalog text model, including its publisher.",
    ),
    Endpoint(
        "moonshot",
        "Moonshot AI Kimi",
        "https://api.moonshot.ai/v1",
        "MOONSHOT_API_KEY",
        "https://platform.moonshot.ai/docs/api/chat",
        "International Kimi API account. Use its matching regional key.",
    ),
    Endpoint(
        "zai",
        "Z.ai GLM",
        "https://api.z.ai/api/paas/v4",
        "ZAI_API_KEY",
        "https://docs.z.ai/api-reference/llm/chat-completion",
        "General GLM API account only. Coding Plan credentials are excluded.",
    ),
    Endpoint(
        "minimax",
        "MiniMax",
        "https://api.minimax.io/v1",
        "MINIMAX_API_KEY",
        "https://platform.minimax.io/docs/api-reference/text-openai-api",
        "Global API endpoint. Use a model that returns plain final content.",
        COMPLETION,
    ),
    Endpoint(
        "cohere",
        "Cohere",
        "https://api.cohere.ai/compatibility/v1",
        "COHERE_API_KEY",
        "https://docs.cohere.com/docs/compatibility-api",
        "Cohere compatibility API for single-turn text chat.",
    ),
    Endpoint(
        "sambanova",
        "SambaNova",
        "https://api.sambanova.ai/v1",
        "SAMBANOVA_API_KEY",
        "https://docs.sambanova.ai/docs/api-reference/chat-completions/create-chat-based-completion",
        "Choose a currently hosted SambaNova Cloud model.",
    ),
    Endpoint(
        "nebius",
        "Nebius Token Factory",
        "https://api.tokenfactory.nebius.com/v1",
        "NEBIUS_API_KEY",
        "https://docs.tokenfactory.nebius.com/quickstart",
        "Use an inference model enabled for the Token Factory project.",
    ),
    Endpoint(
        "siliconflow",
        "SiliconFlow",
        "https://api.siliconflow.com/v1",
        "SILICONFLOW_API_KEY",
        "https://docs.siliconflow.com/en/api-reference/chat-completions/chat-completions",
        "International endpoint. Use the corresponding account and full model path.",
    ),
    Endpoint(
        "novita",
        "Novita AI",
        "https://api.novita.ai/openai/v1",
        "NOVITA_API_KEY",
        "https://docs.novita.ai/fr/guides/llm-api-keys",
        "Use the current OpenAI-style LLM endpoint and full model id.",
    ),
    Endpoint(
        "hyperbolic",
        "Hyperbolic",
        "https://api.hyperbolic.ai/inference/v1",
        "HYPERBOLIC_API_KEY",
        "https://www.hyperbolic.ai/docs/overview/about",
        "Serverless model inference. Use an inference-enabled API key.",
    ),
    Endpoint(
        "deepinfra",
        "DeepInfra",
        "https://api.deepinfra.com/v1/openai",
        "DEEPINFRA_API_KEY",
        "https://docs.deepinfra.com/chat/overview",
        "Use the full deployed chat model id.",
    ),
    Endpoint(
        "chutes",
        "Chutes",
        "https://llm.chutes.ai/v1",
        "CHUTES_API_KEY",
        "https://chutes.ai/docs/inference/chat-completions/",
        "Choose a text model served by the shared LLM endpoint.",
    ),
    Endpoint(
        "baseten",
        "Baseten",
        "https://inference.baseten.co/v1",
        "BASETEN_API_KEY",
        "https://docs.baseten.co/reference/inference-api/chat-completions",
        "Baseten Model APIs shared inference only. Uses the documented Bearer option.",
    ),
    Endpoint(
        "scaleway",
        "Scaleway",
        "https://api.scaleway.ai/v1",
        "SCALEWAY_API_KEY",
        "https://www.scaleway.com/en/docs/generative-apis/api-cli/using-chat-api/",
        "Use the secret key authorized for Generative APIs.",
    ),
    Endpoint(
        "ovhcloud",
        "OVHcloud AI Endpoints",
        "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
        "OVHCLOUD_API_KEY",
        "https://docs.ovhcloud.com/en/guides/public-cloud/ai-machine-learning/ai-endpoints-function-calling",
        "Shared OpenAI-compatible endpoint. Use an AI Endpoints token.",
    ),
    Endpoint(
        "upstage",
        "Upstage Solar",
        "https://api.upstage.ai/v1",
        "UPSTAGE_API_KEY",
        "https://console.upstage.ai/api/chat",
        "Use the current Solar chat model id.",
    ),
    Endpoint(
        "inception",
        "Inception Mercury",
        "https://api.inceptionlabs.ai/v1",
        "INCEPTION_API_KEY",
        "https://docs.inceptionlabs.ai/get-started",
        "Use a Mercury model with standard chat content.",
    ),
    Endpoint(
        "featherless",
        "Featherless AI",
        "https://api.featherless.ai/v1",
        "FEATHERLESS_API_KEY",
        "https://featherless.ai/docs/quickstart-guide",
        "Specify the complete supported model path and respect account concurrency.",
    ),
    Endpoint(
        "venice",
        "Venice AI",
        "https://api.venice.ai/api/v1",
        "VENICE_API_KEY",
        "https://docs.venice.ai/api-reference/endpoint/chat/completions",
        "API key auth only. Avoid automatic routing aliases.",
    ),
    Endpoint(
        "friendli",
        "FriendliAI",
        "https://api.friendli.ai/serverless/v1",
        "FRIENDLI_API_KEY",
        "https://friendli.ai/docs/guides/model-apis/quickstart",
        "Friendli Model APIs serverless text inference.",
    ),
    Endpoint(
        "morph",
        "Morph",
        "https://api.morphllm.com/v1",
        "MORPH_API_KEY",
        "https://docs.morphllm.com/general-inference",
        "Choose a general inference model with a text response.",
    ),
)
EXISTING = (
    Endpoint(
        "orcarouter",
        "OrcaRouter",
        "https://api.orcarouter.ai/v1",
        "ORCAROUTER_API_KEY",
        "https://docs.orcarouter.ai/getting-started/quickstart",
        "Select an explicit vendor/model.",
        json_mode=True,
    ),
    Endpoint(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "OPENROUTER_API_KEY",
        "https://openrouter.ai/docs/guides/routing/provider-selection",
        "Direct route only. Provider failover disabled. Requires the declared parameters.",
        json_mode=True,
        engine=False,
    ),
)
ENDPOINTS = MappingProxyType({e.id: e for e in (*ADDED, *EXISTING)})
CREDENTIALS = frozenset(e.variable for e in ENDPOINTS.values())
SOURCES = frozenset(e.id for e in ENDPOINTS.values() if e.engine) | {"local"}
