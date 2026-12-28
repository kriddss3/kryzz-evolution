"""Small terminal workbench and scriptable entry point."""

from __future__ import annotations

import argparse
import json
import shlex
import sqlite3
import subprocess
import sys

from . import __version__, app_cli, console, desktop, engine, gamekit, parallel, providers, seed
from .backends import TACTICS, Backend, retrieve
from .core import Blocked, Budget, Project, digest, register, require, slug, tags
from .demo import demo, summaries


def backend_args(p, comparison=False):
    choices = ["repair", "fixture", "codex"] + ([] if comparison else ["manual"])
    p.add_argument("--backend", default="repair", choices=choices)
    p.add_argument("--model", help="Explicit ChatGPT Codex model id")
    p.add_argument(
        "--allow-live", action="store_true", help="Authorize sending this batch to signed-in Codex"
    )
    p.add_argument(
        "--max-calls", type=int, default=16 if comparison else 1, help="Arm invocations, 1 to 48"
    )
    p.add_argument("--seconds", type=int, default=180, help="Batch wall limit, 1 to 1800")
    p.add_argument("--max-tokens", type=int, default=60000, help="Stop on excess reported usage")
    p.add_argument(
        "--skill-tokens", type=int, default=512, help="Conservative byte cap on skill context"
    )


def patch_args(p):
    p.add_argument("--out", help="New .diff file or manual request .json")
    p.add_argument("--against", help="Optional .py module with the same source for a reviewable diff")


class SafeParser(argparse.ArgumentParser):
    def error(self, message):
        self.print_usage(sys.stderr)
        self.exit(2, "Invalid arguments. Use --help. Values suppressed for privacy.\n")


def parser():
    p = SafeParser(
        prog="kryzz", description="Kryzz Evolution  /  Local coding and evidence-gated skills"
    )
    p.add_argument("--home", help="Private state root (default KRYZZ_HOME or ~/.kryzz-evolution)")
    p.add_argument("--project", "-p", help="Local project id, e.g. inventory")
    p.add_argument("--json", action="store_true", help="Full machine-readable results")
    p.add_argument("--version", action="version", version=__version__)
    commands = p.add_subparsers(dest="cmd", metavar="command")

    def add(name, desc, *args):
        sub = commands.add_parser(name, help=desc, description=desc)
        for item in args:
            sub.add_argument(item)
        return sub

    app_cli.register(add)
    parallel.register(add)
    providers.catalog_options(
        add("providers", "Search available services and read setup requirements offline")
    )
    add("demo", "Fresh offline fixture with rejected change and verified restart")
    add("shell", "Interactive terminal for a project")
    sub = add("desktop", "Open the separately installed Rust companion. Use --check to inspect.")
    sub.add_argument(
        "--executable",
        metavar="FULL_PATH",
        help="Trusted absolute local path to the desktop executable",
    )
    sub.add_argument(
        "--check",
        action="store_true",
        help="Check the executable and optional version marker without launching",
    )
    add("status", "Project dashboard and recent decisions")
    add("task", "Pin an operator-reviewed task suite and checker", "suite")
    add("extract", "Read a single top-level Python function as JSON", "file", "function")
    sub = add("run", "Work on one training task and run trusted checks", "suite", "task")
    backend_args(sub)
    sub.add_argument("--card", help="One relevant reviewed GameKit skill for a manual request only")
    patch_args(sub)
    sub = add("review", "Draft a skill from a verified run", "run")
    sub.add_argument("--key", help="Skill to create or revise")
    opts = sub.add_mutually_exclusive_group()
    opts.add_argument("--lesson", help="Short operator-authored observation")
    opts.add_argument("--tactic", choices=TACTICS, help="Override the reviewer's suggested tactic")
    opts.add_argument("--seed", help="Reviewed reference candidate id")
    sub = add(
        "evolve", "Pair both arms and open the final set only after validation", "suite", "proposal"
    )
    backend_args(sub, True)
    sub = add(
        "benchmark", "Validation pilot only, up to four pairs. Never promotes.", "suite", "proposal"
    )
    backend_args(sub, True)
    sub.set_defaults(max_calls=8)
    sub = add(
        "gamekit-pilot",
        "One private validation pair with and without a reviewed card",
        "suite",
        "card",
    )
    backend_args(sub, True)
    sub.set_defaults(backend="codex", max_calls=2, skill_tokens=1800)
    sub.add_argument(
        "--share-private-card",
        action="store_true",
        help="Allow this one private skill in the Codex comparison",
    )
    add("inspect", "Show a run, proposal, ticket, seed, or approved skill history", "id")
    add("approve", "Promote an eligible proposal", "proposal")
    add("reject", "Close an outstanding proposal", "proposal")
    add("rollback", "Return to a prior approved skill or 0 to disable", "key").add_argument(
        "--to", type=int
    )
    add("remember", "Add a bounded project convention", "text")
    add("forget", "Remove a convention by its 1-based position", "index")
    add("skills", "List versions, active pointers and reference candidates")
    sub = add("search", "Search by exact task tags")
    sub.add_argument("tags", nargs="+")
    sub.add_argument("--skill-tokens", type=int)
    sub.add_argument(
        "--gamekit",
        action="store_true",
        help="Search the reviewed namespace using keywords or phrases",
    )
    sub.add_argument("--candidates", action="store_true", help="Search inactive, reviewed references")
    sub = add("import", "Import a manual answer or an independently audited seed manifest")
    actions = sub.add_subparsers(dest="kind", required=True)
    answer = actions.add_parser("result", help="Verify one outstanding ticket")
    answer.add_argument("suite")
    answer.add_argument("file")
    patch_args(answer)
    manifest = actions.add_parser(
        "seed", help="Quarantine by default. Requires independent audit hash"
    )
    manifest.add_argument("file")
    manifest.add_argument("--pin", help="Trusted package SHA-256 received from reviewer")
    private = actions.add_parser("gamekit", help="Verify and import the pinned reviewed JSONL")
    private.add_argument("file")
    add("stop", "Stop pending jobs for this project and block new runs")
    add("resume", "Remove the stop marker after inspection")
    return p


