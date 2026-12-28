"""Offline end-to-end demonstration. All tasks and generated edits are synthetic."""

import os
import subprocess
import sys
from pathlib import Path

from .backends import Backend
from .core import Budget, Project, parse, read, register, require, write_new
from .engine import approve, evolve, review_run, run, uid


def labels():
    specs = [
        (
            "page",
            "train",
            False,
            "-",
            [["  West Gate  ", "west-gate"], ["Warm   Welcome", "warm-welcome"]],
        ),
        (
            "profile",
            "validation",
            False,
            "_",
            [["Ada\tLovelace", "ada_lovelace"], [" Mike ", "mike"]],
        ),
        ("level", "validation", True, "-", [["River Park", "river-park"], ["  Tower ", "tower"]]),
        (
            "asset",
            "validation",
            False,
            ".",
            [["Bay    City", "bay.city"], ["Port\tEast", "port.east"]],
        ),
        (
            "route",
            "holdout",
            False,
            "/",
            [[" Lake\t View ", "lake/view"], ["The   Pier", "the/pier"]],
        ),
        ("room", "holdout", True, "_", [["Look Out", "look_out"], ["Lobby", "lobby"]]),
        (
            "channel",
            "holdout",
            False,
            "-",
            [["Oak\nBrook", "oak-brook"], ["Cafe    Blue", "cafe-blue"]],
        ),
    ]
    tasks = []
    for key, split, protected, sep, cases in specs:
        tasks.append(
            dict(
                id=key,
                group="labels-" + key,
                split=split,
                protected=protected,
                tags=["word-joins", "text"],
                goal=f"Make a lowercase {key} key using {sep!r} between words. Ignore surrounding whitespace.",
                source=f"def {key}_key(text):\n    return text.lower().replace(' ', {sep!r})\n",
                checks=[{"args": [x], "expect": y} for x, y in cases],
            )
        )
    return {"schema": "kryzz.tasks/v1", "id": "label-fixture", "tasks": tasks}


def summaries(p):
    return {k: v["summary"] for k, v in p["evidence"].items()}


def demo(home, name=None):
    project = Project(name or uid("demo"), home)
    require(project.rev == 0, "Use a fresh project for demo, or omit --project.")
    suite = project.root / "fixture.json"
    write_new(suite, labels(), ".json")
    register(project, suite, create=True)
    project.remember("Use separators from the public label specification.")

    def fixture():
        return Backend("fixture", Budget(project, calls=14))

    before = run(project, suite, "page", fixture(), out=project.root / "first.diff")
    require(not before["passed"], "Expected the baseline to fail.")
    good = review_run(project, before["id"])
    bad = review_run(project, before["id"], tactic="compact")
    rejected = evolve(project, suite, bad["id"], fixture())
    require(
        rejected["state"] == "rejected" and "holdout" not in rejected["evidence"],
        "The harmful change escaped validation.",
    )
    qualified = evolve(project, suite, good["id"], fixture())
    require(qualified["state"] == "eligible", "Improvement was not reproduced.")
    promoted = approve(project, good["id"])
    # Fresh interpreter invokes the same command the operator can run.
    command = [
        sys.executable,
        "-m",
        "kryzz",
        "--home",
        str(project.root.parent),
        "--project",
        project.name,
        "--json",
        "run",
        str(suite),
        "page",
        "--backend",
        "fixture",
        "--out",
        str(project.root / "retry.diff"),
    ]
    env = {
        k: os.environ[k]
        for k in ("SystemRoot", "WINDIR", "TEMP", "TMP", "PATH", "LANG", "HOME", "USERPROFILE")
        if k in os.environ
    }
    result = subprocess.run(
        command, capture_output=True, env=env, timeout=30, cwd=Path(__file__).resolve().parents[1]
    )
    require(result.returncode == 0, "Demo subprocess failed to verify the retry.")
    after = parse(result.stdout)
    require(
        after["passed"] and after["used"] == ["word-joins@1"] and after["id"] != before["id"],
        "Fresh process did not retrieve the promoted skill.",
    )
    reopened = Project(project.name, home)
    require(after["id"] in reopened.data["runs"], "Retry was not persisted.")
    # Distinct task after restart, never part of the trained or evaluated suite.
    follow = {
        "schema": "kryzz.tasks/v1",
        "id": "new-work",
        "tasks": [
            {
                "id": "kiosk",
                "group": "kiosk-keys",
                "split": "train",
                "protected": False,
                "goal": "Normalize a kiosk label to lowercase using a colon between words.",
                "tags": ["word-joins"],
                "source": "def kiosk_key(label):\n    return label.lower().replace(' ', ':')\n",
                "checks": [{"args": ["New    arrival"], "expect": "new:arrival"}],
            }
        ],
    }
    follow_path = project.root / "kiosk.json"
    write_new(follow_path, follow, ".json")
    register(reopened, follow_path, create=True)
    next_task = run(
        reopened,
        follow_path,
        "kiosk",
        Backend("fixture", Budget(reopened, calls=1)),
        out=project.root / "kiosk.diff",
    )
    require(next_task["passed"] and next_task["used"] == after["used"], "Transfer task failed.")
    return dict(
        followup=next_task,
        mode="OFFLINE FIXTURE",
        project=project.name,
        state_dir=str(project.root),
        suite=str(suite),
        first=before,
        proposed_diff=good["diff"],
        bad={"proposal": bad["id"], "state": rejected["state"], "scores": summaries(rejected)},
        promotion=promoted,
        comparison=summaries(qualified),
        fresh_process=after,
        patch=read(project.root / "retry.diff").decode(),
        model_calls=0,
        cost_usd=0,
    )
