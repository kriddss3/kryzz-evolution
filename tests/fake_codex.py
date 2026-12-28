"""Protocol-only fake, launched solely by tests with the CLI path patched."""

import ast
import json
import os
import sys
from pathlib import Path

args = sys.argv[1:]
if args == ["login", "status"]:
    print("Logged in using ChatGPT", file=sys.stderr)
    sys.exit(0)
if args == ["--version"]:
    print("codex-cli 0.0.0-fixture")
    sys.exit(0)
assert not any(k in os.environ for k in ("OPENAI_API_KEY", "CODEX_API_KEY", "SECRET", "KRYZZ_HOME"))
assert args[0:2] == ["-a", "never"]
for key in ["--ignore-user-config", "--ephemeral", "--json", "--skip-git-repo-check", "exec"]:
    assert key in args
assert args[args.index("--sandbox") + 1] == "read-only"
assert args[args.index("--model") + 1] == "test-model"
assert args[-1] == "-"
assert all(
    x in args
    for x in ['forced_login_method="chatgpt"', 'model_provider="openai"', 'web_search="disabled"']
)
assert all(args[args.index(x) - 1] == "--disable" for x in ["shell_tool", "apps", "hooks"])
assert set(os.listdir()) == {"output.json"}
schema = json.loads(Path(args[args.index("--output-schema") + 1]).read_text())
raw = sys.stdin.buffer.read().decode().split("\n", 1)[1]
if schema["required"] == ["ticket", "changes"]:
    data = json.loads(raw)
    assert "checks" not in raw
    assert data["schema"] == "kryzz.exchange/v2"
    result = {
        "ticket": data["ticket"],
        "changes": [
            dict(path=p, content=data["source"][p] + "\n") for p in data["task"]["editable"][:2]
        ],
    }
else:
    data = json.loads(raw)
    assert set(data) == {"goal", "tags", "references", "source", "project_notes"}
    assert not any(k in data for k in ["checks", "expected", "split", "protected", "holdout"])
    assert "hidden-marker" not in str(data)
    tree = ast.parse(data["source"])
    if data["references"]:
        for n in ast.walk(tree):
            if isinstance(n, ast.Compare):
                n.ops = [{ast.Gt: ast.GtE, ast.Lt: ast.LtE}.get(type(op), type(op))() for op in n.ops]
    code = ast.unparse(tree) + "\n"
    result = {"code": code}
print(json.dumps({"type": "thread.started", "thread_id": "synthetic"}))
print(json.dumps({"type": "turn.started"}))
print(
    json.dumps(
        {
            "type": "item.completed",
            "item": {"type": "agent_message", "text": json.dumps(result)},
        }
    )
)
print(
    json.dumps(
        {
            "type": "turn.completed",
            "usage": {"input_tokens": 42, "cached_input_tokens": 2, "output_tokens": 9},
        }
    )
)
