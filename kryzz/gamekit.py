"""Pinned synthetic example. Keep imported cards inert and separate from learned skills."""

from __future__ import annotations

import re
from collections import Counter
from urllib.parse import urlsplit

from .core import Blocked, checksum, clean, digest, dump, exact, parse, read, require, slug

PIN = "ba27852e3bde4cf5fe7969abee9bf6c1c4f25d78ce73d76d742d41052f62a3d2"
SIZE = 1149
CARD_HASH = "8a33b0960b391e873b83ac09e4d6a0237b3cc0fa2a5f0f5dd35f4945372c499e"
FIELDS = (
    "schema_version id kind title tags applicability content source_url license content_hash "
    "validation_state validation_method evidence limits provenance"
)
METHODS = {
    "offline_model",
    "browser_fixture",
    "model_and_browser",
    "pinned_source_and_model",
    "primary_documentation",
}
SCOPE = "Synthetic schema fixture. No measured benefit or license grant."


def safe_citation(url, *, local=False):
    clean(url, 450)
    if local and re.fullmatch(r"checks/[a-z0-9_-]+/[a-z0-9_./-]+[.]json", url):
        require(".." not in url and "//" not in url, "Invalid evidence path.")
        return
    u = urlsplit(url)
    require(
        u.scheme == "https"
        and u.hostname
        and "." in u.hostname
        and not u.username
        and not u.password
        and not u.query
        and not any(char.isspace() for char in url),
        "Invalid citation.",
    )


def validate(record):
    exact(record, FIELDS)
    require(
        type(record["schema_version"]) is int and record["schema_version"] == 1,
        "Unknown GameKit schema.",
    )
    slug(record["id"])
    require(record["kind"] in ("skill", "reference"), "Unknown entry kind.")
    license_id = record["license"]
    require(
        (record["kind"] == "skill" and license_id == "LicenseRef-Original")
        or (record["kind"] == "reference" and license_id in ("MIT", "CC-BY-4.0")),
        "Unsupported license or rights mismatch.",
    )
    require(
        record["validation_state"] == "verified" and record["validation_method"] in METHODS,
        "Missing audit verification.",
    )
    require(type(record["tags"]) is list and 1 <= len(record["tags"]) <= 16, "Invalid tag count.")
    for t in record["tags"]:
        require(re.fullmatch("[A-Za-z0-9._ -]+", clean(t, 64, prose=True)), "Invalid tag.")
    for name, limit in (("title", 140), ("content", 900), ("applicability", 300), ("limits", 360)):
        clean(record[name], limit, prose=True)
    require(checksum(record["content_hash"]) == digest(record["content"]), "Content hash mismatch.")
    safe_citation(record["source_url"])
    require(
        type(record["evidence"]) is list and 1 <= len(record["evidence"]) <= 12, "Missing evidence."
    )
    for evidence in record["evidence"]:
        exact(evidence, "url observation")
        safe_citation(evidence["url"], local=True)
        clean(evidence["observation"], 700)
    p = record["provenance"]
    exact(
        p, "repository commit archive_sha256 file row original_kind shard entry_rights license_scope"
    )
    require(
        re.fullmatch(r"[a-z0-9-]+/[a-z0-9-]+", p["repository"])
        and re.fullmatch("[0-9a-f]{40}", p["commit"])
        and type(p["row"]) is int
        and p["row"] >= 0,
        "Invalid provenance.",
    )
    checksum(p["archive_sha256"])
    for k in ("file", "original_kind", "shard", "entry_rights", "license_scope"):
        clean(p[k], 220, prose=True)
    require(".." not in p["file"] and not p["file"].startswith("/"), "Invalid origin label.")
    return record


def verified_pack(raw):
    require(len(raw) == SIZE and digest(raw) == PIN, "Whole-file audit pin mismatch.")
    lines = raw.splitlines()
    require(len(lines) == 1, "Incomplete pack.")
    cards = {}
    for line in lines:
        item = validate(parse(line.decode("utf-8")))
        require(item["id"] not in cards, "Duplicate GameKit id.")
        cards[item["id"]] = item
    require(Counter(c["kind"] for c in cards.values()) == {"skill": 1}, "Unexpected mix.")
    return cards


