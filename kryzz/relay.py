"""One authorized OpenCode request, one bounded HTTP worker, one validated reply."""

import secrets
import socket
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
from threading import Thread

from .core import Blocked, dump, parse, require


def question(raw, model, prompt, system):
    """Filter CLI-added context. Only the expected task and the fixed instruction can leave."""
    data = parse(raw)
    require(
        data["model"] == model
        and data["stream"] is True
        and set(data)
        <= {
            "model",
            "messages",
            "stream",
            "stream_options",
            "max_completion_tokens",
            "max_tokens",
            "temperature",
            "top_p",
        },
        "Unexpected OpenCode request.",
    )
    rows = data["messages"]
    require(
        [m["role"] for m in rows] in (["system", "user"], ["system", "user", "assistant"])
        and rows[0]["content"].startswith(system)
        and rows[1]["content"].strip() == prompt.strip(),
        "Unexpected OpenCode task.",
    )
    return system + "\n" + rows[1]["content"].strip()


def stream(model, result, usage):
    """Adapt the checked non-streaming API reply to the CLI's streaming contract."""
    row = dict(id="chatcmpl-kryzz", model=model, object="chat.completion.chunk", created=0)
    count = usage["input_tokens"]
    generated = usage["output_tokens"]
    head = dict(
        row,
        choices=[
            dict(index=0, delta=dict(role="assistant", content=dump(result)), finish_reason=None)
        ],
    )
    tail = dict(
        row,
        choices=[dict(index=0, delta={}, finish_reason="stop")],
        usage=dict(prompt_tokens=count, completion_tokens=generated, total_tokens=count + generated),
    )
    return ("data: " + dump(head) + "\n\ndata: " + dump(tail) + "\n\ndata: [DONE]\n\n").encode()


@contextmanager
def session(model, prompt, system, send):
    """No URL, raw caller input, CLI flags or credentials are relayed to the provider."""
    nonce = secrets.token_urlsafe(32)
    receipt = {}

    class Handler(BaseHTTPRequestHandler):
        def setup(self):
            self.request.settimeout(2)
            super().setup()

        def log_message(self, *args):
            pass

        def do_POST(self):
            try:
                size = int(self.headers["Content-Length"])
                require(
                    not receipt
                    and self.path == "/v1/chat/completions"
                    and 0 < size <= 262144
                    and not self.headers.get("Transfer-Encoding")
                    and secrets.compare_digest(
                        self.headers.get("Authorization", ""), "Bearer " + nonce
                    ),
                    "Unexpected local request.",
                )
                outbound = question(self.rfile.read(size), model, prompt, system)
                # Reserve the only request before starting any billable I/O, even on failure.
                receipt.update(used=True)
                result, usage = send(outbound)
                body = stream(model, result, usage)
                receipt.update(data=result, usage=usage)
            except (
                Blocked,
                AttributeError,
                OSError,
                KeyError,
                TypeError,
                ValueError,
                RecursionError,
            ):
                self.send_response(400)
                self.end_headers()
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    class Server(HTTPServer):
        active = None

        def get_request(self):
            self.active, client = super().get_request()
            return self.active, client

        def handle_error(self, *args):
            # Avoid logging the request or an exception from the provider.
            pass

    with Server(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        thread.start()
        try:
            yield server.server_port, nonce, receipt
        finally:
            if server.active is not None:
                try:
                    server.active.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
            server.shutdown()
            thread.join()
