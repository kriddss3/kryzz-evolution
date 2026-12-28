"""Task execution, one-shot paired comparisons, and explicit promotion."""

from __future__ import annotations

import ast
import difflib
import re
import secrets
import tempfile
from pathlib import Path
from time import monotonic

from . import gamekit, review
from .backends import Backend, request, verify
from .core import (
    Budget,
    clean,
    digest,
    exact,
    now,
    output_path,
    parse,
    read,
    register,
    require,
    signature,
    slug,
    write_new,
)


def uid(prefix):
    return prefix + "-" + secrets.token_hex(5)


def lookup(mapping, key):
    require(key in mapping, "Unknown id in this project. See status.")
    return mapping[key]


def training(data, key):
    for t in data["tasks"]:
        if t["id"] == key and t["split"] == "train":
            return t
    require(False, "Only registered training tasks can be run or reviewed.")


def assess(task, backend, skills, notes, manual=None, *, learning=False):
    budget = backend.budget
    budget.start()
    start = monotonic()
    public, prompt = request(task, skills, notes, budget)
    if manual is not None:
        code = manual
        usage = dict(input_tokens=None, output_tokens=None, cached_input_tokens=None, cost_usd=None)
    else:
        with tempfile.TemporaryDirectory(prefix="kryzz-agent-") as wd:
            code, usage = backend.produce(public, prompt, wd)
    generated = monotonic()
    passed = verify(task, code, budget)
    budget.check()
    result = dict(
        passed=all(passed),
        checks=passed,
        prompt_sha256=digest(prompt),
        code_sha256=digest(code),
        source_sha256=digest(task["source"]),
        used=[s["key"] + "@" + str(s["version"]) for s in public["references"]],
        metrics=dict(
            **usage,
            prompt_bytes=len(prompt.encode()),
            output_bytes=len(code.encode()),
            generate_ms=None if manual is not None else round(1000 * (generated - start), 2),
            check_ms=round(1000 * (monotonic() - generated), 2),
        ),
    )
    if learning:
        result.update(
            task=task["id"], tags=task["tags"], observation=review.observation(task, code, passed)
        )
    return result, code


def excerpt(path, function):
    """Explicit selection of one top-level function from a local, operator-chosen file."""
    p = Path(path)
    require(
        p.suffix == ".py" and re.fullmatch("[A-Za-z0-9_-]+[.]py", p.name), "Choose a plain .py file."
    )
    text = read(p, 256000).decode("utf-8").replace("\r\n", "\n")
    tree = ast.parse(text)
    matches = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == function]
    require(
        len(matches) == 1 and not matches[0].decorator_list,
        "Select one undecorated top-level function.",
    )
    n = matches[0]
    lines = text.splitlines(keepends=True)
    source = "".join(lines[n.lineno - 1 : n.end_lineno])
    signature(source)
    return source, lines, n.lineno - 1, n.end_lineno


def patch(task, code, against=None):
    name = signature(task["source"])[0]
    filename = name + ".py"
    source = task["source"].rstrip("\n") + "\n"
    before, after = source.splitlines(True), (code.rstrip("\n") + "\n").splitlines(True)
    if against:
        filename = Path(against).name
        current, before, first, last = excerpt(against, name)
        require(
            current.rstrip("\n") + "\n" == source,
            "The selected function has changed since registration.",
        )
        after = before[:first] + after + before[last:]
    # Zero surrounding lines prevent unrelated project context leaking into an export.
    return "".join(difflib.unified_diff(before, after, "a/" + filename, "b/" + filename, n=0))


def run(project, path, key, backend, *, out=None, against=None, ticket=None, manual=None, card=None):
    project.check()
    data, row = register(project, path)
    t = training(data, key)
    skills, notes, context = project.active(), project.data["notes"], project.context()
    if card:
        require(
            backend.kind == "manual",
            "Private cards require manual handoff or an explicit private pilot.",
        )
        skills = gamekit.contextual(project, card, t, backend.budget.config["skill_tokens"])
        notes = []  # do not combine private reviewed context with unrelated project notes
    if backend.kind == "manual" and ticket is None:
        require(out and not against, "Use --out request.json for manual handoff.")
        _, prompt = request(t, skills, notes, backend.budget)
        tid = uid("m")
        project.data["tickets"][tid] = dict(
            suite=data["id"],
            task=key,
            context=context,
            config=backend.config,
            prompt=digest(prompt),
            card=card,
            at=now(),
        )
        write_new(
            out,
            {
                "ticket": tid,
                "prompt": prompt,
                "response_format": {"ticket": tid, "code": "REPLACE with the full function"},
            },
            ".json",
        )
        project.save("manual-export", tid)
        return {"ticket": tid, "task": key, "state": "awaiting-result"}
    if out:
        output_path(out, ".diff")
    require(not against or out, "Use --out FILE.diff with --against.")
    if against:
        patch(t, t["source"], against)  # check for stale input before a potentially live request
    result, code = assess(t, backend, skills, notes, manual, learning=True)
    rid = uid("r")
    result.update(
        id=rid,
        suite=data["id"],
        trusted_sha256=row["sha256"],
        context=context,
        config=backend.config,
        at=now(),
    )
    if ticket:
        issued = project.data["tickets"].pop(ticket)
        require(
            issued["prompt"] == result["prompt_sha256"] and issued["context"] == context,
            "Manual result no longer matches its context.",
        )
        result["ticket"] = ticket
        if card:
            result["private_card"] = card
    delta = patch(t, code, against) if out else None
    project.data["runs"][rid] = result
    project.save("checked", rid)
    if out:
        write_new(out, delta, ".diff")
    return result


