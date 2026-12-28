"""Blind four-packet exchanges. Manual provider settings require an operator attestation."""

from . import apps, container
from . import snapshot as snap
from .core import clean, digest, require, slug
from .engine import lookup

PROFILE = {
    "backend": "manual",
    "provider": "Codex cloud thread",
    "model": "same pinned model on all four",
    "effort": "same reasoning setting",
    "max_invocations": 1,
    "max_files": 12,
    "max_changed_bytes": snap.MAX_BYTES,
    "tools": "none",
    "wall_seconds": 300,
    "response_token_limit": 6000,
}
SAMPLE = {
    "key": "quantity",
    "version": 1,
    "tags": ["quantity", "browser"],
    "body": apps.GUIDES["bounds"],
}


def verify_routing(project, p):
    if p.get("cycle"):
        c = lookup(snap.ledger(project)["cycles"], p["cycle"])
        require(
            c.get("run") == p["run"] and p["routing_sha256"] == digest(c["proof"]),
            "Changed routing evidence.",
        )


def proposal(project, key):
    if key == "sample":
        return SAMPLE
    p = lookup(snap.ledger(project)["proposals"], key)
    require(
        p["state"] == "proposed"
        and p["context"] == apps.context(project)
        and p["skill_hash"] == digest(p["skill"]),
        "Proposal closed, changed or stale.",
    )
    verify_routing(project, p)
    return p["skill"]


def prepare(project, pid, validation, holdout, out):
    project.check()
    d = snap.ledger(project)
    skill = proposal(project, pid)
    old = {} if pid == "sample" else apps.active(project)
    notes = [] if pid == "sample" else project.data["notes"]
    new = {**old, skill["key"]: skill}
    plans = [snap.load(project, validation, "validation"), snap.load(project, holdout, "holdout")]
    claims = set().union(*(snap.fingerprints(m, f) for m, f in plans))
    require(claims.isdisjoint(d["spent"]), "These blind tasks or cases are already reserved.")
    packets = {}
    mapping = {}
    for index, (m, files) in enumerate(plans):
        snap.guard_output(project, [validation, holdout][index], m, out)
        old_hints = apps.pick(old, m)
        new_hints = apps.pick(new, m)
        require(
            skill in new_hints and old_hints != new_hints,
            "Candidate must match both tasks within the budget.",
        )
        for arm, hints in (("baseline", old_hints), ("candidate", new_hints)):
            ticket = "job-" + digest([files, m["goal"], m["steps"], hints, notes, PROFILE])[:16]
            packets[ticket] = apps.packet(m, files, ticket, notes, hints, PROFILE)
            mapping[ticket] = dict(
                arm=arm,
                split=m["split"],
                manifest=digest(m),
                source=digest(files),
                request=digest(packets[ticket]),
            )
    require(len(packets) == 4, "Use two distinct tasks.")
    key = "pair-" + digest(mapping)[:12]
    target = snap.fresh(out)
    for ticket, job in sorted(packets.items()):
        snap.emit(target, ticket + ".json", job)
    report = dict(
        id=key,
        proposal=pid,
        skill=digest(skill),
        state="awaiting",
        mapping=mapping,
        profile=PROFILE,
        context=apps.context(project),
    )
    d["pairs"][key] = report
    for fingerprint in claims:
        d["spent"][fingerprint] = key
    project.save("blind-tasks-reserved", key)
    return {"id": key, "packets": sorted(packets), "state": "awaiting", "profile": PROFILE}


