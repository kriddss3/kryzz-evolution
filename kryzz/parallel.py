"""Operator-only Parallel Search. No prompt, file, image download or model-initiated query."""

import os
import re
import sys
import tempfile
from pathlib import Path
from urllib.parse import urlsplit

from .core import Blocked, Budget, clean, digest, dump, parse, require, write_new
from .parallel_http import PATHS
from .process import transport

MODES = {"web": ("fast", "turbo", "basic", "advanced"), "images": ("fast", "advanced")}
NOTICE = "Untrusted references only. Reuse rights unknown. No image downloaded or analyzed."
DOMAIN = re.compile(r"(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?[.])+[a-z]{2,24}")
DENY_SUFFIXES = (".localhost", ".local", ".internal", ".home", ".lan", ".onion", ".arpa")
INSTRUCTIONS = re.compile(
    r"(?i)\b(?:ignore|disregard|override|bypass|forget|reveal|exfiltrate|execute|download|install|run|send|upload)\b.{0,100}\b(?:instructions?|rules?|polic\w+|system|prompt|secrets?|token|credentials?|code|commands?|files?|keys?|shell|scripts?)\b"
)


def host(name):
    require(
        type(name) is str
        and len(name) <= 180
        and DOMAIN.fullmatch(name)
        and not name.endswith(DENY_SUFFIXES),
        "Use a public domain without paths or wildcards.",
    )
    return name


def domains(policy):
    require(
        type(policy) is dict and set(policy) <= {"include_domains", "exclude_domains"},
        "Unexpected source filter.",
    )
    for values in policy.values():
        require(type(values) is list and len(values) <= 8, "Use up to eight domains per filter.")
        for name in values:
            host(name)
    return policy


def phrase(value, goal):
    clean(value, 180 if goal else 80, prose=True)
    require(
        re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ,.'+#()-]*", value)
        and not re.search(r"[.][a-zA-Z]|[A-Za-z0-9_]{27,}", value)
        and not INSTRUCTIONS.search(value),
        "Use public keywords only. Omit URLs, identifiers, prompts and code.",
    )
    if goal:
        require(
            3 <= len(value.split()) <= 25
            and re.match(
                r"(?i)^(find|identify|compare|locate|research|check|show|learn|understand|explore|look up|discover|verify|gather) ",
                value,
            ),
            "Use a short goal beginning with Find, Compare, Identify or another research verb.",
        )
    else:
        require(2 <= len(value.split()) <= 6, "Use two to six words per keyword query.")
    return value


def body(kind, goal, queries, mode="fast", limit=4, include=None, exclude=None, previews=False):
    require(kind in MODES and mode in MODES[kind], "Unsupported search mode.")
    require(type(queries) is list and 1 <= len(queries) <= 3, "Provide one to three --query phrases.")
    require(type(limit) is int and 1 <= limit <= 8, "Choose a result limit of one to eight.")
    policy = domains(
        {k: v for k, v in [("include_domains", include), ("exclude_domains", exclude)] if v}
    )
    advanced = dict(max_results=limit)
    if policy:
        advanced["source_policy"] = policy
    request = dict(
        objective=phrase(goal, True),
        search_queries=[phrase(q, False) for q in queries],
        mode=mode,
        advanced_settings=advanced,
    )
    if previews:
        require(kind == "web", "Web previews are separate from image search.")
        request["include_image_url"] = True
    if kind == "web":
        request["max_chars_total"] = min(6000, limit * 1000)
    return request


def url(value, policy, *, image=False):
    clean(value, 700)
    require(
        value.isascii() and not re.search(r"[\s<>\\\"'\x00-\x1f]", value), "Unsafe reference URL."
    )
    u = urlsplit(value)
    require(
        u.scheme == "https" and u.netloc == u.hostname and not u.fragment and not u.query,
        "Use public HTTPS reference URLs without parameters.",
    )
    h = host(u.hostname)

    def match(items):
        return any(h == name or h.endswith("." + name) for name in items)

    require(
        not match(policy.get("exclude_domains", []))
        and (image or not policy.get("include_domains") or match(policy["include_domains"])),
        "Result violates source restrictions.",
    )
    return value


def snippet(raw, limit):
    require(type(raw) is str, "Invalid research text.")
    text = " ".join(raw.split())
    clean(text, 12000, prose=True)
    require(not INSTRUCTIONS.search(text), "Suspicious text in search result.")
    return text[:limit]