def result_import(project, path, answer, *, out=None, against=None):
    data = parse(read(answer, 32000).decode("utf-8-sig"))
    exact(data, "ticket code")
    ticket = slug(data["ticket"])
    row = lookup(project.data["tickets"], ticket)
    require(row["context"] == project.context(), "Manual request expired after context changed.")
    require(row["suite"] == register(project, path)[0]["id"], "Wrong suite for this ticket.")
    config = row["config"]["budget"]
    budget = Budget(
        project,
        calls=config["calls"],
        seconds=config["seconds"],
        tokens=config["model_tokens"],
        skill_tokens=config["skill_tokens"],
    )
    return run(
        project,
        path,
        row["task"],
        Backend("manual", budget),
        out=out,
        against=against,
        ticket=ticket,
        manual=clean(data["code"], 4096),
        card=row.get("card"),
    )


def review_run(project, rid, *, key=None, lesson=None, tactic=None, seed=None):
    project.check()
    d = project.data
    checked = lookup(d["runs"], rid)
    require(
        not checked.get("private_card"),
        "A private card handoff is for inspection only. Run independent training for proposals.",
    )
    require(checked["context"] == project.context(), "Re-run the task under the current context.")
    ref = lookup(d["seeds"], seed) if seed else None
    key = slug(key or seed or checked["tags"][0])
    old = project.active().get(key)
    v = len(d["versions"].get(key, [])) + 1
    proposal = review.propose(checked, old, v, key=key, lesson=lesson, tactic=tactic, seed=ref)
    pid = uid("p")
    proposal.update(
        id=pid,
        state="proposed",
        context=project.context(),
        suite=checked["suite"],
        at=now(),
        base_version=old["version"] if old else 0,
    )
    d["proposals"][pid] = proposal
    project.save("proposed", pid)
    return proposal


def pair_stats(pairs):
    report = {
        "tasks": len(pairs),
        "old_pass": 0,
        "new_pass": 0,
        "wins": [],
        "regressions": [],
        "lost_checks": [],
        "protected_failures": [],
        "gained_checks": 0,
    }
    for pair in pairs:
        old, new, task = pair["old"], pair["new"], pair["task"]
        a, b = old["passed"], new["passed"]
        report["old_pass"] += int(a)
        report["new_pass"] += int(b)
        if b and not a:
            report["wins"].append(task)
        if a and not b:
            report["regressions"].append(task)
        if pair["protected"] and not b:
            report["protected_failures"].append(task)
        for index, (left, right) in enumerate(zip(old["checks"], new["checks"], strict=True)):
            if left and not right:
                report["lost_checks"].append([task, index])
            if right and not left:
                report["gained_checks"] += 1
    report["safe"] = not (
        report["lost_checks"] or report["protected_failures"] or report["regressions"]
    )
    report["improved"] = report["safe"] and report["new_pass"] > report["old_pass"]
    return report


def totals(pairs):
    fields = (
        "input_tokens",
        "cached_input_tokens",
        "output_tokens",
        "cost_usd",
        "generate_ms",
        "check_ms",
        "prompt_bytes",
        "output_bytes",
    )

    def total(arm, key):
        values = [p[arm]["metrics"][key] for p in pairs]
        return None if None in values else round(sum(values), 3)

    return {arm: {key: total(arm, key) for key in fields} for arm in ("old", "new")}


def evaluate(split, tasks, backend, old, new, notes):
    pairs = []
    for i, task in enumerate(tasks):
        # Counterbalance order. No answer, check or prior arm's output enters a request.
        label = "blind-" + str(i + 1) if split == "holdout" else task["id"]
        pair = {
            "task": label,
            "protected": task["protected"],
            "config_sha256": digest(backend.config),
            "task_sha256": digest(task),
            "order": ["new", "old"] if i % 2 else ["old", "new"],
        }
        for arm in pair["order"]:
            result, _ = assess(task, backend, old if arm == "old" else new, notes)
            pair[arm] = result
        pairs.append(pair)
    return dict(summary=pair_stats(pairs), pairs=pairs, metrics=totals(pairs))


