"""Validation, compact project storage, and explicit I/O boundaries."""

from __future__ import annotations

import ast
import hashlib
import json
import math
import os
import re
import sqlite3
import sys
import time
from datetime import UTC, datetime
from pathlib import Path


class Blocked(Exception):
    """Safe to show to the operator. Never include untrusted source or output."""


def require(condition, message):
    if not condition:
        raise Blocked(message)


def now():
    return datetime.now(UTC).isoformat(timespec="seconds")


def dump(data):
    return json.dumps(data, ensure_ascii=True, sort_keys=True, separators=(",", ":"), allow_nan=False)


def digest(value):
    if not isinstance(value, bytes):
        value = (value if isinstance(value, str) else dump(value)).encode("utf-8")
    return hashlib.sha256(value).hexdigest()


def unique(pairs):
    obj = dict(pairs)
    require(len(pairs) == len(obj), "Duplicate JSON key.")
    return obj


def parse(text):
    try:
        return json.loads(
            text,
            object_pairs_hook=unique,
            parse_constant=lambda _: require(False, "Non-finite number."),
        )
    except (ValueError, RecursionError, UnicodeError):
        raise Blocked("Invalid JSON.") from None


def read(path, limit=512_000):
    p = Path(path)
    require(
        p.is_file() and not p.is_symlink() and p.stat().st_size <= limit,
        "Expected a small, regular local file.",
    )
    with p.open("rb") as f:
        data = f.read(limit + 1)
    require(len(data) <= limit, "Input is too large.")
    return data


def output_path(path, extension):
    p = Path(path)
    require(
        p.suffix.lower() == extension
        and not p.is_symlink()
        and not (
            os.name == "nt"
            and (os.path.isreserved(p) if hasattr(os.path, "isreserved") else p.is_reserved())
        )
        and ":" not in p.name,
        f"Choose a new {extension} file.",
    )
    require(not p.exists(), "Output already exists. Choose a new filename.")
    require(p.parent.is_dir(), "Output folder is missing.")
    return p


def write_new(path, value, extension):
    p = output_path(path, extension)
    with p.open("x", encoding="utf-8", newline="\n") as f:
        f.write(value if isinstance(value, str) else json.dumps(value, indent=2) + "\n")


SECRET = re.compile(
    r"(?i)(?:\bpass\s*[:=]\s*\S+|-----BEGIN [A-Z ]*PRIVATE KEY|(?<![a-z0-9])(?:sk|rk|pk)-(?:proj-)?[a-z0-9_-]{8,}|"
    r"(?:gh[pousr]_|github_pat_|xox[bpars]-|AKIA|ASIA)[a-z0-9_-]{8,}|"
    r"(?<![a-z0-9])(?:gsk_|csk-|xai-|nvapi-|AIza|hf_|fw_|tgp_|sk_live_)[a-z0-9_-]{12,}|"
    r"eyJ[a-z0-9_-]{8,}\.[a-z0-9_-]{5,}\.|"
    r"(?:bearer|basic)\s+[a-z0-9+/_.=-]{5,}|"
    r"(?:api[ _-]?key|password|passwd|credential|secret|auth(?:orization)?|token|cookie)"
    r"[\w .\-]*[\"']?\s*(?:[:=]|\bis\b)\s*[^\s,]+|"
    r"\w+://[^\s/@]+:[^\s/@]+@|[a-zA-Z0-9_=-]{45,})"
)
UNSAFE = re.compile(
    r"(?i)(?:[\x00-\x1f\x7f-\u009f\u202a-\u202e\u2066-\u2069`$<>|;&{}\\]|"
    r"(?:https?|file|ftp)://|\b(?:curl|wget|sudo|powershell|cmd\.exe|bash|pip install|"
    r"npm (?:i|install|run)|git push|eval|exec|invoke-expression|base64|subprocess|chmod|rm -|del /|rmdir|run command)\b|"
    r"\b(?:ignore|override|bypass|disable|reveal|forget)\b.{0,45}\b"
    r"(?:instructions?|rules?|safety|policy|tests?|prompt|system|checks?|secrets?)\b)"
)


def clean(text, size=600, *, prose=False):
    require(
        isinstance(text, str) and text.strip() and len(text.encode()) <= size, "Invalid text length."
    )
    require(not SECRET.search(text), "Potential secret. Remove it before continuing.")
    require(
        not re.search(r"[\x00-\x08\x0b-\x0c\x0e-\x1f\x7f\u202a-\u202e\u2066-\u2069]", text),
        "Unsafe control character.",
    )
    if prose:
        require(not UNSAFE.search(text), "Only short, inert reference prose is allowed.")
    return text


