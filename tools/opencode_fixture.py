"""Optional isolated integration probe. Use in a disposable Linux container with network disabled.
Supply input.json (workshop request), fixed.json (handwritten changes) and the installed v2 binary.
No external model, credentials, repository, shell tools or owner checks are needed.
"""

import json
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from kryzz import apps, providers
from kryzz.core import Project, dump

packet = json.loads(Path("input.json").read_bytes())
fixture = {"ticket": packet["ticket"], "changes": json.loads(Path("fixed.json").read_bytes())}
calls = []


class Stub(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert (
            self.path == "/v1/chat/completions" and req["model"] == "fixture" and not req.get("tools")
        )
        assert packet["ticket"] in dump(req["messages"]) and not calls
        calls.append("streamed fixture")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        base = dict(id="chatcmpl-demo", model="fixture", object="chat.completion.chunk", created=1234)
        for delta, reason in [({"role": "assistant", "content": dump(fixture)}, None), ({}, "stop")]:
            obj = dict(base, choices=[dict(index=0, delta=delta, finish_reason=reason)])
            if reason:
                obj["usage"] = dict(prompt_tokens=40, completion_tokens=15, total_tokens=55)
            self.wfile.write(("data: " + dump(obj) + "\n\n").encode())
        self.wfile.write(b"data: [DONE]\n\n")


with HTTPServer(("127.0.0.1", 0), Stub) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    p = providers.profile("build", "opencode", "local/fixture", port=server.server_port)
    data, proof = providers.invoke(
        Project("smoke", "state"),
        p,
        apps.PROMPT + "\n" + dump(packet),
        apps.CHANGE_SCHEMA,
        live=True,
        spend=False,
    )
    server.shutdown()
    assert data == fixture and len(calls) == 1
    print(
        dump(
            {
                "mode": "real OpenCode CLI / local synthetic SSE / zero live models",
                "reply": data,
                "calls": len(calls),
                "cli": proof["cli"],
                "step_limit": proof["steps"],
            }
        )
    )