def current(project, pid, state):
    proposal = lookup(project.data["proposals"], pid)
    require(proposal["state"] == state, "Proposal is not in the required state.")
    require(proposal["context"] == project.context(), "Context changed. Review fresh evidence.")
    require(proposal["content_hash"] == digest(proposal["candidate"]), "Skill changed since review.")
    skill = proposal["candidate"]
    require(
        skill["version"] == len(project.data["versions"].get(skill["key"], [])) + 1,
        "Version history changed. Review a new run.",
    )
    return proposal


def evolve(project, path, pid, backend):
    d, budget = project.data, backend.budget
    require(backend.kind != "manual", "Manual arms cannot establish matched generation settings.")
    p = current(project, pid, "proposed")
    suite, saved = register(project, path)
    require(suite["id"] == p["suite"] and saved["holdout"] == "sealed", "Wrong or spent suite.")
    split = {
        s: [t for t in suite["tasks"] if t["split"] == s] for s in ("train", "validation", "holdout")
    }
    for s in ("validation", "holdout"):
        require(
            any(t["protected"] for t in split[s]) and any(not t["protected"] for t in split[s]),
            "Each evaluation split needs a protected task and an ordinary task.",
        )
    # Burn the final split before use, even if interrupted. Repackaging cases cannot replenish it.
    final = [digest(["args", c["args"]]) for t in split["holdout"] for c in t["checks"]]
    require(
        not set(final).intersection(d["spent"]), "Holdout input already consumed by an earlier suite."
    )
    old, candidate = project.active(), p["candidate"]
    # Keep prior protection sticky across new suites. Never recycle any final case.
    required = {
        pair["task_sha256"]
        for active in old.values()
        for pair in d["proposals"][active["promotion"]]["evidence"]["validation"]["pairs"]
        if pair["protected"]
    }
    present = {digest(t) for t in split["validation"] if t["protected"]}
    require(
        required <= present, "Carry forward protected validation tasks from active skill versions."
    )
    new = {**old, candidate["key"]: candidate}
    if "seed" in candidate["provenance"]:
        require(
            backend.kind == "codex",
            "Reference-only advice requires a text-aware backend for evaluation.",
        )
    if backend.kind in ("fixture", "repair"):
        require(candidate["tactic"] != "advice", "Offline edits require an enumerated tactic.")
        require(
            candidate["body"] == review.GUIDE[candidate["tactic"]],
            "Custom prose needs a text-aware backend for evaluation.",
        )
    ident = candidate["key"] + "@" + str(candidate["version"])
    # Avoid attributing an unrelated stochastic win to a skill that was never retrieved.
    for split_name, tasks in split.items():
        eligible = [
            t
            for t in tasks
            if (
                t["id"] == candidate["provenance"]["task"]
                if split_name == "train"
                else not t["protected"]
            )
        ]
        require(
            any(
                any(
                    r["key"] == candidate["key"]
                    for r in request(t, new, d["notes"], budget)[0]["references"]
                )
                for t in eligible
            ),
            "No matching candidate within the context budget for every required split.",
        )
    budget.check(2 * len(suite["tasks"]))
    p.update(state="evaluating", config=backend.config, evidence={}, trusted_sha256=saved["sha256"])
    project.save("evaluation-started", pid)
    for s, tasks in split.items():
        budget.check()
        if s == "holdout":
            saved["holdout"] = "spent"
            d["spent"].extend(final)
            project.save("holdout-opened", pid)
        report = evaluate(s, tasks, backend, old, new, d["notes"])
        p["evidence"][s] = report
        enough = report["summary"]["safe" if s == "train" else "improved"]
        enough &= all(
            ident in q["new"]["used"]
            for q in report["pairs"]
            if q["new"]["passed"] and not q["old"]["passed"]
        )
        if s == "train":
            source = candidate["provenance"]["task"]
            enough &= all(q["new"]["passed"] for q in report["pairs"] if q["task"] == source)
        if s != "train" and not enough:
            p.update(state="rejected", reason=s + " gate")
            project.save("gate-rejected", pid)
            return p
        if s == "train":
            p["training_ok"] = enough
        if s == "validation" and not p["training_ok"]:
            p.update(state="rejected", reason="training gate")
            project.save("gate-rejected", pid)
            return p
        project.save("scored-" + s, pid)
    budget.check()
    p.update(
        state="eligible", evidence_hash=digest([p["evidence"], p["config"], p["trusted_sha256"]])
    )
    project.save("eligible", pid)
    return p