def overview(project):
    cards = project.data.get("gamekit", {}).get("records", {})
    return dict(
        scope="synthetic-reviewed",
        skills=sum(x["kind"] == "skill" for x in cards.values()),
        references=sum(x["kind"] == "reference" for x in cards.values()),
        records=len(cards),
        documentation_only=sum(
            x["validation_method"] == "primary_documentation" for x in cards.values()
        ),
        manifest_sha256=PIN if cards else None,
    )


def ingest(project, path):
    project.check()
    raw = read(path, 4_000_000)
    key = digest(raw)
    try:
        cards = verified_pack(raw)
    except (Blocked, TypeError, ValueError) as exc:
        reason = str(exc) if isinstance(exc, Blocked) else "Invalid example pack."
        # Atomic rejection. Do not persist or preview any untrusted text, even intact lines.
        receipt = dict(
            state="quarantined", sha256=key, reason=reason, imported=0, lines=len(raw.splitlines())
        )
        if key not in project.data["quarantine"]:
            project.data["quarantine"][key] = receipt
            project.save("gamekit-quarantine", key)
        return receipt
    snapshot = {"sha256": PIN, "bytes": SIZE, "records": cards, "records_sha256": digest(cards)}
    prior = project.data.get("gamekit")
    if prior:
        require(prior == snapshot, "Stored reviewed namespace differs. No overwrite.")
    else:
        project.data["gamekit"] = snapshot
        project.save("gamekit-reviewed", PIN)
    return dict(
        state="unchanged" if prior else "reviewed",
        imported=0 if prior else len(cards),
        bytes=SIZE,
        **overview(project),
    )


def records(project):
    pack = project.data.get("gamekit")
    require(
        pack
        and pack["sha256"] == PIN
        and digest(pack["records"]) == pack["records_sha256"] == CARD_HASH,
        "Import the pinned GameKit pack in this project first.",
    )
    return pack["records"]


def words(s):
    return re.findall("[a-z0-9]+", re.sub(r"three[. ]?js", "threejs", s.casefold()))


def overlap(card, query):
    q = " " + " ".join(words(query)) + " "
    return {w for t in card["tags"] if (w := " ".join(words(t))) and " " + w + " " in q}


BROAD = {"example", "memory", "test", "model", "browser"}


def search(project, query, cap):
    """Rank by matched tags, specificity and phrase length. Never pad with random cards."""
    require(0 <= cap <= 2000, "Skill cap must be between 0 and 2000.")
    clean(query, 512)
    cards = records(project)
    frequencies = Counter(" ".join(words(tag)) for c in cards.values() for tag in c["tags"])
    ranking = []
    for key, c in cards.items():
        hits = overlap(c, query)
        direct = key == query.lower().strip()
        if not direct and (not hits or (len(hits) < 2 and hits <= BROAD)):
            continue
        score = sum(1 + len(hit.split()) + 1 / frequencies[hit] for hit in sorted(hits))
        ranking.append((-int(direct), -score, key, hits))
    result = []
    for _, __, key, hits in sorted(ranking):
        card = cards[key]
        view = {
            k: card[k]
            for k in (
                "id",
                "kind",
                "title",
                "applicability",
                "content",
                "limits",
                "license",
                "validation_method",
            )
        }
        view["matched_tags"] = sorted(hits)
        if len(dump([*result, view]).encode()) <= cap:
            result.append(view)
    return {
        "scope": "synthetic-reviewed",
        "usage": SCOPE,
        "matches": result,
        "reference_bytes": len(dump(result).encode()) if result else 0,
    }


def contextual(project, key, task, cap):
    """Only an explicitly selected skill card can become temporary advice."""
    entry = records(project).get(key)
    require(entry and entry["kind"] == "skill", "Reference records are for inspection only.")
    require(overlap(entry, " ".join(task["tags"])), "GameKit card does not match task tags.")
    body = " ".join(
        [
            SCOPE,
            entry["title"],
            entry["applicability"],
            entry["content"],
            "Limits.",
            entry["limits"],
            entry["provenance"]["license_scope"],
        ]
    )
    brief = dict(key="gamekit/" + key, version=1, tags=task["tags"], body=body, tactic="advice")
    require(
        len(dump([brief]).encode()) <= cap,
        "Raise --skill-tokens for the complete card and its limits.",
    )
    return {brief["key"]: brief}
