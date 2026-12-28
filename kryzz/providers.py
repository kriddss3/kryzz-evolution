"""Bounded app role routes. Provider results are untrusted JSON. Only checks determine acceptance."""

from __future__ import annotations

import math
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path
from time import monotonic

from . import opencode
from .backends import Backend
from .catalog import SOURCES
from .core import Budget, clean, digest, dump, exact, parse, require
from .gateway import CLOUD
from .process import transport

ROLES = ("build", "critic", "reviewer")
REMOTE = ("codex", "claude", *CLOUD)
NATIVE_SERVICES = ("deepseek", "openai", "groq")
LIVE = ("native", "opencode", *REMOTE, "local")
HANDOFF = ("manual", "alibaba")
PROVIDERS = (*LIVE, *HANDOFF, "rules")
ALI_ENDPOINTS = (
    "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
    "https://coding-intl.dashscope.aliyuncs.com/v1",
)


def profile(
    role, provider, model=None, *, seconds=60, tokens=24000, output=4096, port=None, endpoint=None
):
    require(role in ROLES and provider in PROVIDERS, "Use a recognized role and provider.")
    require(
        (provider in LIVE and (provider != "native" or role == "build"))
        or (role == "build" and provider in HANDOFF)
        or (role != "build" and provider == "rules"),
        "This provider does not support that role.",
    )
    if provider == "rules":
        require(model in (None, "signal-v1"), "The rules reviewer has no model setting.")
        model = "signal-v1"
    elif provider == "manual" and model is None:
        model = "operator"
    require(
        isinstance(model, str)
        and re.fullmatch(
            r"[A-Za-z0-9][A-Za-z0-9._:-]*(?:/[A-Za-z0-9][A-Za-z0-9._:-]*){0,8}", clean(model, 160)
        )
        and ".." not in model
        and not {"auto", "auto-router", "auto-route"}.intersection(re.split(r"[:/]", model.lower()))
        and not model.lower().endswith(":cloud"),
        "Select an explicit model identifier.",
    )
    if provider in ("codex", "claude"):
        require(
            re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{1,47}", model),
            "Use a single explicit CLI model.",
        )
    if provider == "native":
        require(
            "/" in model and model.partition("/")[0] in NATIVE_SERVICES,
            "Use native with deepseek/MODEL, openai/MODEL or groq/MODEL.",
        )
    if provider == "opencode":
        require(
            "/" in model and model.split("/", 1)[0] in SOURCES,
            "Use PROVIDER/MODEL. See kryzz providers --via opencode.",
        )
    require(
        all(type(n) is int for n in (seconds, tokens, output))
        and 1 <= seconds <= 90
        and 1 <= output <= 8192
        and output <= tokens <= 100000,
        "Role budgets must fit within 90 seconds, 8192 output and 100000 total tokens.",
    )
    if provider == "local" or (provider == "opencode" and model.startswith("local/")):
        if port is None:
            port = 11434
        require(type(port) is int and 1024 <= port <= 65535, "Use a dedicated loopback port.")
    else:
        require(port is None, "Only the local route can override its port.")
    if provider == "alibaba":
        endpoint = endpoint or ALI_ENDPOINTS[0]
        require(endpoint in ALI_ENDPOINTS, "Use a documented interactive Token Plan endpoint.")
    else:
        require(endpoint is None, "Gateway origins are fixed.")
    return dict(
        role=role,
        provider=provider,
        model=model,
        seconds=seconds,
        tokens=tokens,
        output=output,
        port=port,
        endpoint=endpoint,
    )


def routes(project):
    records = project.data.get("routes", {})
    result = {}
    for role in ROLES:
        p = records.get(role) or profile(role, "manual" if role == "build" else "rules")
        require(profile(**p) == p and p["role"] == role, "Invalid saved route.")
        result[role] = p
    return result


def configure(project, **options):
    project.check()
    p = profile(**options)
    project.data.setdefault("routes", {})[p["role"]] = p
    project.save("role-selected", p["role"] + "/" + p["provider"])
    return p


def client_preset(p):
    """For a human-operated tool. No call or arbitrary command is launched."""
    require(p == profile(**p) and p["provider"] in HANDOFF, "Use a handoff route.")
    if p["provider"] == "alibaba":
        return dict(mode="interactive-only", model=p["model"], base_url=p["endpoint"])
    return dict(mode="manual", model=p["model"])


def service(route):
    if route["provider"] in ("opencode", "native"):
        return route["model"].split("/", 1)[0]
    return route["provider"]