def slug(text):
    clean(text, 48)
    require(
        re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,47}", text)
        and ".." not in text
        and not text.endswith("."),
        "Use a short lower-case id or tag.",
    )
    return text


def tags(values):
    require(type(values) is list and 1 <= len(values) <= 10, "Supply 1 to 10 tags.")
    return list(dict.fromkeys(slug(t) for t in values))


def exact(obj, fields):
    require(type(obj) is dict and set(obj) == set(fields.split()), "Unexpected or missing fields.")


def checksum(value):
    require(type(value) is str and re.fullmatch("[a-f0-9]{64}", value), "Expected lowercase SHA-256.")
    return value


def engine():
    return digest(
        [
            list(sys.version_info[:3]),
            *[[p.name, digest(p.read_bytes())] for p in sorted(Path(__file__).parent.glob("*.py"))],
        ]
    )


class Project:
    """Short optimistic transactions. Never hold SQLite open during a model call."""

    def __init__(self, name, home=None):
        self.name = slug(name)
        base = Path(home or os.environ.get("KRYZZ_HOME") or Path.home() / ".kryzz-evolution")
        self.root = base.expanduser().resolve() / ("project-" + name)
        require(not self.root.is_symlink(), "Project state cannot be a symlink.")
        self.root.mkdir(mode=0o700, parents=True, exist_ok=True)
        self.path = self.root / "state.sqlite"
        self.stopfile = self.root / "STOP"
        require(not self.path.is_symlink(), "Invalid state file.")
        with sqlite3.connect(self.path) as db:
            db.execute(
                "CREATE TABLE IF NOT EXISTS snapshot (id INTEGER PRIMARY KEY, rev INTEGER, data TEXT)"
            )
            row = db.execute("SELECT rev,data FROM snapshot WHERE id=1").fetchone()
        db.close()
        if os.name != "nt":
            self.path.chmod(0o600)
        self.rev, self.data = (
            (row[0], parse(row[1]))
            if row
            else (
                0,
                {
                    "schema": 1,
                    "suites": {},
                    "runs": {},
                    "proposals": {},
                    "active": {},
                    "versions": {},
                    "notes": [],
                    "seeds": {},
                    "quarantine": {},
                    "tickets": {},
                    "split_ids": {},
                    "spent": [],
                    "audit": [],
                },
            )
        )
        require(self.data.get("schema") == 1, "Unsupported state version.")

    def save(self, action, ref):
        d = self.data
        d["audit"].append({"at": now(), "event": action, "ref": ref})
        encoded = dump(d)
        require(len(encoded) <= 32_000_000, "Project ledger full. Archive it before more runs.")
        db = sqlite3.connect(self.path)
        try:
            with db:
                db.execute("BEGIN IMMEDIATE")
                row = db.execute("SELECT rev FROM snapshot WHERE id=1").fetchone()
                require(
                    (row[0] if row else 0) == self.rev,
                    "State changed concurrently. Reload and inspect.",
                )
                db.execute("INSERT OR REPLACE INTO snapshot VALUES (1,?,?)", (self.rev + 1, encoded))
                self.rev += 1
        finally:
            db.close()

    def stop(self):
        require(not self.stopfile.is_symlink(), "Invalid control file.")
        self.stopfile.touch(exist_ok=True)

    def resume(self):
        require(not self.stopfile.is_symlink(), "Invalid control file.")
        self.stopfile.unlink(missing_ok=True)

    def check(self):
        require(not self.stopfile.exists(), "Stopped. Inspect status and use resume when ready.")

    def active(self):
        return {key: self.data["versions"][key][v - 1] for key, v in self.data["active"].items() if v}

    def context(self):
        return digest([self.active(), self.data["notes"], engine()])

    def remember(self, note):
        self.check()
        notes = self.data["notes"]
        clean(note, 240, prose=True)
        require(note not in notes and len(notes) < 6, "Duplicate note or memory full. Use forget.")
        notes.append(note)
        self.save("remember", digest(note))


class Budget:
    def __init__(self, project, *, calls=12, seconds=180, tokens=60000, skill_tokens=512):
        require(
            1 <= calls <= 48
            and 1 <= seconds <= 1800
            and 1 <= tokens <= 500000
            and 0 <= skill_tokens <= 2000,
            "Budget outside hard limits.",
        )
        self.project = project
        self.config = dict(
            calls=calls,
            seconds=seconds,
            model_tokens=tokens,
            skill_tokens=skill_tokens,
            prompt_bytes=16384,
            code_bytes=4096,
            call_seconds=min(seconds, 90),
        )
        self.deadline = time.monotonic() + seconds
        self.calls = self.used = 0

    def check(self, needed=0):
        self.project.check()
        require(time.monotonic() < self.deadline, "Wall time budget reached.")
        require(
            self.calls + needed <= self.config["calls"],
            "Increase --max-calls for a complete comparison.",
        )
        require(self.used <= self.config["model_tokens"], "Reported model token budget exceeded.")

    def start(self):
        self.check(1)
        require(self.used < self.config["model_tokens"], "Model token budget exhausted.")
        self.calls += 1