def approve(project, pid):
    project.check()
    p = current(project, pid, "eligible")
    require(
        p["evidence_hash"] == digest([p["evidence"], p["config"], p["trusted_sha256"]])
        and p["training_ok"]
        and project.data["suites"][p["suite"]]["holdout"] == "spent",
        "Incomplete or altered evidence.",
    )
    ident = p["candidate"]["key"] + "@" + str(p["candidate"]["version"])
    for split in ("train", "validation", "holdout"):
        comparison = p["evidence"][split]
        stats = pair_stats(comparison["pairs"])
        require(
            stats == comparison["summary"]
            and stats["safe" if split == "train" else "improved"]
            and all(pair["config_sha256"] == digest(p["config"]) for pair in comparison["pairs"])
            and all(
                ident in pair["new"]["used"]
                for pair in comparison["pairs"]
                if pair["new"]["passed"] and not pair["old"]["passed"]
            ),
            "Paired gate no longer holds.",
        )
    skill = p["candidate"]
    key = skill["key"]
    versions = project.data["versions"].setdefault(key, [])
    require(skill["version"] == len(versions) + 1, "Stale skill version.")
    versions.append(dict(skill, promotion=pid, approved_at=now()))
    project.data["active"][key] = skill["version"]
    p["state"] = "approved"
    project.save("approved", pid)
    return {"state": "approved", "key": key, "version": skill["version"], "proposal": pid}


def reject(project, pid):
    row = lookup(project.data["proposals"], pid)
    require(row["state"] in ("proposed", "evaluating", "eligible"), "Already resolved.")
    row.update(state="rejected", reason="operator")
    project.save("rejected", pid)
    return {"state": "rejected", "proposal": pid}


def rollback(project, key, version=None):
    project.check()
    d = project.data
    active = lookup(d["active"], key)
    target = active - 1 if version is None else version
    require(0 <= target < active, "Choose a prior approved version or 0 to deactivate.")
    d["active"][key] = target
    project.save("rollback", key + "@" + str(target))
    return {"key": key, "previous": active, "active": target}


def benchmark(project, path, pid, backend):
    """Small validation-only pilot. Never opens final data or changes promotion state."""
    project.check()
    p = current(project, pid, "proposed")
    data, saved = register(project, path)
    require(data["id"] == p["suite"] and saved["holdout"] == "sealed", "Wrong or spent suite.")
    require("pilot" not in p, "This pilot was already opened.")
    tasks = [t for t in data["tasks"] if t["split"] == "validation"]
    require(
        1 <= len(tasks) <= 4 and any(t["protected"] for t in tasks),
        "A pilot needs one to four validation tasks, including a protected task.",
    )
    require(backend.kind != "manual", "Manual arms cannot establish matched settings.")
    budget = backend.budget
    budget.check(2 * len(tasks))
    old, candidate = project.active(), p["candidate"]
    new = {**old, candidate["key"]: candidate}
    require(
        any(
            any(
                r["key"] == candidate["key"]
                for r in request(t, new, project.data["notes"], budget)[0]["references"]
            )
            for t in tasks
        ),
        "No matching candidate in the permitted context.",
    )
    require(
        backend.kind == "codex"
        or (
            candidate["tactic"] != "advice" and candidate["body"] == review.GUIDE[candidate["tactic"]]
        ),
        "Prose needs a text-aware backend.",
    )
    result = {
        "id": pid,
        "state": "pilot-incomplete",
        "config": backend.config,
        "suite": saved["sha256"],
    }
    p["pilot"] = result
    project.save("pilot-opened", pid)
    result["evidence"] = {
        "validation": evaluate("validation", tasks, backend, old, new, project.data["notes"])
    }
    result["state"] = "pilot-only"
    project.save("pilot-finished", pid)
    return result


def card_pilot(project, path, card, backend):
    """Read-only two-arm pilot. There is deliberately no transition to approval."""
    require(backend.kind == "codex", "Private pilots only support the signed-in CLI.")
    project.check()
    suite, saved = register(project, path)
    tasks = [t for t in suite["tasks"] if t["split"] == "validation"]
    require(len(tasks) == 1 and saved["holdout"] == "sealed", "Use one fresh validation task.")
    budget = backend.budget
    budget.check(2)
    new = gamekit.contextual(project, card, tasks[0], budget.config["skill_tokens"])
    key = "g-" + digest([saved["sha256"], card])[:12]
    pilots = project.data.setdefault("card_pilots", {})
    require(key not in pilots, "This suite and card were already opened.")
    report = {
        "id": key,
        "card": card,
        "manifest": gamekit.PIN,
        "suite": saved["sha256"],
        "config": backend.config,
        "state": "pilot-incomplete",
        "at": now(),
    }
    pilots[key] = report
    project.save("card-pilot-opened", key)
    report["evidence"] = {"validation": evaluate("validation", tasks, backend, {}, new, [])}
    report["state"] = "pilot-only"
    project.save("card-pilot-closed", key)
    return report
