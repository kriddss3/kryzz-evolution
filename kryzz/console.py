"""Monochrome operator readout. All counts come from project evidence or selected limits."""

from __future__ import annotations

import os
import shutil
import sys
import textwrap
import time

from . import providers
from .core import Project, require


def terminal():
    return (
        sys.stdout.isatty()
        and "NO_COLOR" not in os.environ
        and os.environ.get("TERM") != "dumb"
        and (os.name != "nt" or "WT_SESSION" in os.environ)
    )


def snapshot(project):
    data = project.data
    d = data.get("apps", {})
    runs = d.get("runs", {})
    cycles = d.get("cycles", {})
    events = data.get("audit", [])

    def by_event(rows, default=None):
        return next((rows[e["ref"]] for e in reversed(events) if e["ref"] in rows), default or {})

    r = by_event(runs)
    c = by_event(cycles)
    active = c.get("state") in ("build", "critic", "reviewer", "checking")
    if active or c.get("state") == "blocked":
        r = runs.get(c.get("run"), {})
    elif r.get("cycle"):
        c = cycles.get(r["cycle"], {})
    demo = c.get("fixture", False) or r.get("id") in d.get("demo", {}).get("runs", [])
    proposals = d.get("proposals", {})
    lesson = by_event(proposals)
    cards = data.get("gamekit", {}).get("records", {})
    history = []
    seen = set()
    for e in reversed(events):
        ref = e["ref"]
        if ref in proposals and e["event"] == "app-proposed":
            p = proposals[ref]
            history.append((p["skill"]["key"], p["skill"]["version"], p["state"], p["basis"]))
        elif ref in data.get("proposals", {}) and ref not in seen:
            p = data["proposals"][ref]
            if p.get("state") in ("rejected", "approved"):
                s = p["candidate"]
                history.append((s["key"], s["version"], p["state"], s["tactic"] + " / " + ref))
                seen.add(ref)
    if not c and not r and not active:
        demo = any(
            w.get("config", {}).get("backend") == "fixture" for w in data.get("runs", {}).values()
        )
    results = []
    for e in reversed(events):
        if e["event"] == "app-checked" and e["ref"] in runs:
            results.append(runs[e["ref"]])
    chosen = providers.routes(project)
    return dict(
        project=project.name,
        stopped=project.stopfile.exists(),
        runs=runs,
        results=results,
        current=r,
        cycle=c,
        active=active,
        demo=demo,
        history=history,
        lesson=lesson,
        notes=len(data["notes"]),
        cards=len(cards),
        routes=chosen,
        runtime=data.get("app_runtime"),
        pending=sum(v["state"] == "pending" for v in d.get("tickets", {}).values()),
        plans=len(d.get("plans", {})),
        skills=sum(bool(x) for x in [*d.get("active", {}).values(), *data["active"].values()]),
    )


