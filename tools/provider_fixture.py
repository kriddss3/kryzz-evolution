"""OpenCode v2 integration probe with the remote HTTPS transport replaced.

Use only inside an unprivileged, no-network disposable container with an isolated home.
Provide the workshop's request.json as input.json and handwritten changes as fixed.json.
"""

import json
import os
from pathlib import Path
from unittest.mock import patch

from kryzz import apps, gateway, providers
from kryzz.core import Project, dump

packet = json.loads(Path("input.json").read_bytes())
fixture = {"ticket": packet["ticket"], "changes": json.loads(Path("fixed.json").read_bytes())}
prompt = apps.PROMPT + "\n" + dump(packet)


def exercise(service, model, host, expected_path, field):
    answer = dict(
        model=model,
        choices=[dict(finish_reason="stop", message=dict(role="assistant", content=dump(fixture)))],
        usage=dict(prompt_tokens=40, completion_tokens=15),
    )
    variable = service.upper() + "_API_KEY"

    def intercepted(argv, wd, payload, budget, **kwargs):
        assert kwargs["credential"] == variable
        req = json.loads(payload)
        assert req["route"]["provider"] == service
        assert packet["ticket"] in req["prompt"]
        return gateway.post(req["route"], req["prompt"])

    with (
        patch.dict(os.environ, dict.fromkeys([variable], "synthetic")),
        patch("kryzz.providers.transport", side_effect=intercepted),
        patch("kryzz.gateway.http.client.HTTPSConnection") as https,
    ):
        connection = https.return_value
        resp = connection.getresponse.return_value
        resp.status = 200
        resp.read.return_value = dump(answer).encode()
        p = providers.profile("build", "opencode", service + "/" + model)
        data, proof = providers.invoke(
            Project("smoke", "state"), p, prompt, apps.CHANGE_SCHEMA, live=True, spend=True
        )
        assert data == fixture and connection.request.call_count == 1
        assert https.call_args.args[0] == host
        method, path, body, headers = connection.request.call_args.args
        assert method == "POST" and path == expected_path
        assert json.loads(body)[field] == p["output"]
        return dict(
            service=service,
            calls=connection.request.call_count,
            cli=proof["cli"],
            step_limit=proof["steps"],
        )


probes = [
    exercise("deepseek", "fixture", "api.deepseek.com", "/chat/completions", "max_tokens"),
    exercise(
        "groq", "fixture", "api.groq.com", "/openai/v1/chat/completions", "max_completion_tokens"
    ),
    exercise(
        "fireworks",
        "accounts/example/models/fixture",
        "api.fireworks.ai",
        "/inference/v1/chat/completions",
        "max_tokens",
    ),
]
print(
    dump(dict(mode="real OpenCode CLI / mock HTTPS / zero live models", reply=fixture, probes=probes))
)
