"""A narrow source-only snapshot format. No checkout, extraction or writes to input trees."""

from __future__ import annotations

import difflib
import os
import re
import stat
from pathlib import Path, PurePosixPath

from .core import clean, digest, dump, engine, exact, parse, read, require, slug, tags, value_ok

MAX_BYTES = 196608
MAX_FILE = 49152
ALLOWED = {".js", ".mjs", ".css", ".html", ".json"}
BLOCKED = re.compile(
    r"(^|[./_-])(tests?|specs?|fixtures?|snapshots?|bench(mark)?|grader|eval(uator)?|"
    r"acceptance|checks?|verification|policy|policies|rules|auth|credentials?|secrets?|tokens?|"
    r"permissions?|orchestrator|kryzz|instructions?|agents?|hooks?|scripts?|bin|vendor|deps|dependencies|"
    r"node_modules|package|bower|manifest|deno|composer|lock(files?)?|yarn|pnpm|config|settings|"
    r"docker(file)?|vite|webpack|eslint|ci|coverage|workflows?|keys?)([./_-]|$)",
    re.I,
)
DEVICE = re.compile(r"^(con|prn|aux|nul|com[1-9]|lpt[1-9])([.]|$)", re.I)
EXTRA_SECRET = re.compile(
    r"(?i)(?:\b(?:AIza[0-9A-Za-z_-]{25,}|glpat-[\w-]{12,}|"
    r"npm_[A-Za-z0-9]{20,})|\b(?:access[_-]?key|private[_-]?key|session[_-]?id|client[_-]?secret)"
    r"\s*[\"']?\s*[:=]|(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis)://)"
)


def relative(name):
    require(
        type(name) is str
        and len(name) <= 170
        and 1 <= len(name.split("/")) <= 7
        and all(
            re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,63}", part)
            and ".." not in part
            and not part.endswith(".")
            and not DEVICE.match(part)
            for part in name.split("/")
        )
        and not BLOCKED.search(name)
        and PurePosixPath(name).suffix in ALLOWED,
        "Unsafe or protected project path.",
    )
    clean(name, 170)
    return name


def safe_local(path, *, missing=False):
    p = Path(path).expanduser()
    require(".." not in p.parts and not str(p).startswith(("\\\\", "//")), "Use a direct local path.")
    p = p.absolute()
    for parent in reversed([p, *p.parents]):
        if parent == p and missing:
            continue
        st = parent.lstat()
        require(
            not stat.S_ISLNK(st.st_mode) and not getattr(st, "st_file_attributes", 0) & 0x400,
            "Symlinks, junctions and reparse points are forbidden.",
        )
    return p


def file_bytes(path, limit=MAX_FILE):
    p = safe_local(path)
    info = p.lstat()
    require(
        stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "Only unlinked regular files are allowed."
    )
    return read(p, limit)


def textfile(name, text):
    clean(text, MAX_FILE)
    require(not EXTRA_SECRET.search(text), "Potential credential in source.")
    require(
        "\r" not in text.replace("\r\n", "") and text.endswith("\n"),
        "Use UTF-8 text with a final newline.",
    )
    if name.endswith(".json"):
        parse(text)
    return text.replace("\r\n", "\n")


def read_json(path, limit=1200000):
    return parse(file_bytes(path, limit).decode("utf-8-sig"))


def paths(names):
    require(type(names) is list and 1 <= len(names) <= 32, "List 1 to 32 explicit files.")
    norm = [relative(s).casefold() for s in names]
    require(len(set(norm)) == len(norm), "Duplicate or case-colliding filename.")
    all_dirs = {}
    for path in names:
        for part in PurePosixPath(path).parents:
            if str(part) == ".":
                continue
            key = str(part).casefold()
            require(
                key not in norm and all_dirs.setdefault(key, str(part)) == str(part),
                "Ambiguous folder names.",
            )
    return names


def read_tree(root, names, strict=False):
    root = safe_local(root)
    require(root.is_dir(), "Select a source directory.")
    selected = {}
    total = 0
    for path in paths(names):
        data = file_bytes(root / path)
        total += len(data)
        require(total <= MAX_BYTES, "Snapshot limit is 192 KiB.")
        selected[path] = textfile(path, data.decode("utf-8"))
    if strict:
        exact_tree(root, set(selected))
    return selected


def exact_tree(root, names):
    dirs = {str(p) for n in names for p in PurePosixPath(n).parents}
    for folder, children, files in os.walk(root, followlinks=False):
        for name in children + files:
            path = safe_local(Path(folder) / name)
            rel = path.relative_to(root).as_posix()
            require(
                rel in (dirs if name in children else names),
                "Unexpected file or folder in frozen tree.",
            )


def fresh(path, *exclude):
    p = safe_local(path, missing=True)
    require(
        not os.path.lexists(p)
        and p.parent.is_dir()
        and all(p != root and root not in p.parents for root in exclude),
        "Use a new destination outside the selected source and project state.",
    )
    p.mkdir(mode=0o700)
    return p


def emit(folder, name, body):
    p = Path(folder) / name
    p.parent.mkdir(parents=True, exist_ok=True)
    safe_local(p, missing=True)
    with p.open("x", encoding="utf-8", newline="\n") as f:
        f.write(body if type(body) is str else dump(body) + "\n")


def write_tree(folder, files):
    for name, content in files.items():
        emit(folder, relative(name), content)