def frame(s, width=110, *, ansi=False, ascii_only=False):
    require(24 <= width <= 200, "Panel width must be 24 to 200 columns.")
    border = 2 if width >= 62 else 1
    n = width - 2 * border
    wide = n >= 91
    plain = ascii_only
    line, bar, _, tick, shade, _, block = (
        ("-", "|", ".", "+", "-", "/", "#") if plain else ("─", "│", "·", "▪", "░", "╱", "█")
    )
    codes = {
        "hi": "1;97",
        "text": "38;5;252",
        "soft": "38;5;246",
        "rule": "38;5;239",
        "bright": "1;97;40",
        "label": "1;30;107",
        "muted": "1;38;5;245",
    }

    def paint(msg, style):
        if not ansi:
            return msg
        return "\033[0;40;" + codes[style] + "m" + msg + "\033[0;40m"

    def cut(v, k):
        v = str(v).encode("ascii", "replace").decode() if plain else str(v)
        return v if len(v) <= k else v[: max(0, k - 1)] + ("~" if plain else "…")

    def flush(*bits):
        cells = []
        left = n
        for val, style in bits:
            val = cut(val, left) if left else ""
            if val:
                cells.append(paint(val, style))
            left -= len(val)
        pad = " " * border
        rows.append(
            ("\033[40m" if ansi else "")
            + pad
            + "".join(cells)
            + " " * (left + border)
            + ("\033[0m" if ansi else "")
        )

    def one(first="", end="", style="text", second="soft"):
        if len(first) > n or (end and len(first) + len(end) + 2 > n):
            for content, color in [(first, style), (end, second)]:
                if not content:
                    continue
                for part in textwrap.wrap(content, n, break_on_hyphens=False):
                    flush((part, color))
        else:
            flush((first, style), (" " * max(0, n - len(first) - len(end)), "text"), (end, second))

    def rule():
        flush((line * n, "rule"))

    def section(index, title, end=""):
        left = f"  {title}"
        gap = n - 3 - len(left) - len(end)
        if gap < 2:
            one(index + "  " + title, cut(end, n - 2), "hi", "soft")
        else:
            flush((f" {index} ", "label"), (left, "hi"), (" " * gap, "soft"), (end, "soft"))

    rows = []
    r = s["current"]
    c = s["cycle"]
    run = r.get("id", "")
    lesson = s["lesson"]
    status = (
        "STOPPED"
        if s["stopped"]
        else "OFFLINE DEMO"
        if s["demo"]
        else "IN PROGRESS"
        if s["active"]
        else "BLOCKED"
        if c.get("state") == "blocked"
        else "REVIEW"
        if run
        else "STANDBY"
    )
    mark = "///" if plain else "▞▞▞"
    logo = " K R Y Z Z " if n >= 40 else " KRYZZ "
    if n < 27:
        mark = ""
        logo = "KRYZZ"
    edition = "  E V O L U T I O N     /     04" if wide else "  EVOLUTION   04" if n >= 48 else ""
    rows.append("")
    flush(
        (mark + " ", "hi"),
        (logo, "label"),
        (edition, "hi"),
        (" " * max(1, n - len(mark) - 1 - len(logo) - len(edition) - len(status) - 2), "text"),
        (f" {status} ", "label"),
    )
    one()
    task = c.get("task") if s["active"] else r.get("task")
    one(
        "PROJECT  /  " + s["project"].upper(),
        ("TASK  /  " + task.upper()) if task else f"{s['plans']} PLANS   {s['pending']} OPEN",
        "hi",
        "text",
    )
    rule()
    checks = r.get("checks", {})
    count = sum(checks.values())
    total = len(checks)
    verdict = "PASS" if r.get("passed") else "FAIL" if run else "WAITING"
    measured = f"{count:02}/{total:02}  {verdict}" if total else "AWAITING CHECKS"
    build = "HANDWRITTEN" if s["demo"] and run else (r.get("backend", "READY")).upper()
    critic = c.get("routes", {}).get("critic", {}) if not s["demo"] else {}
    critique = critic.get("provider", "rules").upper() if lesson else "WAITING"
    version = lesson.get("skill", {})
    focus = version.get("key", "No lesson")
    stage = c.get("state") if s["active"] else ""
    native = c.get("routes", {}).get("build", {}).get("provider") == "native"
    if native and c.get("state") == "blocked":
        build = "BLOCKED"
    if c.get("fixture") and run:
        build = "NATIVE FIXTURE"
    if stage == "build":
        build = "RUNNING"
    if stage == "critic":
        critique = "RUNNING"
    if stage == "checking":
        measured = "IN PROGRESS"
    elapsed = f"{r.get('wall_ms', 0) / 1000:.2f} s" if run else "no result"
    proof = c.get("proof", {}) if c and not s["demo"] else {}
    attempts = (
        c.get("attempts", 0)
        if proof or s["active"]
        else 0
        if s["demo"]
        else 1
        if r.get("backend") == "codex"
        else None
    )
    stats = (
        (str(attempts) + " model calls")
        if attempts is not None
        else "manual / external"
        if run
        else "no invocation"
    )
    why = lesson.get("signal", "no review").replace("-", " ")
    lesson_state = (
        "v" + str(version.get("version", 0)).zfill(2) + " " + lesson.get("state", "")
        if version
        else "awaiting evidence"
    )
    results = f"{len(r.get('changes', [])):02} files changed" if run else f"{s['pending']:02} pending"
    meter = (
        (" ".join(block if passed else shade for passed in checks.values()))
        if total
        else " ".join([shade] * 8)
    )
    columns = [
        ("01   BUILD", build, results, stats),
        (
            "02   CRITIQUE",
            critique,
            focus + " / " + why if version else "signal review",
            lesson_state,
        ),
        (
            "03   VERIFY",
            measured,
            meter if total <= 13 else f"{count}/{total} checks",
            ("Docker  /  " + elapsed) if s["runtime"] else "runtime unpinned",
        ),
    ]
    if wide and max(len(v) for col in columns for v in col) <= (n - 6) // 3:
        cell = (n - 6) // 3
        sizes = [cell, cell, n - 6 - cell * 2]
        for i, style in enumerate(("hi", "hi", "text", "soft")):
            parts = []
            for j, col in enumerate(columns):
                parts.append((cut(col[i], sizes[j]).ljust(sizes[j]), style))
                if j < 2:
                    parts.append((" " + bar + " ", "rule"))
            flush(*parts)
    else:
        for idx, (name, state, a, b) in enumerate(columns):
            if idx:
                one()
            one(name, state, "hi", "hi")
            one(a, b, "soft", "text")
    rule()
    if native:
        turns = sum(e["kind"] == "response" for e in c["events"])
        tools = [e for e in c["events"] if e["kind"] == "tool"]
        title = "OPENCODE  /  " + c["routes"]["build"]["model"]
        one(title, f"{turns}/{c['step_cap']} turns   {len(tools)} tools", "hi", "soft")
        for event in tools[-5:]:
            label = f" {event['turn']:02}   {event['tool'].upper():<6} {event['target']}"
            one(label, event["status"], "text", "soft")
        rule()
    section("A", "RUN LEDGER", f"{len(s['runs']):02} CHECKED")
    for row in s["results"][:3]:
        checks = row["checks"]
        failed = ", ".join(k for k, v in checks.items() if not v)
        value = f"{sum(checks.values()):02}/{len(checks):02}"
        state = "PASS" if row["passed"] else "FAIL"
        label = row["status"].upper().replace("-", " ")
        if wide:
            one(
                f" {state}    {value}     {row['id']}     {label:<14}  "
                + (failed or "all checks passed"),
                f"{row['wall_ms'] / 1000:.2f} s",
                "text",
                "soft",
            )
        else:
            one(f"{state}  {value}   {row['id']}", label, "text", "soft")
            if failed:
                one("  " + failed, style="soft")
    if not s["results"]:
        one("No app checks recorded.", style="soft")
    one()
    section("B", "LEARNING LOG", f"{s['skills']:02} ACTIVE")
    for key, v, state, reason in s["history"][:3]:
        if wide:
            one(f" {tick}  {key:<23} v{v:02}    {state.upper():<14}   {reason}", style="text")
        else:
            one(f" {key}   v{v:02}", state.upper())
    if not s["history"]:
        one("No lessons recorded.", style="soft")
    if version and wide:
        summary = version["body"].split(". ")[0]
        sentence = summary.rstrip(".") + "."
        for i, line_text in enumerate(textwrap.wrap(sentence, n - 5)):
            one(("   + " if i == 0 else "     ") + line_text, style="text")
    if run:
        gate = {
            "approved": "EXPORTED",
            "rolled-back": "RESTORED",
            "checked": "AWAITING APPROVAL",
            "failed": "EXPORT BLOCKED",
        }.get(r["status"], "UNKNOWN")
        one()
        one("EXPORT  " + gate, "SKILL  " + lesson.get("state", "none").upper(), "hi", "hi")
    rule()
    section(
        "C",
        "NEXT ROUTES",
        "ROLE BUDGET" if not wide else "BUDGET   /   SECONDS     TOTAL     OUTPUT",
    )
    for role, route in s["routes"].items():
        p = route["provider"]
        limits = (
            "MANUAL"
            if p in providers.HANDOFF
            else "LOCAL RULE"
            if p == "rules"
            else f"{route['seconds']:>3}s    {route['tokens']:>6}    {route['output']:>5}"
        )
        if wide:
            one(f" {role.upper():<12} {p:<14} {route['model']}", limits, "text", "soft")
        else:
            one(f"{role.upper():<9} {p}", route["model"], "text", "hi")
            if p in providers.LIVE:
                one("  seconds / total / out", limits, "soft", "text")
    if proof and not s["demo"]:
        seen = [v["usage"] for v in proof.values() if v.get("usage")]
        if seen:
            tokens = sum(x["input_tokens"] + x["output_tokens"] for x in seen)
            costs = [x["cost_usd"] for x in seen]
            one(
                f"REPORTED   {tokens} tokens",
                "cost unknown" if None in costs else f"USD {sum(costs):.4f}",
            )
    rule()
    if wide:
        one(
            "view   routes   setup   app inspect ID   app approve   app rollback",
            "?  PALETTE    exit",
            "text",
            "hi",
        )
    else:
        one("view  routes  setup", "?  HELP", "text", "hi")
    if lesson:
        one("Inspect  " + lesson["id"], f"{s['notes']} notes   {s['cards']} cards", "soft", "soft")
    return "\n".join(rows)


