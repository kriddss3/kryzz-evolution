"""Portable contract tests. Optional Docker integration executes only in the container."""

import copy
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from kryzz import apps, container, exchange
from kryzz import snapshot as snap
from kryzz.core import Blocked, Budget, Project, digest, dump, write_new

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "workshop"
TARGET = os.environ.get("KRYZZ_TEST_IMAGE")
FAKE = [sys.executable, "-I", "-S", str(Path(__file__).with_name("fake_codex.py").resolve())]


def grade_double(project, m, files, budget):
    # No executable input is read on the host. This substitutes a result for state-machine tests.
    good = "Math.min" in files.get("count.js", "")
    checks = {"build": True, **{c["id"]: good or c["protected"] for c in m["checks"]}}
    return {
        "runtime": "mock",
        "worker": "fixture",
        "checks": checks,
        "passed": all(checks.values()),
        "wall_ms": 0,
    }


class Setup(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        self.project = Project("studio", self.home)
        self.plan = self.home / "baseline"
        self.example = self.home / "example"
        shutil.copytree(SOURCE, self.example)
        snap.freeze(self.project, self.example / "owner.json", self.example / "source", self.plan)
        self.manifest, self.files = snap.load(self.project, self.plan)

    def budget(self):
        return Budget(self.project)

    def restart(self):
        self.project = Project("studio", self.home)

    def request(self, tag, fix="fixed"):
        t = apps.ask(self.project, self.plan, self.home / (tag + "-question.json"), self.budget())
        path = self.home / (tag + "-reply.json")
        write_new(
            path, {"ticket": t["id"], "changes": snap.read_json(SOURCE / (fix + ".json"))}, ".json"
        )
        return path

    def scored(self, tag="good", fix="fixed"):
        answer = self.request(tag, fix)
        return apps.check(self.project, self.plan, answer, self.home / tag, self.budget())

    def independent(self, split, n):
        # Test-only task family. No access to the actual blind benchmark packets.
        m = copy.deepcopy(self.manifest)
        m.update(id=split + "-demo", split=split, goal="Correct counts for exercise " + str(n) + ".")
        m["checks"] = [
            dict(
                id="cap",
                kind="call",
                signal="bounds",
                file="count.js",
                name="seats",
                args=[str(n + 19), n],
                expect=n,
                protected=False,
            ),
            dict(
                id="existing",
                kind="call",
                signal="bounds",
                file="count.js",
                name="seats",
                args=["2", n],
                expect=2,
                protected=True,
            ),
        ]
        src = self.home / ("src-" + split)
        shutil.copytree(self.example / "source", src)
        with (src / "ui.js").open("a") as f:
            f.write("// exercise " + str(n) + "\n")
        path = self.home / (split + ".json")
        write_new(path, m, ".json")
        snap.freeze(self.project, path, src, self.home / split)

    def paired(self):
        failed = self.scored("initial", "broken")
        pr = apps.propose(self.project, failed["id"])
        self.independent("validation", 13)
        self.independent("holdout", 17)
        v, h = self.home / "validation", self.home / "holdout"
        pair = exchange.prepare(self.project, pr["id"], v, h, self.home / "blind")
        dest = self.home / "answers"
        dest.mkdir()
        for f in (self.home / "blind").glob("*.json"):
            job = snap.read_json(f)
            changes = snap.read_json(SOURCE / ("fixed.json" if job["advice"] else "broken.json"))
            write_new(dest / f.name, dict(ticket=job["ticket"], changes=changes), ".json")
        return pr, pair, v, h, dest


class SnapshotTests(Setup):
    def test_strict_paths_and_case_collisions(self):
        for name in (
            "../evil.js",
            "d/../../ui.js",
            "/" + "absolute.js",
            "a\\ui.js",
            "C:evil.js",
            "a//x.js",
            "NUL.js",
            "file.js:evil",
            "app.py",
            "%2e%2e/q.js",
            "x/./a.js",
        ):
            with self.subTest(name=name), self.assertRaises(Blocked):
                snap.relative(name)
        with self.assertRaises(Blocked):
            snap.paths(["app.js", "App.js"])
        with self.assertRaises(Blocked):
            snap.paths(["UI/app.js", "ui/model.js"])

    def test_protect_deps_locks_build_tests_and_permissions(self):
        for name in (
            "package.json",
            "package-lock.json",
            "src/lock.json",
            "node_modules/a.js",
            "tests/input.js",
            "routes.spec.js",
            "src/secrets.js",
            "policy.json",
            "agents.json",
            "permissions.json",
            "vite.config.js",
            "evaluator.js",
            ".env",
            "src/bench.js",
        ):
            with self.subTest(name=name), self.assertRaises(Blocked):
                snap.relative(name)

    def test_source_and_every_reply_are_secret_checked(self):
        value = "sk" + "-proj-" + "X" * 28
        with self.assertRaises(Blocked):
            snap.textfile("a.js", "const key = '" + value + "';\n")
        candidate = dict(ticket="t", changes=[{"path": "count.js", "content": "// " + value + "\n"}])
        with self.assertRaises(Blocked):
            snap.apply(self.files, self.manifest, candidate, "t")
        self.assertNotIn(value, dump(self.project.data))

    def test_symlink_and_hardlink_rejected(self):
        linked = self.home / "link"
        try:
            linked.symlink_to(self.plan / "source", target_is_directory=True)
        except OSError:
            self.skipTest("Platform denies test symlink.")
        with self.assertRaises(Blocked):
            snap.read_tree(linked, ["ui.js"])
        hard = self.home / "hard.js"
        os.link(self.plan / "source" / "ui.js", hard)
        with self.assertRaises(Blocked):
            snap.file_bytes(hard)

    def test_owner_cannot_inject_command_or_extra_checker(self):
        for mutation in (
            dict(build="npm run"),
            dict(command="sh"),
            dict(checks=[{"kind": "shell"}] * 2),
        ):
            with self.assertRaises(Blocked):
                snap.validate({**self.manifest, **mutation})

    def test_unselected_files_are_never_copied_and_owner_source_is_immutable(self):
        original = self.example / "source" / "ui.js"
        original.write_text("updated after snapshot\n")
        self.assertEqual(snap.load(self.project, self.plan)[1], self.files)
        self.assertNotIn("updated after snapshot", dump(self.project.data))
        with self.assertRaises(Blocked):
            apps.ask(self.project, self.plan, original.parent / "new.json", self.budget())

    def test_reject_hidden_drift_in_frozen_sources_or_checks(self):
        f = self.plan / "owner.json"
        raw = f.read_bytes()
        altered = copy.deepcopy(self.manifest)
        altered["checks"][0]["expect"] = 50
        f.write_text(dump(altered))
        with self.assertRaises(Blocked):
            snap.load(self.project, self.plan)
        f.write_bytes(raw)
        (self.plan / "source" / "added.js").write_text("unexpected\n")
        with self.assertRaises(Blocked):
            snap.load(self.project, self.plan)

    def test_scope_envelope_limits_and_duplicate_change(self):
        change = {"path": "count.js", "content": "export const x=1;\n"}
        for result in (
            {"ticket": "t", "changes": [change], "score": 1},
            {"ticket": "t", "changes": [change, change]},
            {"ticket": "t", "changes": [dict(change, path="ui.js")]},
            {"ticket": "wrong", "changes": [change]},
            {"ticket": "t", "changes": []},
            {"ticket": "t", "changes": [dict(change, content="x " * 40000 + "\n")]},
        ):
            with self.assertRaises(Blocked):
                snap.apply(self.files, self.manifest, result, "t")

    def test_memory_scoped_and_private_answers_absent(self):
        self.project.remember("Present prices in dollars.")
        self.restart()
        self.request("local")
        packet = snap.read_json(self.home / "local-question.json")
        self.assertEqual(packet["project_notes"], ["Present prices in dollars."])
        self.assertNotIn("checks", dump(packet))
        self.assertNotIn("owner.json", dump(packet))
        self.assertNotIn("holdout", dump(packet))
        self.assertNotIn("seats(raw", dump(self.project.data))
        self.assertFalse(Project("separate", self.home).data["notes"])

    def test_codex_adapter_structured_changes_in_empty_process_fixture(self):
        out = self.home / "model.json"
        with patch("kryzz.backends.program", return_value=FAKE):
            rec = apps.ask(self.project, self.plan, out, self.budget(), model="test-model", live=True)
        self.assertEqual(rec["cli"], "codex-cli 0.0.0-fixture")
        generated = snap.read_json(out)
        self.assertEqual(len(generated["changes"]), 2)
        generated["changes"][0]["content"] = "export const q=9;\n"
        out.write_text(dump(generated))
        with self.assertRaisesRegex(Blocked, "Live result changed"):
            apps.check(self.project, self.plan, out, self.home / "review", self.budget())

    def test_no_cli_when_model_supplied_without_opt_in(self):
        with patch("kryzz.backends.program") as program, self.assertRaises(Blocked):
            apps.ask(
                self.project, self.plan, self.home / "model.json", self.budget(), model="test-model"
            )
        program.assert_not_called()

    def test_container_launch_has_no_volume_network_shell_or_pull(self):
        args = container.launch("sha256:" + "a" * 64, "kryzz-" + "0" * 24)
        for flag in (
            "--network=none",
            "--read-only",
            "--user=65534:65534",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--ipc=none",
            "--pull=never",
            "--permission",
            "--ulimit=nproc=16:16",
            "--ulimit=cpu=4:4",
            "--as=805306368:805306368",
        ):
            self.assertIn(flag, args)
        self.assertFalse(
            set(args) & {"--mount", "--volume", "-v", "sh", "--privileged", "--allow-child-process"}
        )
        self.assertNotIn("expect", container.WORKER)
        with self.assertRaises(Blocked):
            container.launch("node:latest", "kryzz-" + "1" * 24)

    def test_unavailable_runtime_or_bad_probe_fails_closed(self):
        reply = self.request("nocheck")
        with self.assertRaises(Blocked):
            apps.check(self.project, self.plan, reply, self.home / "verdict", self.budget())
        self.assertFalse((self.home / "verdict").exists())
        with (
            patch(
                "kryzz.container.observe",
                return_value={"uid": 0, "version": "v24.0", "seccomp": False, "limits": {}},
            ),
            self.assertRaises(Blocked),
        ):
            container.probe("local", self.budget())


class Lifecycle(Setup):
    def setUp(self):
        super().setUp()
        for method, value in [
            ("grade", grade_double),
            ("probe", lambda *a: None),
            ("runtime", lambda *a: "mock"),
        ]:
            stub = patch("kryzz.container." + method, new=value)
            stub.start()
            self.addCleanup(stub.stop)

    def test_failed_review_cannot_export_and_ticket_cannot_be_reused(self):
        row = self.scored("fail", "broken")
        self.assertFalse(row["passed"])
        with self.assertRaises(Blocked):
            apps.approve(self.project, self.plan, self.home / "fail", self.home / "export")
        with self.assertRaises(Blocked):
            apps.check(
                self.project,
                self.plan,
                self.home / "fail-reply.json",
                self.home / "other",
                self.budget(),
            )

    def test_tampered_review_or_diff_blocks_approval(self):
        self.scored()
        folder = self.home / "good"
        diff = folder / "candidate.diff"
        before = diff.read_bytes()
        diff.write_bytes(b"tampered")
        with self.assertRaises(Blocked):
            apps.approve(self.project, self.plan, folder, self.home / "export")
        diff.write_bytes(before)
        (folder / "candidate" / "view.js").write_text("export function changed(){}\n")
        with self.assertRaises(Blocked):
            apps.approve(self.project, self.plan, folder, self.home / "export")

    def test_verified_export_and_rollback_to_new_directory(self):
        row = self.scored()
        self.assertEqual(len(row["changes"]), 3)
        apps.approve(self.project, self.plan, self.home / "good", self.home / "accepted")
        self.restart()
        apps.rollback(self.project, self.plan, row["id"], self.home / "restored")
        self.assertEqual(snap.read_tree(self.home / "restored", list(self.files)), self.files)
        self.assertEqual(snap.read_tree(self.example / "source", list(self.files)), self.files)
        self.assertNotEqual(snap.read_tree(self.home / "accepted", list(self.files)), self.files)

    def test_blind_packets_only_differ_by_ticket_and_advice(self):
        pr, pair, v, h, _ = self.paired()
        groups = {}
        for f in (self.home / "blind").glob("*.json"):
            item = snap.read_json(f)
            self.assertNotIn("checks", dump(item))
            self.assertNotIn("holdout", dump(item))
            self.assertNotIn("validation", dump(item))
            item.pop("ticket")
            item.pop("reply_format")
            hint = item.pop("advice")
            groups.setdefault(digest(item), []).append(len(hint))
        self.assertEqual(len(groups), 2)
        self.assertTrue(all(sorted(v) == [0, 1] for v in groups.values()))
        with self.assertRaises(Blocked):
            exchange.prepare(self.project, pr["id"], v, h, self.home / "dup")
        with self.assertRaises(Blocked):
            apps.ask(self.project, h, self.home / "leak.json", self.budget())

    def test_extra_reply_and_reusing_cases_with_changed_source_blocked(self):
        pr, pair, v, h, answers = self.paired()
        (answers / "unexpected.json").write_text("{}")
        with self.assertRaises(Blocked):
            exchange.score(self.project, pair["id"], v, h, answers, self.budget())
        m = snap.read_json(v / "owner.json")
        m.update(id="alias-pair", goal="A distinct goal using repeated cases.")
        root = self.home / "alias"
        shutil.copytree(v / "source", root)
        with (root / "ui.js").open("a") as f:
            f.write("// another change\n")
        write_new(self.home / "alias.json", m, ".json")
        snap.freeze(self.project, self.home / "alias.json", root, self.home / "alias-plan")
        self.assertTrue(
            snap.fingerprints(m, snap.read_tree(root, m["files"]))
            & set(snap.ledger(self.project)["spent"])
        )

    def test_unattested_score_cannot_promote(self):
        pr, pair, v, h, answers = self.paired()
        verdict = exchange.score(self.project, pair["id"], v, h, answers, self.budget())
        self.assertEqual(verdict["state"], "measured-only")
        with self.assertRaises(Blocked):
            exchange.promote(self.project, pr["id"])

    def test_missing_or_swapped_arm_rejected_before_execution(self):
        _, pair, v, h, answers = self.paired()
        files = list(answers.iterdir())
        files[0].write_bytes(files[1].read_bytes())
        with patch("kryzz.container.grade") as grade, self.assertRaises(Blocked):
            exchange.score(self.project, pair["id"], v, h, answers, self.budget())
        grade.assert_not_called()

    def test_holdout_regression_vetoes_promotion(self):
        pr, pair, v, h, answers = self.paired()
        for f in answers.glob("*.json"):
            job = snap.read_json(self.home / "blind" / f.name)
            if "exercise 17" in job["task"]["goal"]:
                candidate = snap.read_json(f)
                candidate["changes"] = snap.read_json(
                    SOURCE / ("broken.json" if job["advice"] else "fixed.json")
                )
                f.write_text(dump(candidate))
        decision = exchange.score(
            self.project, pair["id"], v, h, answers, self.budget(), attest=True, model="test-fixture"
        )
        self.assertTrue(decision["results"]["holdout"]["lost"])
        self.assertEqual(decision["state"], "rejected")
        with self.assertRaises(Blocked):
            exchange.promote(self.project, pr["id"])

    def test_interrupt_after_sealing_prevents_retry(self):
        _, pair, v, h, answers = self.paired()
        with (
            patch("kryzz.container.grade", side_effect=KeyboardInterrupt()),
            self.assertRaises(KeyboardInterrupt),
        ):
            exchange.score(self.project, pair["id"], v, h, answers, self.budget())
        self.restart()
        with self.assertRaises(Blocked):
            exchange.score(self.project, pair["id"], v, h, answers, self.budget())

    def test_advice_transfer_to_unseen_project_requires_explicit_choice(self):
        self.project.remember("Internal storefront note.")
        pr, pair, v, h, answers = self.paired()
        exchange.score(
            self.project, pair["id"], v, h, answers, self.budget(), attest=True, model="test-fixture"
        )
        exchange.promote(self.project, pr["id"])
        self.restart()
        other = Project("library", self.home)
        other_src = self.home / "new-module"
        other_src.mkdir()
        (other_src / "capacity.js").write_text("export function allowed(n) { return n; }\n")
        m = dict(
            self.manifest,
            id="borrow-books",
            goal="Cap the number of books per borrower.",
            steps=["Apply membership limits."],
            files=["capacity.js"],
            editable=["capacity.js"],
            checks=[dict(c, file="capacity.js", name="allowed") for c in self.manifest["checks"][:2]],
        )
        write_new(self.home / "new.json", m, ".json")
        new_plan = self.home / "new-plan"
        snap.freeze(other, self.home / "new.json", other_src, new_plan)
        normal = apps.ask(other, new_plan, self.home / "none.json", Budget(other))
        self.assertEqual(normal["used"], [])
        shared = apps.ask(
            other, new_plan, self.home / "shared.json", Budget(other), from_project=self.project
        )
        self.assertEqual(shared["used"], ["quantity@1"])
        self.assertNotIn("Internal storefront", (self.home / "shared.json").read_text())
        exchange.revert(self.project, "quantity")
        self.assertFalse(apps.active(self.project))


@unittest.skipUnless(
    TARGET, "Set KRYZZ_TEST_IMAGE to a trusted local Linux Node 24 image to enable Docker checks."
)
class RealDocker(Setup):
    def setUp(self):
        super().setUp()
        container.bind(self.project, TARGET, self.budget())

    def test_real_multifile_failure_accept_and_rollback(self):
        bad = self.scored("bad", "broken")
        self.assertEqual(sum(bad["checks"].values()), 6)
        ok = self.scored()
        self.assertTrue(ok["passed"])
        apps.approve(self.project, self.plan, self.home / "good", self.home / "accepted")
        apps.rollback(self.project, self.plan, ok["id"], self.home / "restored")
        self.assertEqual(snap.read_tree(self.home / "restored", list(self.files)), self.files)

    def test_real_import_outside_graph_and_host_operations_denied(self):
        image = container.runtime(self.project)
        blocked = container.observe(
            image, dict(op="link", files={"a.js": "import fs from 'node:fs';"}), self.budget()
        )
        self.assertEqual(blocked, {"failed": True})
        observation = container.observe(
            image,
            dict(
                op="call",
                files={
                    "a.js": "export function types(){return [typeof process, typeof require, typeof fetch]}"
                },
                file="a.js",
                name="types",
                args=[],
            ),
            self.budget(),
        )
        self.assertEqual(observation, {"value": ["undefined"] * 3})

    def test_real_four_disposable_candidate_evaluations_on_test_only_tasks(self):
        pr, pair, v, h, answers = self.paired()
        result = exchange.score(self.project, pair["id"], v, h, answers, self.budget())
        self.assertEqual(result["state"], "measured-only")
        self.assertTrue(all(r["improved"] for r in result["results"].values()))
        with self.assertRaises(Blocked):
            exchange.promote(self.project, pr["id"])