def score(project, key, validation, holdout, answers, budget, *, attest=False, model=None):
    project.check()
    d = snap.ledger(project)
    pair = lookup(d["pairs"], key)
    require(
        pair["state"] == "awaiting"
        and pair["context"] == apps.context(project)
        and pair["skill"] == digest(proposal(project, pair["proposal"])),
        "Pair is stale or consumed.",
    )
    if attest:
        require(model, "Record the common operator-verified model label.")
        clean(model, 60, prose=True)
    plans = {
        "validation": snap.load(project, validation, "validation"),
        "holdout": snap.load(project, holdout, "holdout"),
    }
    directory = snap.safe_local(answers)
    snap.exact_tree(directory, {ticket + ".json" for ticket in pair["mapping"]})
    frozen = {}
    for ticket, meta in pair["mapping"].items():
        m, files = plans[meta["split"]]
        require(
            digest(m) == meta["manifest"] and digest(files) == meta["source"], "Wrong paired task."
        )
        response = snap.read_json(directory / (ticket + ".json"))
        frozen[ticket] = snap.apply(files, m, response, ticket)
    image = container.runtime(project)
    container.probe(image, budget)
    # Commit all responses before grading so a failed evaluation cannot be selectively replayed.
    pair.update(
        state="incomplete",
        runtime=image,
        answers={k: digest(f) for k, f in frozen.items()},
        operator_attested=bool(attest),
        model_label=model if attest else None,
        external_usage={"tokens": None, "cost_usd": None, "generation_ms": None},
    )
    project.save("blind-responses-sealed", key)
    results = {}
    for split in ("validation", "holdout"):
        m, _ = plans[split]
        arms = {}
        for ticket, meta in sorted(pair["mapping"].items()):
            if meta["split"] == split:
                arms[meta["arm"]] = container.grade(project, m, frozen[ticket], budget)
        a, b = arms["baseline"], arms["candidate"]
        lost = [k for k in a["checks"] if a["checks"][k] and not b["checks"][k]]
        gains = [k for k in a["checks"] if not a["checks"][k] and b["checks"][k]]
        protected = [c["id"] for c in m["checks"] if c["protected"] and not b["checks"][c["id"]]]
        results[split] = dict(
            arms=arms,
            gained=gains,
            lost=lost,
            protected_failures=protected,
            improved=bool(not a["passed"] and b["passed"] and gains and not lost and not protected),
        )
    ok = all(r["improved"] for r in results.values())
    decision = (
        "measured-only"
        if not attest or pair["proposal"] == "sample"
        else "eligible"
        if ok
        else "rejected"
    )
    budget.check()
    pair.update(state=decision, results=results)
    pair["evidence_sha256"] = digest(pair)
    if pair["proposal"] != "sample":
        p = d["proposals"][pair["proposal"]]
        p.update(state=decision, pair=key)
    project.save("app-pair-scored", key)
    return {
        "id": key,
        "state": decision,
        "results": results,
        "operator_attested": attest,
        "model": pair["model_label"],
    }


def promote(project, pid):
    project.check()
    d = snap.ledger(project)
    p = lookup(d["proposals"], pid)
    require(
        p["state"] == "eligible" and p["context"] == apps.context(project),
        "No eligible current proposal.",
    )
    verify_routing(project, p)
    pair = lookup(d["pairs"], p["pair"])
    require(
        pair["proposal"] == pid
        and pair["state"] == "eligible"
        and pair["operator_attested"]
        and pair["evidence_sha256"]
        == digest({k: v for k, v in pair.items() if k != "evidence_sha256"})
        and pair["runtime"] == container.runtime(project)
        and all(pair["results"][k]["improved"] for k in ("validation", "holdout")),
        "Missing matched evidence or protected regression.",
    )
    s = p["skill"]
    history = d["versions"].setdefault(s["key"], [])
    require(
        digest(s) == pair["skill"] == p["skill_hash"] and s["version"] == len(history) + 1,
        "Stale lesson.",
    )
    history.append(dict(s, proposal=pid, provenance=p["run"], evidence=p["pair"]))
    d["active"][s["key"]] = s["version"]
    p["state"] = "promoted"
    project.save("app-skill-promoted", pid)
    return history[-1]


def revert(project, key):
    project.check()
    d = snap.ledger(project)
    value = lookup(d["active"], slug(key))
    require(value > 0, "Skill already disabled.")
    d["active"][key] = value - 1
    project.save("app-skill-reverted", key)
    return {"key": key, "version": value - 1}