def item(kind, row, policy, preview):
    out = {}
    if row.get("title"):
        out["title"] = snippet(row["title"], 160)
    if kind == "images":
        out.update(
            image_url=url(row["image_url"], policy, image=True),
            source_page_url=url(row["source_page_url"], policy),
        )
        for key in ("width", "height"):
            if row.get(key) is not None:
                require(type(row[key]) is int and 0 < row[key] <= 100000, "Invalid dimension.")
                out[key] = row[key]
    else:
        out["url"] = url(row["url"], policy)
        require(type(row.get("excerpts")) is list, "Missing web excerpts.")
        out["excerpts"] = [snippet(s, 360) for s in row["excerpts"][:2]]
        if preview and (value := row.get("image_url") or row.get("web_preview_url")):
            try:
                out["web_preview_url"] = url(value, policy, image=True)
            except (Blocked, ValueError):
                pass
    return out


def results(kind, request, raw):
    require(
        type(raw) is dict and "error" not in raw and type(raw.get("results")) is list,
        "Invalid Parallel response.",
    )
    advanced = request["advanced_settings"]
    policy = advanced.get("source_policy", {})
    rows = []
    for row in raw["results"][: advanced["max_results"]]:
        try:
            rows.append(item(kind, row, policy, request.get("include_image_url", False)))
        except (Blocked, ValueError, KeyError, TypeError, AttributeError):
            continue
    return dict(
        schema="kryzz.research/v1",
        kind=kind,
        endpoint="https://api.parallel.ai" + PATHS[kind],
        mode=request["mode"],
        request_sha256=digest(request),
        source_policy=policy,
        calls=1,
        cost_usd=None,
        notice=NOTICE,
        results=rows,
        omitted=len(raw["results"]) - len(rows),
    )


def reviewed(report):
    """Revalidate an explicit human selection. Images remain links, never vision input."""
    require(
        type(report) is dict
        and report.get("schema") == "kryzz.research/v1"
        and report.get("kind") in MODES,
        "Select a reviewed research receipt.",
    )
    rows = report["results"]
    require(type(rows) is list and 1 <= len(rows) <= 8, "Choose one to eight reviewed results.")
    records = [item(report["kind"], r, domains(report["source_policy"]), False) for r in rows]
    require(len(dump(records)) <= 12000, "Reduce the selected reference size.")
    return records


def register(add):
    cmd = add(
        "research", "Operator-approved Parallel web or image reference search. Preview offline first."
    )
    cmd.add_argument("kind", choices=MODES)
    cmd.add_argument(
        "--objective", required=True, help="Short public goal such as Find accessible form patterns"
    )
    cmd.add_argument(
        "--query",
        required=True,
        action="append",
        help="Two to six keywords. Repeat up to three times.",
    )
    cmd.add_argument("--mode", default="fast", choices=MODES["web"])
    cmd.add_argument("--limit", type=int, default=4)
    cmd.add_argument("--include-domain", action="append")
    cmd.add_argument("--exclude-domain", action="append")
    cmd.add_argument("--web-previews", action="store_true")
    cmd.add_argument("--max-search-calls", type=int, default=0)
    for flag in ("--allow-live", "--allow-search", "--allow-spend", "--dry-run"):
        cmd.add_argument(flag, action="store_true")
    cmd.add_argument("--out", help="Optional new JSON file to inspect locally.")


class Interactive:
    """An independent operator command with no project state or project file access."""

    def check(self):
        pass


def run(a):
    request = body(
        a.kind,
        a.objective,
        a.query,
        a.mode,
        a.limit,
        a.include_domain,
        a.exclude_domain,
        a.web_previews,
    )
    if a.dry_run:
        return dict(endpoint="https://api.parallel.ai" + PATHS[a.kind], request=request, calls=0)
    require(
        a.allow_live and a.allow_spend and a.allow_search and a.max_search_calls == 1,
        "Use --dry-run or authorize exactly one search with --allow-live --allow-spend --allow-search --max-search-calls 1.",
    )
    if a.out:
        from .core import output_path

        output_path(a.out, ".json")
    key = os.environ.get("PARALLEL_API_KEY", "")
    require(
        re.fullmatch(r"[!-~]{1,4096}", key), "Set PARALLEL_API_KEY using your environment manager."
    )
    b = Budget(Interactive(), calls=1, seconds=20)
    b.start()
    with tempfile.TemporaryDirectory(prefix="kryzz-search-") as wd:
        raw = transport(
            [
                sys.executable,
                "-I",
                "-S",
                "-B",
                str(Path(__file__).with_name("parallel_http.py").resolve()),
            ],
            wd,
            dump(dict(kind=a.kind, request=request)).encode(),
            b,
            credential="PARALLEL_API_KEY",
            seconds=16,
            cap=262144,
        )
    require(len(key) < 8 or key.encode() not in raw, "Potential key reflection.")
    data = parse(raw)
    require(len(key) < 8 or key not in dump(data), "Potential key reflection.")
    report = results(a.kind, request, data)
    if a.out:
        write_new(a.out, report, ".json")
    return report