def show(project, *, width=None, ascii_only=False, watch=0):
    require(0 <= watch <= 120, "Watch for up to 120 seconds.")
    current = project
    end = time.monotonic() + watch
    while True:
        ansi = terminal() and not ascii_only
        use_ascii = ascii_only or "utf" not in (sys.stdout.encoding or "").lower()
        size = (
            width
            if width is not None
            else max(24, min(144, shutil.get_terminal_size((100, 40)).columns - 1))
        )
        if ansi and watch:
            print("\033[2J\033[H", end="")
        print(frame(snapshot(current), size, ansi=ansi, ascii_only=use_ascii), flush=True)
        if time.monotonic() >= end:
            return
        time.sleep(min(1, max(0, end - time.monotonic())))
        current = Project(project.name, project.root.parent)


def palette():
    print("""
  KRYZZ    /    COMMAND PALETTE
  view                         Read the current snapshot
  app panel --watch 30         Refresh every second
  providers [ID]               Search services and key requirements
  desktop   /   desktop --check   Open or check the Rust companion
  routes   /   setup           Show or change role routing
  app route build native deepseek/MODEL
  app events                   Inspect the latest cycle
  research --help              Parallel web and image references
  app route build opencode local/MODEL
  app plan OWNER SOURCE --out PLAN
  app request PLAN --out FILE.json
  app check PLAN REPLY --out REVIEW
  app inspect ID               Read evidence and history
  app review RUN               Propose a skill
  app approve PLAN REVIEW --out COPY
  app rollback PLAN RUN --out COPY
  app promote LESSON           Requires new paired evidence
  app revert KEY               Previous skill version
  app --help   /   help        Command reference
  stop   /   resume   /   exit
""")