def dashboard(project):
    d = project.data
    return dict(
        project=project.name,
        stopped=project.stopfile.exists(),
        state_dir=str(project.root),
        notes=d["notes"],
        suites={k: {**v} for k, v in d["suites"].items()},
        runs=[{k: r[k] for k in ("id", "task", "passed", "used")} for r in list(d["runs"].values())],
        proposals={
            k: dict(state=v["state"], key=v["candidate"]["key"]) for k, v in d["proposals"].items()
        },
        active=d["active"],
        tickets=list(d["tickets"]),
        seed_candidates=len(d["seeds"]),
        gamekit=gamekit.overview(project),
        quarantine=len(d["quarantine"]),
        recent=d["audit"][-10:],
    )


def dispatch(a):
    cmd = a.cmd or "shell"
    if cmd == "research":
        return parallel.run(a)
    if cmd == "desktop":
        return desktop.launch(a.executable, check=a.check)
    if cmd == "providers" or (cmd == "app" and a.action == "providers"):
        return providers.directory(a.query, role=a.role, via=a.via, new=a.new)
    if cmd == "demo":
        return demo(a.home, a.project)
    if cmd == "extract":
        return {"source": engine.excerpt(a.file, a.function)[0]}
    require(a.project or cmd == "shell", "Choose a project with --project NAME before the command.")
    if cmd == "shell":
        return shell(a.home, a.project or "local")
    project = Project(a.project, a.home)
    d = project.data
    if cmd == "app":
        return app_cli.dispatch(project, a)
    if cmd == "status":
        return dashboard(project)
    if cmd == "task":
        data, row = register(project, a.suite, create=True)
        return dict(id=data["id"], **row)
    if cmd in ("run", "evolve", "benchmark", "gamekit-pilot"):
        if cmd == "gamekit-pilot":
            require(
                a.share_private_card and a.backend == "codex" and a.allow_live,
                "Private pilot requires --allow-live and --share-private-card with signed-in Codex.",
            )
        budget = Budget(
            project,
            calls=a.max_calls,
            seconds=a.seconds,
            tokens=a.max_tokens,
            skill_tokens=a.skill_tokens,
        )
        backend = Backend(a.backend, budget, model=a.model, allow_live=a.allow_live)
        if cmd == "run":
            require(not a.against or a.out, "Use --out FILE.diff with --against.")
            return engine.run(
                project, a.suite, a.task, backend, out=a.out, against=a.against, card=a.card
            )
        if cmd == "gamekit-pilot":
            return engine.card_pilot(project, a.suite, a.card, backend)
        if cmd == "benchmark":
            return engine.benchmark(project, a.suite, a.proposal, backend)
        return engine.evolve(project, a.suite, a.proposal, backend)
    if cmd == "review":
        return engine.review_run(
            project, a.run, key=a.key, lesson=a.lesson, tactic=a.tactic, seed=a.seed
        )
    if cmd == "inspect":
        if a.id.startswith("gamekit/"):
            return engine.lookup(gamekit.records(project), a.id.split("/", 1)[1])
        if a.id in d.get("card_pilots", {}):
            return d["card_pilots"][a.id]
        for table in ("runs", "proposals", "tickets", "versions", "seeds", "quarantine", "suites"):
            if a.id in d[table]:
                return d[table][a.id]
        raise Blocked("Unknown id. Use status.")
    if cmd == "approve":
        return engine.approve(project, a.proposal)
    if cmd == "reject":
        return engine.reject(project, a.proposal)
    if cmd == "rollback":
        return engine.rollback(project, a.key, a.to)
    if cmd == "remember":
        project.remember(a.text)
        return {"notes": d["notes"]}
    if cmd == "forget":
        project.check()
        index = int(a.index) - 1
        require(0 <= index < len(d["notes"]), "Invalid note position.")
        project.save("forgot", digest(d["notes"].pop(index)))
        return {"notes": d["notes"]}
    if cmd == "skills":
        return {
            "active": project.active(),
            "history": {k: len(v) for k, v in d["versions"].items()},
            "references": list(d["seeds"]),
            "quarantine": d["quarantine"],
            "gamekit": gamekit.overview(project),
        }
    if cmd == "search":
        if a.gamekit:
            require(not a.candidates, "Choose one search namespace.")
            return gamekit.search(
                project, " ".join(a.tags), 1800 if a.skill_tokens is None else a.skill_tokens
            )
        if a.skill_tokens is None:
            a.skill_tokens = 512
        require(0 <= a.skill_tokens <= 2000, "Skill cap must be between 0 and 2000.")
        pool = project.active()
        if a.candidates:
            pool = {
                k: dict(
                    key=k,
                    version=0,
                    tags=s["entry"]["tags"],
                    tactic="advice",
                    body=s["entry"]["applicability"] + " " + s["entry"]["content"],
                )
                for k, s in d["seeds"].items()
            }
        return {
            "scope": "references" if a.candidates else "active",
            "matches": retrieve(pool, tags(a.tags), a.skill_tokens),
        }
    if cmd == "import":
        if a.kind == "gamekit" or (a.kind == "seed" and a.pin == gamekit.PIN):
            return gamekit.ingest(project, a.file)
        if a.kind == "seed":
            return seed.ingest(project, a.file, a.pin)
        return engine.result_import(project, a.suite, a.file, out=a.out, against=a.against)
    if cmd == "stop":
        project.stop()
    elif cmd == "resume":
        project.resume()
    return {"stopped": project.stopfile.exists()}


