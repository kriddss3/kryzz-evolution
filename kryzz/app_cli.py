"""Commands for explicitly selected multi-file app snapshots."""

from . import apps, console, container, exchange, flow, native_box, providers
from . import snapshot as snap
from .core import Budget, Project, require, tags, write_new
from .engine import lookup


def register(add):
    sub = add("app", "Multi-file app workbench. Use app --help for the review workflow.")
    actions = sub.add_subparsers(dest="action", required=True, metavar="action")

    def command(name, desc, *args, out=False):
        child = actions.add_parser(name, help=desc, description=desc)
        for item in args:
            child.add_argument(item)
        if out:
            child.add_argument(
                "--out", required=True, help="New file or directory. Never overwritten."
            )
        return child

    panel = command("panel", "Read the evidence dashboard. Optional bounded refresh.")
    panel.add_argument("--watch", type=int, default=0, metavar="SECONDS")
    panel.add_argument("--width", type=int)
    panel.add_argument("--ascii", action="store_true")
    providers.catalog_options(
        command("providers", "Search provider IDs and credential requirements offline")
    )
    route = command("route", "Set a role, provider and model. No network or credentials.")
    route.add_argument("role", choices=providers.ROLES)
    route.add_argument(
        "provider",
        choices=providers.PROVIDERS,
        metavar="PROVIDER",
        help="Use kryzz providers to find an ID",
    )
    route.add_argument("model", nargs="?")
    route.add_argument("--seconds", type=int, default=60)
    route.add_argument("--tokens", type=int, default=24000)
    route.add_argument("--output", type=int, default=4096)
    route.add_argument("--port", type=int)
    route.add_argument("--endpoint")
    command("routes", "Inspect all three role routes, call ceilings and budget settings")
    command("handoff", "Create manual packet and a separate operator preset", "plan", out=True)
    cycle = command(
        "cycle",
        "One bounded build, Docker verification, critique and proposed lesson",
        "plan",
        out=True,
    )
    cycle.add_argument("--answer")
    cycle.add_argument(
        "--steps", type=int, help="Native builder only. Reserve two to eight model turns."
    )
    cycle.add_argument(
        "--allow-native", action="store_true", help="Authorize a disposable, tool-using native run."
    )
    cycle.add_argument(
        "--references", metavar="REVIEWED_JSON", help="Optional operator-reviewed Parallel results."
    )
    cycle.add_argument(
        "--share-references",
        action="store_true",
        help="Send those research snippets to the chosen builder.",
    )
    command("native-runtime", "Verify and pin a trusted Linux OpenCode image").add_argument(
        "--image", required=True
    )
    command(
        "native-demo",
        "Real isolated CLI with handwritten model responses and Docker grading",
        "workshop",
        out=True,
    )
    events = command("events", "Read sequenced, redacted cycle events for a UI")
    events.add_argument("cycle", nargs="?")
    events.add_argument("--after", type=int, default=0)
    cycle.add_argument("--allow-live", action="store_true")
    cycle.add_argument("--allow-spend", action="store_true")
    cycle.add_argument("--max-calls", type=int, default=1)
    command("runtime", "Verify and pin a trusted local Docker Linux image").add_argument(
        "--image", default=container.DEFAULT_IMAGE
    )
    command(
        "plan", "Freeze owner checks and the explicit source selection", "owner", "source", out=True
    )
    r = command(
        "request",
        "Write manual request JSON, or a live result with explicit opt-in",
        "plan",
        out=True,
    )
    r.add_argument("--card", help="Relevant reviewed GameKit skill for local manual use")
    r.add_argument(
        "--from-project", help="Retrieve approved skill advice only, by explicit project id"
    )
    r.add_argument("--allow-live", action="store_true")
    r.add_argument("--model")
    r.add_argument("--max-tokens", type=int, default=30000)
    command(
        "check",
        "Validate changes, grade in Docker and write a fresh review folder",
        "plan",
        "answer",
        out=True,
    )
    command(
        "approve",
        "Export verified review tree without changing the original",
        "plan",
        "review",
        out=True,
    )
    command(
        "rollback",
        "Export the previous snapshot and mark an approval rolled back",
        "plan",
        "run",
        out=True,
    )
    command("review", "Propose advice from a checked task", "run").add_argument("--lesson")
    command(
        "pair",
        "Freeze four independent manual packets",
        "proposal",
        "validation",
        "holdout",
        out=True,
    )
    s = command(
        "score",
        "Seal and evaluate four replies. Trial-only without attestation.",
        "pair",
        "validation",
        "holdout",
        "answers",
    )
    s.add_argument(
        "--attest-matched",
        action="store_true",
        help="Confirm independently matched model, settings, budget and fresh threads",
    )
    s.add_argument("--model", help="Actual common model label from the four external sessions")
    command("promote", "Activate an eligible, matched lesson", "proposal")
    command("reject", "Reject an unpromoted lesson", "proposal")
    command("revert", "Roll back an approved lesson by one version", "key")
    command("inspect", "Read a stored receipt, plan pin, proposed lesson or skill history", "id")
    command("status", "List plans, tickets, runs, proposals and active app skills")
    command("skills", "Show current app skill text, versions and evidence ids")
    command("search", "Find active app advice for a comma-separated list of tags", "tags")
    command("demo", "Grade two handwritten web patches using real Docker", "workshop", out=True)