def catalog_frame(result, width=94, *, ansi=False, ascii_only=False):
    """Searchable offline provider readout. Long ids and account requirements always wrap."""
    n = max(24, min(160, width)) - 4
    wide = n >= 72
    rows = []

    def style(text, code):
        return f"\033[{code}m{text}\033[0m" if ansi else text

    def line(text="", code="38;5;251"):
        for part in textwrap.wrap(text, width=n, break_on_hyphens=False) or [""]:
            rows.append("  " + style(part, code))

    def border():
        line(("-" if ascii_only else "─") * n, "38;5;239")

    def heading(label, end):
        if len(label) + len(end) + 2 > n:
            line(label, "1;97")
            line(end, "38;5;247")
        else:
            rows.append("  " + style(label, "1;97") + style(end.rjust(n - len(label)), "38;5;247"))

    def field(key, value):
        if len(value) + 15 > n:
            line(key, "38;5;247")
            line(value)
        else:
            rows.append("  " + style(key.ljust(15), "38;5;247") + style(value, "1;97"))

    data = result["providers"]
    count = len(data)
    line()
    heading("K R Y Z Z    /    PROVIDERS", "04    OFFLINE INDEX")
    border()
    if count == 1:
        item = data[0]
        key = item["id"]
        heading(item["title"].upper(), "  /  ".join(item["via"]).upper())
        line()
        field("SERVICE", key)
        field("ROLE", "  /  ".join(item["roles"]))
        if item["variable"]:
            field("KEY VARIABLE", item["variable"])
        if item["base_url"]:
            field("API BASE", item["base_url"])
        line()
        line(item["note"])
        if "opencode" in item["via"] or "api" in item["via"]:
            border()
            selected = result["role"] or "build"
            if "native" in item["via"] and result["via"] in (None, "native"):
                line(" 01  NATIVE OPENCODE ", "1;30;107")
                line(f"app route build native {key}/MODEL")
                line()
            if "opencode" in item["via"] and result["via"] not in ("api", "native"):
                line(" 02  STRUCTURED OPENCODE ", "1;30;107")
                line(f"app route {selected} opencode {key}/MODEL")
                line()
            if result["via"] not in ("opencode", "native"):
                line(" 03  DIRECT API ", "1;30;107")
                line(f"app route {selected} {key} MODEL")
            line()
            line("Use your exact model ID. Route selection makes no call.", "38;5;247")
        border()
        line(item["docs"], "38;5;247")
    elif count:
        heading(
            f"{count:02} SERVICES",
            "FILTER   "
            + (result["via"] or "all").upper()
            + "   /   "
            + (result["role"] or "all roles").upper(),
        )
        line()
        if wide:
            line(f"{'ID':<15}{'SERVICE':<26}{'ROUTE':<26}AUTH", "38;5;247")
        for i, item in enumerate(data):
            key = item["id"]
            mode = " + ".join(item["via"])
            auth = item["variable"] or {
                "opencode": "by service",
                "codex": "CLI session",
                "alibaba": "interactive",
            }.get(key, "-")
            row = f"{key:<15}{item['title']:<26}{mode:<26}{auth}"
            if wide and len(row) <= n:
                rows.append(
                    "  "
                    + style(row[:15], "1;97")
                    + style(row[15:67], "38;5;251")
                    + style(row[67:], "38;5;247")
                )
            else:
                heading(key, mode)
                line(item["title"] + "  /  " + auth, "38;5;247")
            if (i + 1) % 8 == 0 and i + 1 < count:
                line()
        border()
        line("providers ID   /   setup   /   routes", "1;97")
    else:
        line("No matches. Try providers --via opencode.")
    line()
    return "\n".join(rows)


def show_catalog(result):
    width = shutil.get_terminal_size((96, 35)).columns - 1
    print(
        catalog_frame(
            result,
            width,
            ansi=terminal(),
            ascii_only=not terminal() or "utf" not in str(sys.stdout.encoding).lower(),
        )
    )