def color(text, n=None):
    return f"\033[1m{text}\033[0m" if console.terminal() else text


def table(scores):
    print("  Split            Old   New    Wins  Lost checks  Protected failures")
    for s, row in scores.items():
        n = row["tasks"]
        print(
            f"  {s:14} {row['old_pass']:2}/{n:<2} {row['new_pass']:2}/{n:<2} {len(row['wins']):5}"
            f" {len(row['lost_checks']):12} {len(row['protected_failures']):19}"
        )


def render(a, r):
    if r is None:
        return
    if a.json:
        print(json.dumps(r, indent=2, sort_keys=True))
        return
    if a.cmd == "providers" or (a.cmd == "app" and a.action == "providers"):
        return console.show_catalog(r)
    if a.cmd == "research":
        return print(json.dumps(r, indent=2, ensure_ascii=True))
    if a.cmd == "desktop":
        version = r["desktop_version"] or "version unverified"
        print(f"Kryzz desktop {r['state']}  /  {version}  /  CLI {r['cli_version']}")
        return
    if a.cmd == "app":
        return app_cli.render(a, r, color)
    if a.cmd == "demo":
        print(color("KRYZZ  /  EVOLUTION     0.4     OFFLINE FIXTURE"))
        print(f"  Project   {r['project']}     Model calls 0     Cost USD 0")
        print(color("\n01   First attempt failed on repeated whitespace", 33))
        print(r["proposed_diff"].strip())
        print(color("\n02   Harmful change rejected before holdout", 33))
        table(r["bad"]["scores"])
        print(color("\n03   Matched replay and promotion", 32))
        table(r["comparison"])
        print(color("\n04   New process retrieved word-joins@1 and passed", 32))
        print(r["patch"].rstrip())
        print(f"\n  Evidence   {r['promotion']['proposal']}    State   {r['state_dir']}")
        print(f"  Follow-up verified    {r['followup']['task']}     {r['followup']['used'][0]}")
        prefix = f'--home "{a.home}" ' if a.home else ""
        print(
            f"  Inspect    python -m kryzz {prefix}-p {r['project']} inspect {r['promotion']['proposal']}"
        )
    elif a.cmd == "status":
        print(color(f"KRYZZ  /  {r['project']}     " + ("STOPPED" if r["stopped"] else "READY")))
        print(
            f"  {r['state_dir']}\n  {len(r['runs'])} runs    {len(r['proposals'])} proposals    "
            f"{r['seed_candidates']} references    {r['quarantine']} quarantined"
        )
        if r["gamekit"]["records"]:
            print(
                f"  Reviewed GameKit   {r['gamekit']['skills']} skills    {r['gamekit']['references']} references    read-only"
            )
        for index, note in enumerate(r["notes"], 1):
            print(f"  {index}. {note}")
        for k, v in r["suites"].items():
            print(f"  {k}   holdout {v['holdout']}    train {', '.join(v['train'])}")
        print("  Active   " + (", ".join(f"{k}@{v}" for k, v in r["active"].items() if v) or "none"))
        print("  Tickets  " + (", ".join(r["tickets"]) or "none"))
        for v in reversed(r["recent"]):
            print(f"  {v['at'][:19]}   {v['event']:20} {v['ref'][:40]}")
    elif a.cmd == "search" and a.gamekit:
        print(color("GAMEKIT  /  EXAMPLE     Synthetic only"))
        if not r["matches"]:
            print("  No relevant full card within the budget.")
        for card in r["matches"]:
            print(color(f"  {card['id']}     {card['kind']}    {card['validation_method']}"))
            print("  " + card["title"] + "\n  " + card["applicability"] + "\n  " + card["content"])
            print("  Limits   " + card["limits"])
            print(f"  {card['license']}   |   inspect gamekit/{card['id']}")
        print("  Context bytes   " + str(r["reference_bytes"]))
    elif a.cmd in ("evolve", "benchmark", "gamekit-pilot"):
        print(color(f"{r['id']}   {r['state'].upper()}   {r.get('reason', '')}"))
        table(summaries(r))
        print(
            "  Pilot only. Final checks remain sealed."
            if a.cmd in ("benchmark", "gamekit-pilot")
            else "  Inspect the full paired evidence before approval."
        )
        print(f"  Backend {r['config']['backend']}   Model {r['config']['model']}")
        for name, split in r["evidence"].items():
            lines = []
            for arm, m in split["metrics"].items():
                cost = "unknown" if m["cost_usd"] is None else str(m["cost_usd"])
                lines.append(
                    f"{arm} {m['generate_ms'] + m['check_ms']:.1f} ms, "
                    f"{m['input_tokens']}/{m['output_tokens']} tokens, USD {cost}"
                )
            print(f"  {name:12} " + "    ".join(lines))
    elif a.cmd == "review":
        print(color(f"{r['id']}   PROPOSED"))
        print(r["diff"].rstrip())
    elif a.cmd == "run" and "passed" in r:
        print(color(f"{r['id']}   " + ("PASS" if r["passed"] else "FAIL"), 32 if r["passed"] else 33))
        print(
            f"  {sum(r['checks'])}/{len(r['checks'])} checks    Skills {', '.join(r['used']) or 'none'}"
        )
        print("  Signals   " + (", ".join(r["observation"]["signals"]) or "none"))
        print(f"  Inspect   inspect {r['id']}    Propose   review {r['id']}")
    else:
        print(json.dumps(r, indent=2))