def validate(m):
    exact(m, "schema id split goal steps tags files editable build checks")
    require(
        m["schema"] == "kryzz.app/v2"
        and m["build"] == "esm-link"
        and m["split"] in ("work", "validation", "holdout"),
        "Unknown owner schema or build.",
    )
    slug(m["id"])
    tags(m["tags"])
    clean(m["goal"], 1600)
    require(type(m["steps"]) is list and 1 <= len(m["steps"]) <= 8, "Define one to eight plan steps.")
    for step in m["steps"]:
        clean(step, 360)
    all_files = set(paths(m["files"]))
    require(
        set(paths(m["editable"])) <= all_files
        and len(m["editable"]) <= 12
        and any(n.endswith((".js", ".mjs")) for n in all_files),
        "Choose existing editable files and a JavaScript module.",
    )
    require(
        type(m["checks"]) is list and 2 <= len(m["checks"]) <= 24, "Use 2 to 24 independent checks."
    )
    names = {"build"}
    for check in m["checks"]:
        require(
            type(check) is dict and check.get("kind") in ("call", "contains", "absent"),
            "Only fixed build, function and literal-text checks are permitted.",
        )
        common = "kind file id protected signal "
        if check["kind"] == "call":
            exact(check, common + "name args expect")
            require(
                type(check["args"]) is list
                and len(check["args"]) <= 8
                and re.fullmatch("[A-Za-z][A-Za-z0-9_]{0,49}", check["name"])
                and check["file"].endswith((".js", ".mjs")),
                "Invalid export check.",
            )
            value_ok(check["args"])
            value_ok(check["expect"])
        else:
            exact(check, common + "text")
            clean(check["text"], 400)
        require(
            slug(check["id"]) not in names
            and check["file"] in all_files
            and type(check["protected"]) is bool
            and check["signal"] in ("bounds", "render", "integration", "state", "input"),
            "Invalid owner check or duplicate identifier.",
        )
        names.add(check["id"])
    require(
        any(c["kind"] == "call" for c in m["checks"])
        and any(c["protected"] for c in m["checks"])
        and any(not c["protected"] for c in m["checks"]),
        "Require behavioral, protected and ordinary checks.",
    )
    return m


def ledger(project):
    return project.data.setdefault(
        "apps",
        {
            field: {}
            for field in (
                "plans",
                "tickets",
                "runs",
                "proposals",
                "active",
                "versions",
                "pairs",
                "cycles",
                "spent",
                "split_pins",
            )
        },
    )


def fingerprints(m, files):
    return {
        digest(["source", files]),
        digest(["goal", m["goal"].casefold().strip()]),
        *(digest(["case", c["name"], c["args"]]) for c in m["checks"] if c["kind"] == "call"),
    }


def freeze(project, owner, source, out):
    project.check()
    root = safe_local(source)
    m = validate(read_json(owner, 65536))
    files = read_tree(root, m["files"])
    d = ledger(project)
    key = m["id"]
    pin = {"owner": digest(m), "source": digest(files), "engine": engine(), "split": m["split"]}
    pin["root_guard"] = digest(os.path.normcase(str(root)))
    require(d["plans"].get(key, pin) == pin, "The task id is already pinned to a different snapshot.")
    for h in fingerprints(m, files):
        require(
            d["split_pins"].setdefault(h, m["split"]) == m["split"],
            "A frozen task or case crosses splits.",
        )
    target = fresh(out, root, project.root)
    emit(target, "owner.json", m)
    write_tree(target / "source", files)
    # Store only fingerprints and the origin guard, never source text or a source pathname.
    d["plans"][key] = pin
    project.save("app-frozen", key)
    return dict(id=key, steps=m["steps"], files=len(files), editable=m["editable"], **pin)


def load(project, folder, split=None):
    root = safe_local(folder)
    m = validate(read_json(root / "owner.json", 65536))
    files = read_tree(root / "source", m["files"], strict=True)
    pin = ledger(project)["plans"].get(m["id"])
    require(
        pin
        and pin["owner"] == digest(m)
        and pin["engine"] == engine()
        and pin["source"] == digest(files)
        and (split is None or split == m["split"]),
        "Plan, source, split or evaluator does not match the frozen snapshot.",
    )
    return m, files


def guard_output(project, folder, manifest, path):
    dest = safe_local(path, missing=True)
    guard = ledger(project)["plans"][manifest["id"]]["root_guard"]
    require(
        not any(digest(os.path.normcase(str(x))) == guard for x in [dest, *dest.parents])
        and safe_local(folder) not in dest.parents
        and project.root not in dest.parents,
        "Keep exports outside the original source, frozen plan, and state.",
    )
    return dest


def apply(files, manifest, result, ticket):
    exact(result, "ticket changes")
    require(result["ticket"] == ticket, "Wrong ticket.")
    changes = result["changes"]
    require(
        type(changes) is list and 1 <= len(changes) <= 12, "Expected one to twelve changed files."
    )
    updated = files.copy()
    seen = set()
    for change in changes:
        exact(change, "path content")
        name = relative(change["path"])
        require(
            name in manifest["editable"] and name not in seen,
            "Change outside explicit edit scope or duplicate.",
        )
        seen.add(name)
        text = textfile(name, change["content"])
        require(text != files[name], "Omit unchanged files from the result.")
        updated[name] = text
    require(sum(len(s.encode()) for s in updated.values()) <= MAX_BYTES, "Candidate too large.")
    return updated


def diff(files, updated):
    return "".join(
        "".join(
            difflib.unified_diff(
                files[k].splitlines(True), updated[k].splitlines(True), "a/" + k, "b/" + k
            )
        )
        for k in sorted(files)
        if updated[k] != files[k]
    )
