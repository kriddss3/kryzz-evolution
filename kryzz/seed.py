"""Inert, independently pinned JSONL audit records. Never open a record's URL."""

import re
from collections import Counter
from urllib.parse import urlsplit

from .core import Blocked, checksum, clean, digest, exact, parse, read, require, slug, tags

LICENSES = {
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC0-1.0",
    "CC-BY-4.0",
    "ISC",
    "LicenseRef-Original",
}


def record(item):
    exact(item, "id title tags applicability content content_hash source validation reference_only")
    slug(item["id"])
    missing = {
        "unknown",
        "tbd",
        "todo",
        "none",
        "n/a",
        "pending",
        "unreviewed",
        "unverified",
        "placeholder",
    }
    for field in ("title", "applicability", "content"):
        require(
            type(item[field]) is str and item[field].strip().lower() not in missing,
            "Incomplete reference.",
        )
    clean(item["title"], 100, prose=True)
    tags(item["tags"])
    clean(item["applicability"], 240, prose=True)
    text = clean(item["content"], 900, prose=True)
    require(checksum(item["content_hash"]) == digest(text), "Content hash mismatch.")
    require(item["reference_only"] is True, "Only reference-only records allowed.")
    source = item["source"]
    require(type(source) is dict and source.get("license") in LICENSES, "Unrecognized license.")
    if source["license"] == "LicenseRef-Original":
        exact(source, "license original")
        clean(source["original"], 220, prose=True)
        require(source["original"].strip().lower() not in missing, "Unknown original provenance.")
    else:
        exact(source, "license url")
        url = clean(source["url"], 340)
        parts = urlsplit(url)
        require(
            parts.scheme == "https"
            and parts.hostname
            and "." in parts.hostname
            and not parts.username
            and not parts.password
            and not parts.query
            and not parts.fragment
            and re.fullmatch(r"https://[A-Za-z0-9./_~%+-]+", url),
            "Unsafe source URL.",
        )
    v = item["validation"]
    exact(v, "state reviewer license_verified evidence")
    require(v["state"] == "reviewed" and v["license_verified"] is True, "Audit incomplete.")
    slug(v["reviewer"])
    require(v["reviewer"] not in missing, "Unknown reviewer.")
    e = v["evidence"]
    exact(e, "license validation")
    for x in e.values():
        clean(x, 360, prose=True)
        require(
            len(x.strip()) >= 12 and not re.search(r"(?i)\b(?:unknown|pending|todo|unverified)\b", x),
            "Insufficient audit evidence.",
        )
    return item


def ingest(project, path, pin=None):
    project.check()
    raw = read(path, 4_000_000)
    actual = digest(raw)
    trusted = pin is not None and checksum(pin) == actual
    lines = raw.removeprefix(b"\xef\xbb\xbf").splitlines()
    require(1 <= len(lines) <= 1000, "Expected 1 to 1000 JSONL records.")
    d = project.data
    report = {"sha256": actual, "pinned": trusted, "candidates": [], "quarantined": []}
    counts = Counter()
    if trusted:
        for line in lines:
            try:
                if len(line) <= 8192:
                    record_data = parse(line.decode())
                    if type(record_data) is dict and type(record_data.get("id")) is str:
                        counts[record_data["id"]] += 1
            except (Blocked, ValueError, TypeError, RecursionError):
                continue
    for number, line in enumerate(lines, 1):
        rid = digest(line)
        try:
            require(trusted, "Missing or mismatched independent audit pin.")
            require(len(line) <= 8192, "Record too large.")
            entry = record(parse(line.decode()))
            key = entry["id"]
            require(counts[key] == 1, "Duplicate seed id.")
            old = d["seeds"].get(key)
            require(old is None or old["line_hash"] == rid, "Conflicting seed id.")
            d["seeds"][key] = dict(
                entry=entry, line_hash=rid, manifest=actual, state="reference-candidate"
            )
            report["candidates"].append(key)
            d["quarantine"].pop(rid, None)
        except (Blocked, ValueError, TypeError, RecursionError) as exc:
            issue = dict(
                line=number,
                reason=str(exc) if isinstance(exc, Blocked) else "Invalid record.",
                sha256=rid,
            )
            d["quarantine"][rid] = issue
            report["quarantined"].append(issue)
    project.save("seed-audit", actual)
    return report