def shell(home, project):
    base = (["--home", home] if home else []) + ["--project", slug(project)]
    main(base + ["app", "panel"])
    while True:
        try:
            line = input(color(f"  {project}  /  ")).strip()
            if line in ("exit", "quit"):
                break
            if line in ("?", "palette"):
                console.palette()
                continue
            if line in ("view", "routes"):
                main(base + ["app", "panel" if line == "view" else "routes"])
                continue
            if line == "setup":
                print("  OpenCode v2   /   native for tools, opencode for one structured answer.")
                role = input("  Role      build / critic / reviewer    ").strip()
                print("  Choose native, opencode, a direct service ID or a manual route.")
                print("  Search with ?deepseek or ? for this role's full directory.")
                while True:
                    provider = input("  Provider  ").strip()
                    if not provider.startswith("?"):
                        break
                    console.show_catalog(providers.directory(provider[1:], role=role))
                if not provider:
                    print("  Cancelled.")
                    continue
                model = input(
                    "  Model     SERVICE/MODEL for OpenCode, MODEL for API, blank for rules    "
                ).strip()
                if (
                    not role
                    or not provider
                    or any(v.startswith("-") for v in [role, provider, model])
                ):
                    print("  Cancelled.")
                else:
                    main(base + ["app", "route", role, provider] + ([model] if model else []))
                continue
            if line == "help":
                parser().print_help()
                continue
            tokens = [w.strip('"') for w in shlex.split(line, posix=False)]
            if tokens and tokens[0] != "shell" and not tokens[0].startswith("-"):
                main((base[:-2] if tokens[0] == "demo" else base) + tokens)
        except (EOFError, KeyboardInterrupt):
            print()
            break
        except (ValueError, SystemExit):
            print("Check command syntax. Type help.")


def main(argv=None):
    try:
        args = parser().parse_args(argv)
        result = dispatch(args)
        render(args, result)
        if isinstance(result, dict) and (
            result.get("passed") is False
            or result.get("state") == "rejected"
            and (args.cmd == "evolve" or (args.cmd == "app" and args.action == "score"))
        ):
            return 1
        return 0
    except Blocked as exc:
        print("Blocked. " + str(exc), file=sys.stderr)
    except KeyboardInterrupt:
        print("Interrupted. Inspect state before resuming.", file=sys.stderr)
        return 130
    except (
        OSError,
        UnicodeError,
        SyntaxError,
        ValueError,
        TypeError,
        KeyError,
        AttributeError,
        IndexError,
        RecursionError,
        sqlite3.Error,
        subprocess.SubprocessError,
    ):
        print(
            "Blocked. Invalid input or local process/storage failure. Raw details suppressed.",
            file=sys.stderr,
        )
    return 2
