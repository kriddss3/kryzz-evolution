"""One fixed-origin, non-streaming chat request. This worker has no project access by protocol."""

import http.client
import json
import os
import ssl
import sys

CLOUD = {
    "orcarouter": ("api.orcarouter.ai", "/v1/chat/completions", "ORCAROUTER_API_KEY"),
    "openrouter": ("openrouter.ai", "/api/v1/chat/completions", "OPENROUTER_API_KEY"),
}


def post(profile, prompt):
    name = profile["provider"]
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    body = {
        "model": profile["model"],
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": profile["output"],
        "stream": False,
        "response_format": {"type": "json_object"},
    }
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
        sys.stdout.buffer.write(post(packet["route"], packet["prompt"]))
    except Exception:
        sys.exit(2)