def demo(project, workshop, out, budget):
    """Only the named demo project is used. No automatic lesson promotion."""
    d = snap.ledger(project)
    require(
        not d["plans"] and not project.data["notes"],
        "Use a fresh demo project with app runtime pinned.",
    )
    container.runtime(project)
    source = snap.safe_local(workshop)
    dest = snap.fresh(out, source, project.root)
    plan = dest / "plan"
    snap.freeze(project, source / "owner.json", source / "source", plan)
    report = {}
    for name in ["broken", "fixed"]:
        req = apps.ask(project, plan, dest / (name + "-request.json"), budget)
        changes = snap.read_json(source / (name + ".json"))
        answer = dest / (name + "-answer.json")
        write_new(answer, {"ticket": req["id"], "changes": changes}, ".json")
        row = apps.check(project, plan, answer, dest / name, budget)
        require(
            row["passed"] == (name == "fixed"), "Demo expected one failing and one passing patch."
        )
        report[name] = {"run": row["id"], "checks": row["checks"], "passed": row["passed"]}
    proposal = apps.propose(project, report["broken"]["run"])
    accepted = apps.approve(project, plan, dest / "fixed", dest / "accepted")
    restored = apps.rollback(project, plan, accepted["id"], dest / "restored")
    d["demo"] = {"runs": [report["broken"]["run"], report["fixed"]["run"]], "lesson": proposal["id"]}
    project.save("offline-workshop", proposal["id"])
    return dict(
        mode="handwritten patches / Docker verification",
        **report,
        proposal=proposal["id"],
        state=proposal["state"],
        approved=accepted["candidate"],
        restored=restored["source"],
        model_calls=0,
    )


