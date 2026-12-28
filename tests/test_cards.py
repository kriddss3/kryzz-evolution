"""Only synthetic records in this test tree."""

import tempfile
import unittest
from pathlib import Path

from kryzz import apps, gamekit, snapshot
from kryzz.core import Blocked, Budget, Project, digest, dump, parse

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "examples/synthetic-cards.jsonl"


class Cards(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.p = Project("shop", self.directory)
        self.receipt = gamekit.ingest(self.p, PACK)

    def test_pinned_fixture_and_restart(self):
        self.assertEqual(self.receipt["imported"], 1)
        project = Project("shop", self.directory)
        self.assertEqual(gamekit.ingest(project, PACK)["imported"], 0)
        self.assertEqual(
            gamekit.search(project, "quantity", 1600)["matches"][0]["id"], "shop-preview"
        )
        self.assertFalse(gamekit.search(project, "calendar metadata", 1600)["matches"])
        self.assertFalse(gamekit.search(project, "quantity", 8)["matches"])
        self.assertFalse(apps.active(project))

    def test_mismatched_hash_quarantined(self):
        item = parse(PACK.read_bytes())
        item.update(content="Changed fixture.", content_hash=digest("Changed fixture."))
        path = self.directory / "altered.jsonl"
        path.write_text(dump(item) + "\n")
        self.assertEqual(gamekit.ingest(self.p, path)["state"], "quarantined")
        self.assertNotIn("Changed fixture.", dump(self.p.data))

    def test_inert_record_requires_evidence(self):
        item = parse(PACK.read_bytes())
        for change in (
            dict(evidence=[]),
            dict(validation_state="pending"),
            dict(license="UNKNOWN"),
            dict(command="disallowed"),
        ):
            with self.assertRaises(Blocked):
                gamekit.validate({**item, **change})

    def test_explicit_relevant_manual_handoff_only(self):
        folder = self.directory / "plan"
        snapshot.freeze(self.p, ROOT / "workshop/owner.json", ROOT / "workshop/source", folder)
        self.p.remember("A local note.")
        receipt = apps.ask(
            self.p, folder, self.directory / "job.json", Budget(self.p), card="shop-preview"
        )
        self.assertEqual(receipt["used"], ["gamekit/shop-preview@1"])
        pkt = snapshot.read_json(self.directory / "job.json")
        self.assertFalse(pkt["project_notes"])
        self.assertIn(gamekit.records(self.p)["shop-preview"]["limits"], pkt["advice"][0]["body"])
        with self.assertRaises(Blocked):
            apps.ask(
                self.p,
                folder,
                self.directory / "live.json",
                Budget(self.p),
                card="shop-preview",
                live=True,
            )
        with self.assertRaises(Blocked):
            gamekit.contextual(self.p, "shop-preview", {"tags": ["calendar"]}, 1800)
