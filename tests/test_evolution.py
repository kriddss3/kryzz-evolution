import copy
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from kryzz import engine, review
from kryzz.backends import Backend, request, retrieve, verify
from kryzz.core import Blocked, Budget, Project, digest, dump, register
from kryzz.demo import labels


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        self.p = Project("test", self.dir)
        self.path = self.dir / "suite.json"
        self.tasks = labels()
        self.save()
        register(self.p, self.path, create=True)

    def save(self):
        self.path.write_text(json.dumps(self.tasks), encoding="utf-8")

    def backend(self, **limits):
        return Backend("fixture", Budget(self.p, calls=limits.pop("calls", 14), **limits))

    def initial(self):
        return engine.run(self.p, self.path, "page", self.backend())

    def proposal(self, **changes):
        return engine.review_run(self.p, self.initial()["id"], **changes)

    def eligible(self):
        return engine.evolve(self.p, self.path, self.proposal()["id"], self.backend())


class Learning(Base):
    def test_check_failure_yields_structured_diff_from_redacted_signal(self):
        r = self.initial()
        self.assertFalse(r["passed"])
        self.assertEqual(r["observation"]["signals"], ["whitespace-runs"])
        pr = engine.review_run(self.p, r["id"])
        self.assertIn("+tactic", pr["diff"])
        self.assertEqual(pr["candidate"]["provenance"]["run"], r["id"])
        self.assertEqual(pr["candidate"]["version"], 1)
        self.assertNotIn("Warm", dump(self.p.data))
        self.assertNotIn("page_key", dump(self.p.data))
        self.assertFalse(self.p.active())

    def test_reviewer_does_not_change_run_or_inputs(self):
        r = self.initial()
        snapshot = copy.deepcopy(r)
        review.propose(r, None, 1)
        self.assertEqual(snapshot, r)

    def test_bad_change_fails_and_leaves_final_sealed(self):
        p = self.proposal(tactic="compact")
        r = engine.evolve(self.p, self.path, p["id"], self.backend())
        self.assertEqual(r["state"], "rejected")
        stats = r["evidence"]["validation"]["summary"]
        self.assertEqual(stats["regressions"], ["level"])
        self.assertEqual(stats["protected_failures"], ["level"])
        self.assertEqual(self.p.data["spent"], [])
        with self.assertRaises(Blocked):
            engine.approve(self.p, p["id"])

    def test_bad_change_with_net_gain_still_blocked_per_check(self):
        def pair(a, b, key):
            return {
                "task": key,
                "protected": False,
                "old": {"passed": all(a), "checks": a},
                "new": {"passed": all(b), "checks": b},
            }

        stats = engine.pair_stats(
            [pair([False], [True], "won"), pair([True, False], [False, False], "mixed")]
        )
        self.assertGreater(stats["new_pass"], stats["old_pass"])
        self.assertFalse(stats["improved"])
        self.assertEqual(stats["lost_checks"], [["mixed", 0]])

    def test_tie_is_not_an_improvement(self):
        p = self.proposal(tactic="inclusive")
        r = engine.evolve(self.p, self.path, p["id"], self.backend())
        self.assertEqual(r["state"], "rejected")
        self.assertNotIn("holdout", r["evidence"])

    def test_persist_approve_restart_and_rollback(self):
        r = self.eligible()
        self.assertEqual(r["state"], "eligible")
        self.assertFalse(self.p.active())
        self.assertEqual(r["evidence"]["holdout"]["summary"]["new_pass"], 3)
        self.assertEqual(r["evidence"]["holdout"]["summary"]["old_pass"], 1)
        engine.approve(self.p, r["id"])
        self.p = Project("test", self.dir)
        self.assertEqual(self.initial()["used"], ["word-joins@1"])
        self.assertTrue(self.initial()["passed"])
        engine.rollback(self.p, "word-joins")
        self.assertFalse(self.initial()["passed"])
        self.assertEqual(len(self.p.data["versions"]["word-joins"]), 1)

    def test_final_snapshot_matches_and_fresh_config_for_all_arms(self):
        r = self.eligible()
        for name, block in r["evidence"].items():
            for i, pair in enumerate(block["pairs"]):
                self.assertEqual(pair["config_sha256"], digest(r["config"]))
                self.assertEqual(pair["old"]["source_sha256"], pair["new"]["source_sha256"])
                self.assertEqual(pair["order"][0], "new" if i % 2 else "old")
                if name == "holdout":
                    self.assertTrue(pair["task"].startswith("blind-"))
                for arm in ("old", "new"):
                    self.assertIn("check_ms", pair[arm]["metrics"])
                    self.assertEqual(pair[arm]["metrics"]["cost_usd"], 0)
        self.assertNotIn("Lake", dump(r))
        self.assertNotIn("Oak", dump(r))

    def test_original_run_or_proposal_alone_cannot_promote(self):
        p = self.proposal()
        with self.assertRaises(Blocked):
            engine.approve(self.p, p["id"])
        engine.reject(self.p, p["id"])
        with self.assertRaises(Blocked):
            engine.evolve(self.p, self.path, p["id"], self.backend())

    def test_tampering_with_candidate_or_report_blocks_promotion(self):
        p = self.proposal()
        p["candidate"]["body"] = "Other instruction"
        with self.assertRaises(Blocked):
            engine.evolve(self.p, self.path, p["id"], self.backend())
        qualified = self.eligible()
        qualified["evidence"]["holdout"]["summary"]["new_pass"] = 300
        with self.assertRaises(Blocked):
            engine.approve(self.p, qualified["id"])

    def test_spent_holdout_blocks_reuse_even_with_different_suite_name(self):
        self.eligible()
        with self.assertRaises(Blocked):
            engine.evolve(self.p, self.path, self.proposal()["id"], self.backend())
        self.tasks["id"] = "new-name"
        self.save()
        register(self.p, self.path, create=True)
        with self.assertRaisesRegex(Blocked, "Holdout input"):
            engine.evolve(self.p, self.path, self.proposal()["id"], self.backend())

    def test_interrupt_after_open_consumes_holdout(self):
        p = self.proposal()
        real = engine.evaluate

        def stop(split, *args):
            if split == "holdout":
                raise KeyboardInterrupt()
            return real(split, *args)

        with patch("kryzz.engine.evaluate", side_effect=stop), self.assertRaises(KeyboardInterrupt):
            engine.evolve(self.p, self.path, p["id"], self.backend())
        reloaded = Project("test", self.dir)
        self.assertEqual(reloaded.data["suites"]["label-fixture"]["holdout"], "spent")
        with self.assertRaises(Blocked):
            engine.approve(reloaded, p["id"])

    def test_context_change_stales_proposal(self):
        p = self.proposal()
        self.p.remember("Paths use forward slashes.")
        with self.assertRaises(Blocked):
            engine.evolve(self.p, self.path, p["id"], self.backend())

    def test_insufficient_calls_and_context_fail_before_any_arm(self):
        p = self.proposal()
        for b in (self.backend(calls=13), self.backend(skill_tokens=0)):
            with self.assertRaises(Blocked):
                engine.evolve(self.p, self.path, p["id"], b)
            self.assertEqual(b.budget.calls, 0)

    def test_holdout_regression_vetoes_validation_winner(self):
        self.tasks["tasks"][-2]["checks"][0] = {"args": ["Two  Chairs"], "expect": "two__chairs"}
        self.save()
        self.p = Project("other", self.dir)
        register(self.p, self.path, create=True)
        p = engine.evolve(self.p, self.path, self.proposal()["id"], self.backend())
        self.assertTrue(p["evidence"]["validation"]["summary"]["improved"])
        self.assertEqual(p["state"], "rejected")
        self.assertEqual(p["reason"], "holdout gate")
        with self.assertRaises(Blocked):
            engine.approve(self.p, p["id"])

    def test_pilot_never_approves_or_opens_final(self):
        p = self.proposal()
        b = self.backend(calls=8)
        result = engine.benchmark(self.p, self.path, p["id"], b)
        self.assertEqual(b.budget.calls, 6)
        self.assertEqual(result["state"], "pilot-only")
        self.assertFalse(self.p.data["spent"])
        with self.assertRaises(Blocked):
            engine.approve(self.p, p["id"])
        with self.assertRaises(Blocked):
            engine.benchmark(self.p, self.path, p["id"], self.backend())