def dispatch(project, a):
    k = a.action
    b = Budget(
        project, calls=1, seconds=300 if k == "score" else 180, tokens=getattr(a, "max_tokens", 30000)
    )
    if k == "panel":
        if a.json:
            return console.snapshot(project)
        return console.show(project, width=a.width, ascii_only=a.ascii, watch=a.watch)
    if k == "route":
        return providers.configure(
            project,
            role=a.role,
            provider=a.provider,
            model=a.model,
            seconds=a.seconds,
            tokens=a.tokens,
            output=a.output,
            port=a.port,
            endpoint=a.endpoint,
        )
    if k == "routes":
        return providers.routes(project)
    if k == "handoff":
        return flow.handoff(project, a.plan, a.out)
    if k == "native-runtime":
        return native_box.bind(project, a.image, b)
    if k == "events":
        return flow.stream(project, a.cycle, a.after)
    if k == "native-demo":
        require(
            not snap.ledger(project)["plans"] and not project.data["notes"],
            "Use a fresh demo project.",
        )
        native_box.runtime(project, True)
        container.runtime(project)
        source = snap.safe_local(a.workshop)
        dest = snap.fresh(a.out, source, project.root)
        plan = dest / "plan"
        snap.freeze(project, source / "owner.json", source / "source", plan)
        changes = snap.read_json(source / "fixed.json")
        m, files = snap.load(project, plan, "work")
        snap.apply(files, m, dict(ticket="fixture", changes=changes), "fixture")
        return flow.cycle(
            project,
            plan,
            dest / "session",
            cap=0,
            steps=6,
            allow_native=True,
            fixture={c["path"]: c["content"] for c in changes},
        )
    if k == "cycle":
        require(
            bool(a.references) == a.share_references,
            "Only share explicitly reviewed reference files.",
        )
        refs = None
        if a.references:
            from .parallel import reviewed

            refs = reviewed(snap.read_json(a.references, 65536))
        return flow.cycle(
            project,
            a.plan,
            a.out,
            answer=a.answer,
            live=a.allow_live,
            spend=a.allow_spend,
            cap=a.max_calls,
            steps=a.steps,
            allow_native=a.allow_native,
            references=refs,
        )
    if k == "runtime":
        return container.bind(project, a.image, b)
    if k == "plan":
        return snap.freeze(project, a.owner, a.source, a.out)
    if k == "request":
        other = Project(a.from_project, a.home) if a.from_project else None
        return apps.ask(
            project,
            a.plan,
            a.out,
            b,
            model=a.model,
            live=a.allow_live,
            card=a.card,
            from_project=other,
        )
    if k == "check":
        return apps.check(project, a.plan, a.answer, a.out, b)
    if k == "approve":
        return apps.approve(project, a.plan, a.review, a.out)
    if k == "rollback":
        return apps.rollback(project, a.plan, a.run, a.out)
    if k == "review":
        return apps.propose(project, a.run, a.lesson)
    if k == "pair":
        return exchange.prepare(project, a.proposal, a.validation, a.holdout, a.out)
    if k == "score":
        return exchange.score(
            project,
            a.pair,
            a.validation,
            a.holdout,
            a.answers,
            b,
            attest=a.attest_matched,
            model=a.model,
        )
    if k == "promote":
        return exchange.promote(project, a.proposal)
    if k == "revert":
        return exchange.revert(project, a.key)
    if k == "inspect":
        return apps.inspect(project, a.id)
    if k == "status":
        return apps.status(project)
    if k == "skills":
        return apps.active(project)
    if k == "search":
        return apps.pick(apps.active(project), {"tags": tags(a.tags.split(","))})
    if k == "reject":
        row = lookup(snap.ledger(project)["proposals"], a.proposal)
        require(row["state"] in ("eligible", "proposed", "measured-only"), "Not a pending lesson.")
        row["state"] = "rejected"
        project.save("app-rejected", a.proposal)
        return {"state": "rejected", "id": a.proposal}
    if k == "demo":
        return demo(project, a.workshop, a.out, b)
    raise AssertionError("unhandled project action")


