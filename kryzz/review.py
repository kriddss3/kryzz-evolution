"""Read-only projection and proposal generation. No filesystem or model tools."""

import ast
import difflib
import re
from copy import deepcopy

from .backends import TACTICS
from .core import clean, digest, dump, require, slug

GUIDE = {
    "whitespace": "Split on runs of whitespace and join with the requested separator. Preserve word order.",
    "compact": "Drop all whitespace between words including separators.",
    "inclusive": "When equality qualifies, include the boundary in a one-sided comparison.",
    "exclusive": "When equality does not qualify, exclude the boundary in a one-sided comparison.",
    "casefold": "Use Unicode case folding for caseless comparisons across languages.",
    "advice": "Check the edge cases implied by the task and preserve previously passing behavior.",
}


def observation(task, code, passes):
    """Reduce checked training behavior to safe categories. Never retain a test vector."""
    failed = [c for c, good in zip(task["checks"], passes, strict=True) if not good]
    categories = set()
    tactic = "advice"
    for c in failed or task["checks"]:
        args = c["args"]
        if any(isinstance(x, str) and re.search(r"\s\s|[\t\n]", x) for x in args):
            categories.add("whitespace-runs")
        if any(isinstance(x, str) and x.lower() != x.casefold() for x in args):
            categories.add("unicode-case")
        if any(x in ("", [], None) for x in args):
            categories.add("empty")
        if any(type(x) in (float, int) and x < 0 for x in args):
            categories.add("negative")
        if any(type(x) in (float, int) and x == 0 for x in args):
            categories.add("zero")
        if len(args) == 2 and args[0] == args[1] and type(c["expect"]) is bool:
            categories.add("equality")
            tactic = "inclusive" if c["expect"] else "exclusive"
    before = ast.dump(ast.parse(task["source"]))
    after = ast.dump(ast.parse(code))
    if ("whitespace-runs" in categories and "attr='replace'" in before) or (
        not failed
        and "attr='split'" in after
        and "attr='join'" in after
        and "attr='replace'" in before
    ):
        tactic = "whitespace"
    elif "unicode-case" in categories or (
        not failed and "attr='casefold'" in after and "attr='lower'" in before
    ):
        tactic = "casefold"
    return {
        "basis": "failed-checks" if failed else "verified-success",
        "signals": sorted(categories),
        "suggested": tactic,
    }


def propose(run, old, version, *, key=None, lesson=None, tactic=None, seed=None):
    """Pure function. Only receives the redacted training summary and relevant skill."""
    obs = run["observation"]
    provenance = {
        "run": run["id"],
        "task": run["task"],
        "suite": run["suite"],
        "source_sha256": run["source_sha256"],
        "code_sha256": run["code_sha256"],
        "basis": obs["basis"],
        "signals": obs["signals"],
        "backend": run["config"]["backend"],
    }
    if seed:
        require(not lesson and not tactic, "References must retain their reviewed wording.")
        entry = seed["entry"]
        require(set(entry["tags"]) & set(run["tags"]), "The reference needs a matching training tag.")
        body = entry["applicability"] + " " + entry["content"]
        tactic, key, labels = "advice", key or entry["id"], entry["tags"]
        provenance["seed"] = deepcopy(seed)
    else:
        labels = run["tags"]
        tactic = tactic or ("advice" if lesson else obs["suggested"])
        require(tactic in TACTICS, "Unsupported tactic.")
        require(
            tactic != "advice" or lesson,
            "No specific rule found. Supply --lesson with a short reviewed observation.",
        )
        body = clean(lesson, 800, prose=True) if lesson else GUIDE[tactic]
        key = key or labels[0]
        provenance["author"] = "operator" if lesson or tactic != obs["suggested"] else "reviewer"
    new = dict(
        key=slug(key), version=version, tags=labels, body=body, tactic=tactic, provenance=provenance
    )

    def lines(s):
        return [k + " = " + dump(s[k]) + "\n" for k in ("tags", "tactic", "body")] if s else []

    delta = "".join(
        difflib.unified_diff(lines(old), lines(new), fromfile="active", tofile="candidate")
    )
    require(delta, "No change to the active skill.")
    return {"candidate": new, "diff": delta, "content_hash": digest(new)}