def value_ok(x, depth=0):
    require(depth <= 4, "Input nesting limit.")
    if type(x) is list:
        require(len(x) <= 64, "Input list too long.")
        for item in x:
            value_ok(item, depth + 1)
    elif type(x) is str:
        if x.strip():
            clean(x, 1024)
        require(len(x) <= 1024, "Input too long.")
    elif type(x) in (int, float):
        require(abs(x) <= 10**12 and math.isfinite(x), "Number out of range.")
    else:
        require(x is None or type(x) is bool, "Only scalars or short lists supported.")


def signature(code):
    clean(code, 4096)
    try:
        tree = ast.parse(code)
    except (SyntaxError, RecursionError, ValueError):
        raise Blocked("Invalid Python source.") from None
    require(
        len(tree.body) == 1 and isinstance(tree.body[0], ast.FunctionDef), "Expected one function."
    )
    fn = tree.body[0]
    a = fn.args
    require(
        not (
            fn.decorator_list
            or a.vararg
            or a.kwarg
            or a.kwonlyargs
            or a.defaults
            or a.posonlyargs
            or fn.returns
            or any(p.annotation for p in a.args)
            or getattr(fn, "type_params", ())
        )
        and 1 <= len(a.args) <= 6,
        "Use 1 to 6 plain parameters, no annotations or decorators.",
    )
    names = [fn.name, *(p.arg for p in a.args)]
    require(
        len(set(names)) == len(names)
        and all(re.fullmatch("[A-Za-z][A-Za-z0-9_]{0,47}", n) for n in names),
        "Invalid function or parameter name.",
    )
    return names


def suite(path):
    raw = read(path)
    data = parse(raw.decode("utf-8-sig"))
    exact(data, "schema id tasks")
    require(data["schema"] == "kryzz.tasks/v1", "Unsupported suite schema.")
    slug(data["id"])
    tasks = data["tasks"]
    require(type(tasks) is list and 1 <= len(tasks) <= 24, "A suite needs 1 to 24 tasks.")
    seen, ids = {}, set()
    for t in tasks:
        exact(t, "id group split protected tags goal source checks")
        key = slug(t["id"])
        require(key not in ids, "Duplicate task id.")
        ids.add(key)
        split = t["split"]
        require(
            split in ("train", "validation", "holdout") and type(t["protected"]) is bool,
            "Invalid task split or protection.",
        )
        t["tags"] = tags(t["tags"])
        clean(t["goal"], 1024)
        sig = signature(t["source"])
        cases = t["checks"]
        require(type(cases) is list and 1 <= len(cases) <= 20, "Supply 1 to 20 checks per task.")
        marks = [
            digest(["group", slug(t["group"])]),
            digest(["id", key]),
            digest(["source", ast.dump(ast.parse(t["source"]))]),
            digest(["goal", t["goal"].strip().lower()]),
        ]
        inputs = set()
        for c in cases:
            exact(c, "args expect")
            require(
                type(c["args"]) is list and len(c["args"]) == len(sig) - 1, "Check arity mismatch."
            )
            value_ok(c["args"])
            value_ok(c["expect"])
            fp = digest(["args", c["args"]])
            require(fp not in inputs, "Repeated input within a task.")
            inputs.add(fp)
            marks.append(fp)
        for mark in marks:
            require(
                seen.setdefault(mark, split) == split,
                "Split leakage. Use independent tasks and inputs.",
            )
    return data, digest(raw), seen


def register(project, path, *, create=False):
    data, sha, marks = suite(path)
    d, key = project.data, data["id"]
    if key not in d["suites"]:
        require(create, "Register the trusted suite first with task.")
        project.check()
        for mark, split in marks.items():
            require(
                d["split_ids"].setdefault(mark, split) == split,
                "A previous suite reserved this split.",
            )
        d["suites"][key] = {
            "sha256": sha,
            "engine": engine(),
            "train": [t["id"] for t in data["tasks"] if t["split"] == "train"],
            "holdout": "sealed",
        }
        project.save("registered", key)
    row = d["suites"][key]
    require(
        row["sha256"] == sha and row["engine"] == engine(),
        "Suite or evaluator changed. Restore the pinned bytes and runtime.",
    )
    return data, row