def render(a, r, color):
    k = a.action
    if k in ("status", "check", "plan", "demo", "request", "review", "pair", "runtime", "score"):
        print(color("KRYZZ  /  APP    " + k.upper()))
    if k == "native-runtime":
        print(color("KRYZZ  /  NATIVE RUNTIME"))
        print(
            f"  {r['cli']}   /   "
            + (
                "verified live limits"
                if r["live_supported"]
                else "offline fixture only, cgroup quotas unavailable"
            )
        )
        print(f"  Pinned   {r['image']}")
    elif k == "events":
        print(color(f"  {r['cycle']}  /  {r['state'].upper()}"))
        for e in r["events"]:
            print(
                " ",
                e["seq"],
                e["stage"],
                e["kind"],
                e.get("tool", ""),
                e.get("target", ""),
                e.get("status", ""),
            )
    elif k == "native-demo":
        proof = r["proof"]["build"]
        print(color("KRYZZ  /  OPENCODE   OFFLINE FIXTURE"))
        print(
            f"  {r['id']}   {proof['cli']}   {proof['steps']} steps   {proof['tool_calls']} tools   0 live calls"
        )
        for e in r["events"]:
            if e["kind"] == "tool":
                print(f"  {e['turn']:02}   {e['tool']:<8} {e['target']:<24} {e['status']}")
            if e["kind"] == "verdict":
                print(f"  Docker   {sum(e['checks'].values())}/{len(e['checks'])}   {r['run']}")
        print(f"  Review   {a.out}/session/review/candidate.diff")
    elif k == "runtime":
        print(f"  Docker ready     Node {r['proof']['version']}    UID {r['proof']['uid']}")
        print(f"  Pinned   {r['image']}")
    elif k in ("route", "routes"):
        print(
            color(
                "  ROLE        PROVIDER      MODEL                         SECONDS    IN+OUT / OUTPUT"
            )
        )
        for item in [r] if k == "route" else r.values():
            local = item["provider"] not in providers.LIVE
            limits = (
                "  manual"
                if item["provider"] in providers.HANDOFF
                else "  no model"
                if local
                else f"{item['seconds']:>7}    {item['tokens']:>6} / {item['output']}"
            )
            print(f"  {item['role']:<12}{item['provider']:<14}{item['model']:<30}{limits}")
        print("  Native requires explicit step and call limits. Setup makes no calls.")
    elif k == "cycle":
        print(
            color("  " + r["id"] + "    " + ("PASS" if r["passed"] else "FAIL") + "    " + r["run"])
        )
        for role, p in r["routes"].items():
            print(f"  {role:<12} {p['provider']}  /  {p['model']}")
        print(
            f"  {r['attempts']} model invocations    Pending lesson {r['proposal']}    {a.out}/review/candidate.diff"
        )
    elif k == "plan":
        print(f"  {r['id']}    {r['files']} files    {r['split']}")
        for i, step in enumerate(r["steps"], 1):
            print(f"  {i}. {step}")
        print("  Edit scope   " + ", ".join(r["editable"]))
    elif k == "check":
        print(
            color(f"  {r['id']}    " + ("PASS" if r["passed"] else "FAIL"), 32 if r["passed"] else 33)
        )
        for test, ok in r["checks"].items():
            print("  " + ("PASS   " if ok else "FAIL   ") + test)
        print(f"  Review   {a.out}/candidate.diff    {a.out}/report.json")
    elif k == "request":
        print(f"  {r['id']}   {r['backend']}    {a.out}")
        print("  Skills   " + (", ".join(r["used"]) or "none"))
    elif k == "demo":
        for name in ["broken", "fixed"]:
            checks = r[name]["checks"]
            print(f"  {name:<8} {sum(checks.values())}/{len(checks)} checks    {r[name]['run']}")
        print(f"  Docker checked both handwritten patches. Accepted and restored copies in {a.out}.")
        print(f"  Pending lesson    {r['proposal']}     Model calls 0")
    elif k == "review":
        print(f"  {r['id']}    {r['state']}\n" + r["diff"])
    elif k == "pair":
        print(f"  {r['id']}    {len(r['packets'])} individual packets in {a.out}")
        print("  Give just one packet to each fresh thread. Keep the owner plans private.")
    elif k == "score":
        print(f"  {r['id']}   {r['state']}")
        for split, s in r["results"].items():
            print(
                f"  {split:<11}  baseline {int(s['arms']['baseline']['passed'])}/1    "
                f"candidate {int(s['arms']['candidate']['passed'])}/1    "
                f"gained {len(s['gained'])}    lost {len(s['lost'])}"
            )
    elif k == "status":
        print("  Runtime    " + ("pinned" if r["runtime"] else "offline planning only"))
        for field in ("plans", "pending", "runs", "proposals", "pairs", "active", "cycles"):
            values = r[field]
            items = (
                [str(k) + " (" + str(v) + ")" for k, v in values.items()]
                if isinstance(values, dict)
                else values
            )
            print(f"  {field:10} " + (", ".join(items) or "none"))
    else:
        import json

        print(json.dumps(r, indent=2))
