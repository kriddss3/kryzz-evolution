"""One fixed HTTPS request. Never use a supplied URL, a redirect or a local proxy."""

import http.client
import json
import os
import ssl
import sys

PATHS = {"web": "/v1/search", "images": "/v1/images/search"}


def post(kind, request):
    path = PATHS[kind]
    headers = {
        "Accept": "application/json",
        "Content-Type": "application/json",
        "x-api-key": os.environ["PARALLEL_API_KEY"],
    }
    conn = http.client.HTTPSConnection(
        "api.parallel.ai", timeout=15, context=ssl.create_default_context()
    )
    try:
        conn.request("POST", path, json.dumps(request).encode(), headers)
        response = conn.getresponse()
        if response.status != 200:
            raise ValueError()
        raw = response.read(262145)
        if not 0 < len(raw) <= 262144:
            raise ValueError()
        return raw
    finally:
        conn.close()


if __name__ == "__main__":
    try:
        req = json.load(sys.stdin.buffer)
        sys.stdout.buffer.write(post(req["kind"], req["request"]))
    except Exception:
        sys.exit(2)