class Scope(Base):
    def test_scoped_memory_and_concurrent_writer(self):
        other = Project("second", self.dir)
        stale = Project("test", self.dir)
        self.p.remember("Keys in the interface are case-sensitive.")
        self.assertEqual(other.data["notes"], [])
        self.assertEqual(Project("test", self.dir).data["notes"], self.p.data["notes"])
        with self.assertRaises(Blocked):
            stale.remember("Stale note.")

    def test_relevance_positive_exact_match_and_byte_budget(self):
        def item(k, t):
            return dict(key=k, tags=t, body="Café", tactic="advice", version=2)

        pool = {
            "a": item("a", ["text"]),
            "b": item("b", ["text", "label"]),
            "c": item("c", ["texture"]),
        }
        cap = len(dump([pool["b"]]).encode())
        self.assertEqual(retrieve(pool, ["text", "label"], cap), [pool["b"]])
        self.assertEqual(retrieve(pool, ["unrelated"], 2000), [])
        self.assertEqual(retrieve(pool, ["text"], 0), [])

    def test_private_fields_excluded_from_request(self):
        t = self.tasks["tasks"][3]
        public, prompt = request(t, {}, [], self.backend().budget)
        self.assertNotIn("Bay", prompt)
        self.assertNotIn("asset.json", prompt)
        self.assertFalse(set(public) & {"split", "checks", "protected", "group"})

    def test_checks_byte_pin_and_runtime_pin(self):
        self.path.write_bytes(self.path.read_bytes() + b" ")
        with self.assertRaises(Blocked):
            self.initial()
        self.save()
        with patch("kryzz.core.engine", return_value="different"), self.assertRaises(Blocked):
            self.initial()

    def test_split_leakage_rejected(self):
        for field in ("group", "id", "source", "goal", "checks"):
            self.tasks = labels()
            self.tasks["tasks"][-1][field] = self.tasks["tasks"][0][field]
            self.save()
            with self.assertRaises(Blocked):
                register(self.p, self.path, create=True)

    def test_hidden_task_not_runnable(self):
        for key in ("route", "level", "missing"):
            with self.assertRaises(Blocked):
                engine.run(self.p, self.path, key, self.backend())

    def test_python_interpreter_preserves_check_types(self):
        task = dict(source="def value(x):\n    return x", checks=[{"args": [1], "expect": True}])
        self.assertEqual(verify(task, task["source"], self.backend().budget), [False])

    def test_stopped_project_blocks_execution_and_can_resume(self):
        self.p.stop()
        with self.assertRaises(Blocked):
            self.initial()
        self.p.resume()
        self.assertFalse(self.initial()["passed"])