def approve_budget(selected, live, spend, cap, *, steps=None):
    native = any(r["provider"] == "native" for r in selected.values())
    require(type(cap) is int and 0 <= cap <= (10 if native else 3), "Invalid model call limit.")
    require(
        (not native and steps is None) or (native and type(steps) is int and 2 <= steps <= 8),
        "Native mode needs an explicit --steps limit from 2 to 8. Other builders omit it.",
    )
    n = sum(r["provider"] in LIVE for r in selected.values()) + (steps - 1 if native else 0)
    require(n <= cap, "Increase --max-calls to cover all chosen roles or remove a route.")
    require(not n or live, "Network or CLI use requires --allow-live for this cycle.")
    require(
        not any(service(r) in REMOTE for r in selected.values()) or spend,
        "Remote usage requires --allow-spend for this cycle. Check your allowance first.",
    )
    for r in selected.values():
        name = service(r)
        env = CLOUD[name][2] if name in CLOUD else "ANTHROPIC_API_KEY" if name == "claude" else None
        if env:
            require(
                re.fullmatch(r"[!-~]{1,4096}", os.environ.get(env, "")),
                f"Missing selected provider environment variable {env}.",
            )
    return n


def claude_command(model):
    exe = shutil.which("claude.exe" if os.name == "nt" else "claude")
    require(
        exe and Path(exe).is_absolute() and Path(exe).parent.resolve() != Path.cwd().resolve(),
        "Install the trusted native Claude Code CLI outside the current directory.",
    )
    return [
        exe,
        "--bare",
        "-p",
        "--output-format",
        "json",
        "--model",
        model,
        "--tools",
        "",
        "--strict-mcp-config",
        "--permission-mode",
        "dontAsk",
        "--no-session-persistence",
        "--max-turns",
        "1",
        "--max-budget-usd",
        "1",
    ]


def usage(inputs, outputs, cost=None):
    require(
        all(type(x) is int and 0 <= x < 10**9 for x in (inputs, outputs)), "Invalid or absent usage."
    )
    require(
        cost is None or (type(cost) in (int, float) and math.isfinite(cost) and 0 <= cost < 10**6),
        "Invalid cost.",
    )
    return dict(input_tokens=inputs, output_tokens=outputs, cost_usd=cost)


def decode(raw, p):
    data = parse(raw.decode("utf-8"))
    require(type(data) is dict and "error" not in data, "Provider returned an error.")
    counts = data.get("usage")
    require(type(counts) is dict, "Missing usage.")
    if p["provider"] == "claude":
        require(
            data.get("type") == "result"
            and data.get("subtype") == "success"
            and data.get("is_error") is False
            and not data.get("permission_denials")
            and data.get("num_turns") == 1,
            "Incomplete Claude response or tool request.",
        )
        text = data["result"]
        if "modelUsage" in data:
            require(
                list(data["modelUsage"]) == [p["model"]],
                "Use the exact reported model. Unexpected Claude model or fallback.",
            )
        cache = [counts.get(k, 0) for k in ("cache_read_input_tokens", "cache_creation_input_tokens")]
        measured = usage(
            counts.get("input_tokens"), counts.get("output_tokens"), data.get("total_cost_usd")
        )
        require(all(type(x) is int and 0 <= x < 10**9 for x in cache), "Invalid cache metrics.")
        measured["input_tokens"] += sum(cache)
        require(
            measured["cost_usd"] is None or measured["cost_usd"] <= 1,
            "Reported cost exceeded the Claude estimate cap.",
        )
    else:
        choices = data.get("choices")
        require(
            data.get("model") == p["model"]
            and type(choices) is list
            and len(choices) == 1
            and choices[0].get("finish_reason") == "stop",
            "Incomplete generation or model mismatch.",
        )
        message = choices[0]["message"]
        require(
            message.get("role") == "assistant"
            and not any(message.get(k) for k in ("tool_calls", "function_call", "refusal")),
            "Unexpected tool use or refusal.",
        )
        text = message["content"]
        measured = usage(
            counts.get("prompt_tokens"), counts.get("completion_tokens"), counts.get("cost")
        )
    require(type(text) is str and len(text.encode()) <= 262144, "Invalid response size.")
    return parse(text), measured


def chat_api(p, prompt, wd, budget):
    require(len(prompt.encode()) <= 65536, "Reduce the request including instructions below 64 KiB.")
    name = p["provider"]
    variable = CLOUD[name][2] if name in CLOUD else None
    cmd = [sys.executable, "-I", "-S", "-B", str(Path(__file__).with_name("gateway.py").resolve())]
    raw = transport(
        cmd,
        wd,
        dump({"route": p, "prompt": prompt}).encode(),
        budget,
        credential=variable,
        cap=524288,
        seconds=p["seconds"],
    )
    value, usage = decode(raw, p)
    if variable:
        key = os.environ[variable]
        require(len(key) < 8 or key not in dump(value), "Potential credential reflection.")
    return value, usage


