"""One fixed-origin, non-streaming chat request. This worker has no project access by protocol."""

import http.client
import json
import os
import ssl
import sys
from pathlib import Path

if __package__:
    from .catalog import ENDPOINTS
else:
    # The isolated interpreter (-I -S) has no project directory on its search path.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from catalog import ENDPOINTS

CLOUD = {k: (e.host, e.path, e.variable) for k, e in ENDPOINTS.items()}


def post(profile, prompt, *, native=None):
    name = profile["provider"]
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    body = {
        "model": profile["model"],
        "messages": [{"role": "user", "content": prompt}],
        "stream": False,
    }
    endpoint = ENDPOINTS.get(name)
    body[endpoint.token_field if endpoint else "max_tokens"] = profile["output"]
    if not endpoint or endpoint.json_mode:
        body["response_format"] = {"type": "json_object"}
    if native is not None:
        if name not in ("deepseek", "openai", "groq"):
            raise ValueError()
        body.pop("response_format", None)
        body["messages"] = native["messages"]
        if native["tools"]:
            body["tools"] = native["tools"]
    if name == "deepseek":
        body["thinking"] = {"type": "disabled"}
    if name == "local":
        client = http.client.HTTPConnection("127.0.0.1", profile["port"], timeout=profile["seconds"])
        path = "/v1/chat/completions"
    else:
        host, path, env = CLOUD[name]
        headers["Authorization"] = "Bearer " + os.environ[env]
        if name == "openrouter":
            body["provider"] = {"allow_fallbacks": False, "require_parameters": True}
        client = http.client.HTTPSConnection(
            host, context=ssl.create_default_context(), timeout=profile["seconds"]
        )
    try:
        client.request("POST", path, json.dumps(body).encode(), headers)
        response = client.getresponse()
        if response.status != 200:
            raise ValueError()
        data = response.read(524289)
        if not data or len(data) > 524288:
            raise ValueError()
        return data
    finally:
        client.close()


if __name__ == "__main__":
    try:
        packet = json.load(sys.stdin.buffer)
        sys.stdout.buffer.write(post(packet["route"], packet["prompt"], native=packet.get("native")))
    except Exception:
        sys.exit(2)