class Versions(Base):
    def test_previous_protected_validation_cannot_disappear(self):
        first = self.eligible()
        engine.approve(self.p, first["id"])
        self.tasks["id"] = "revised"
        self.tasks["tasks"][2]["checks"][1]["args"] = ["tweaked"]
        for t in self.tasks["tasks"]:
            if t["split"] == "holdout":
                for c in t["checks"]:
                    c["args"][0] += " new"
        self.save()
        register(self.p, self.path, create=True)
        p = self.proposal(tactic="inclusive")
        with self.assertRaisesRegex(Blocked, "Carry forward"):
            engine.evolve(self.p, self.path, p["id"], self.backend())
        self.assertEqual(self.p.data["suites"]["revised"]["holdout"], "sealed")

    def test_second_version_diff_and_rollback_restore_prior_behavior(self):
        self.p = Project("versions", self.dir)
        self.tasks["tasks"][2]["checks"][1]["args"] = ["Tower"]
        protected = copy.deepcopy(self.tasks["tasks"][2])
        self.save()
        register(self.p, self.path, create=True)
        first = self.eligible()
        engine.approve(self.p, first["id"])
        self.tasks = labels()
        self.tasks["id"] = "threshold-next"
        # A distinct verified problem in this project, revising the same named entry.
        for i, t in enumerate(self.tasks["tasks"]):
            t.update(
                goal=f"Return boolean for inclusive gate {i}.",
                source=f"def meets_{i}(got, limit):\n    return got > limit\n",
                checks=[
                    {"args": [i + 110, i + 110], "expect": True},
                    {"args": [i + 110, i + 300], "expect": False},
                ],
            )
            if t["protected"]:
                t["source"] = t["source"].replace("> ", ">= ")
        self.tasks["tasks"][2] = protected
        self.save()
        register(self.p, self.path, create=True)

        def repair():
            return Backend("repair", Budget(self.p, calls=14))

        train = engine.run(self.p, self.path, "page", repair())
        pr = engine.review_run(self.p, train["id"])
        self.assertEqual(pr["candidate"]["version"], 2)
        self.assertIn('-tactic = "whitespace"', pr["diff"])
        result = engine.evolve(self.p, self.path, pr["id"], repair())
        engine.approve(self.p, result["id"])
        self.assertTrue(engine.run(self.p, self.path, "page", repair())["passed"])
        engine.rollback(self.p, "word-joins")
        row = engine.run(self.p, self.path, "page", repair())
        self.assertEqual(row["used"], ["word-joins@1"])
        self.assertFalse(row["passed"])
        self.assertEqual(len(self.p.data["versions"]["word-joins"]), 2)


class Evidence(Base):
    def test_card_with_custom_text_cannot_claim_fixture_improvement(self):
        p = self.proposal(lesson="Preserve separators across whitespace.", tactic="whitespace")
        with self.assertRaises(Blocked):
            engine.evolve(self.p, self.path, p["id"], self.backend())

    def test_when_candidate_irrelevant_spare_context_is_not_a_win(self):
        self.tasks["tasks"][-1]["tags"] = ["other"]
        self.tasks["tasks"][-3]["tags"] = ["other"]
        self.p = Project("new", self.dir)
        self.save()
        register(self.p, self.path, create=True)
        with self.assertRaisesRegex(Blocked, "matching candidate"):
            engine.evolve(self.p, self.path, self.proposal()["id"], self.backend())

    def test_unprotected_checks_also_block_regression(self):
        t = {
            "task": "changed",
            "protected": False,
            "old": {"passed": True, "checks": [True]},
            "new": {"passed": False, "checks": [False]},
        }
        stats = engine.pair_stats([t])
        self.assertFalse(stats["safe"])
        self.assertEqual(stats["regressions"], ["changed"])