def invoke(project, p, prompt, schema, *, live, spend):
    require(
        profile(**p) == p and p["provider"] in LIVE, "Use an explicitly supported automatic provider."
    )
    approve_budget({p["role"]: p}, live, spend, 1)
    b = Budget(project, calls=1, seconds=p["seconds"], tokens=p["tokens"])
    require(len(prompt.encode()) <= 65536, "Reduce context below 64 KiB.")
    start = monotonic()
    name = p["provider"]
    b.start()
    proof = dict(route=p, input_sha256=digest(prompt), schema_sha256=digest(schema), calls=1)
    with tempfile.TemporaryDirectory(prefix="kryzz-role-") as wd:
        if name == "opencode":

            def send(question):
                source, model = p["model"].split("/", 1)
                direct = dict(p, provider=source, model=model)
                proof.update(worker_input_sha256=digest(question))
                return chat_api(direct, question, wd, b)

            data, metrics, details = opencode.run(p, prompt, wd, b, send=send)
            proof.update(details)
            b.used = metrics["input_tokens"] + metrics["output_tokens"]
        elif name == "codex":
            runner = Backend("codex", b, model=p["model"], allow_live=True)
            data, metrics = runner.produce({}, prompt, wd, output_schema=schema)
            proof.update(cli=runner.config["cli"])
        else:
            if name == "claude":
                cmd = claude_command(p["model"])
                raw = transport(
                    cmd,
                    wd,
                    prompt.encode(),
                    b,
                    credential="ANTHROPIC_API_KEY",
                    cap=524288,
                    seconds=p["seconds"],
                )
                data, metrics = decode(raw, p)
            else:
                data, metrics = chat_api(p, prompt, wd, b)
            b.used = metrics["input_tokens"] + metrics["output_tokens"]
    b.check()
    require(metrics["output_tokens"] <= p["output"], "Role output budget exceeded.")
    exact(data, " ".join(schema["required"]))
    selected = service(p)
    if selected in CLOUD:
        host, path, _ = CLOUD[selected]
        proof.update(service=selected, endpoint="https://" + host + path)

    proof.update(
        elapsed_ms=round((monotonic() - start) * 1000, 2), usage=metrics, output_sha256=digest(data)
    )
    return data, proof


def directory(query="", *, role=None, via=None, new=False):
    """Read static provider contracts without opening a project, probing accounts or making calls."""
    from .catalog import ADDED, ENDPOINTS

    rows = []
    for k in PROVIDERS:
        profile_roles = (
            ("build",)
            if k == "native"
            else ROLES
            if k in LIVE
            else ("build",)
            if k in HANDOFF
            else ROLES[1:]
        )
        endpoint = ENDPOINTS.get(k)
        if endpoint:
            title = endpoint.title
            note = endpoint.note
            doc = endpoint.docs
            key = endpoint.variable
            origin = endpoint.origin
        else:
            title, note = {
                "native": (
                    "OpenCode native",
                    "Isolated multi-turn builder. Select deepseek/MODEL, groq/MODEL or openai/MODEL.",
                ),
                "opencode": (
                    "OpenCode structured",
                    "One structured answer, tools disabled. Choose a service with providers --via opencode.",
                ),
                "codex": (
                    "Codex CLI",
                    "Use the official CLI's signed-in ChatGPT session and exact model.",
                ),
                "claude": (
                    "Claude Code",
                    "API-billed print mode with tools disabled. Requires the official CLI.",
                ),
                "local": (
                    "Local server",
                    "Trusted local-only server. IPv4 loopback, default port 11434. No keys.",
                ),
                "manual": ("Manual exchange", "A human transfers the task and imports the reply."),
                "alibaba": (
                    "Alibaba Token Plan",
                    "Interactive handoff only. Use a client allowed by the plan.",
                ),
                "rules": (
                    "Offline rules",
                    "Fixed local templates for measured observations and lesson proposals.",
                ),
            }[k]
            doc = "docs/PROVIDERS.md"
            key = "ANTHROPIC_API_KEY" if k == "claude" else None
            origin = None
        modes = (
            ["api"]
            if endpoint or k == "local"
            else ["manual"]
            if k in HANDOFF
            else ["rules"]
            if k == "rules"
            else ["cli"]
        )
        if k in NATIVE_SERVICES and role in (None, "build"):
            modes.insert(0, "native")
        if k in SOURCES:
            modes.insert(0, "opencode")
        if (
            (new and endpoint not in ADDED)
            or (role and role not in profile_roles)
            or (via and via not in modes)
        ):
            continue
        rows.append(
            dict(
                id=k,
                title=title,
                via=modes,
                roles=list(profile_roles),
                variable=key,
                base_url=origin,
                docs=doc,
                note=note,
                new=endpoint in ADDED,
            )
        )
    term = query.casefold().strip()
    matches = [r for r in rows if r["id"] == term] or [
        r for r in rows if term in (r["id"] + " " + r["title"]).casefold()
    ]
    return dict(count=len(matches), providers=matches, role=role, via=via)


def catalog_options(command):
    command.add_argument(
        "query",
        nargs="?",
        default="",
        help="Search provider names or inspect an exact id, e.g. deepseek",
    )
    command.add_argument("--via", choices=["native", "opencode", "api", "cli", "manual", "rules"])
    command.add_argument("--role", choices=ROLES)
    command.add_argument("--new", action="store_true", help="Only the 31 additions in version 0.3")
