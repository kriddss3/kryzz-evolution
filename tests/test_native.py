"""Native engine boundary, offline replay and optional pinned OpenCode + Node integration."""

import io
import os
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from test_routes import IMAGE, ROOT, Session, W

from kryzz import apps, cli, console, desktop, flow, gateway, native, native_box, providers, snapshot
from kryzz.core import Blocked, Budget, Project, digest, dump, parse

NATIVE_IMAGE = os.environ.get("KRYZZ_NATIVE_IMAGE")
PIN = "sha256:" + "e" * 64
NAME = "kryzz-" + "1" * 24
GOLDEN = ROOT / "docs" / "native.contract.json"


def call(name, args):
    return dict(type="function", id="call", function=dict(name=name, arguments=dump(args)))


def request(broker):
    messages = [
        dict(role="system", content=native.SYSTEM + "\nCLI environment data"),
        dict(role="user", content=broker.prompt),
    ]
    fields = dict(
        read="path offset limit",
        edit="path oldString newString replaceAll",
        write="path content",
        shell="command",
        subagent="name",
    )
    functions = []
    for name, keys in fields.items():
        params = dict(
            properties={key: dict(type="string") for key in keys.split()}, required=[keys.split()[0]]
        )
        functions.append(dict(type="function", function=dict(name=name, parameters=params)))
    for previous, _ in broker.history:
        messages.extend(
            [
                dict(role="assistant", tool_calls=[previous]),
                dict(role="tool", tool_call_id=previous["id"], content="File saved"),
            ]
        )
    return dict(model=broker.model, stream=True, messages=messages, tools=functions)


class Boundary(Session):
    def setUp(self):
        super().setUp()
        self.case = parse(GOLDEN.read_bytes())
        self.packet = self.case["packet"]
        self.events = []

    def broker(self, service="deepseek", **options):
        route = providers.profile("build", "native", service + "/example", **options)
        return native.Broker(self.p, route, self.packet, 2, lambda k, **kw: self.events.append(k))

    def test_tool_calls_exact_read_edit_and_command_scope(self):
        files = self.packet["source"]
        edit = self.packet["task"]["editable"]
        for name, args in self.case["rejected_calls"]:
            with self.assertRaises(Blocked, msg=name):
                native.tool_call(call(name, args), files, edit)
        for path in ("view.js", native.ROOT + "view.js"):
            approved, target = native.tool_call(call("read", dict(path=path)), files, edit)
            self.assertEqual(target, "view.js")
            self.assertEqual(
                parse(approved["function"]["arguments"]), dict(path=native.ROOT + "view.js")
            )
        approved, target = native.tool_call(
            call("shell", dict(command="wc -l view.js", description="custom")), files, edit
        )
        self.assertNotIn("custom", dump(approved))
        for args in [
            dict(path="view.js", offset=0),
            dict(path="view.js", limit=True),
            dict(path="view.js", extra="arg"),
        ]:
            with self.assertRaises(Blocked):
                native.tool_call(call("read", args), files, edit)

    def test_deny_first_policy_and_disallowed_native_snapshot(self):
        cfg = native.configuration("example", self.packet["source"], ["view.js"], 4)
        self.assertEqual(cfg["permissions"][0], dict(action="*", resource="*", effect="deny"))
        self.assertEqual(cfg["agents"]["kryzz"]["steps"], 4)
        allowed = {x["resource"] for x in cfg["policies"] if x["effect"] == "allow"}
        self.assertEqual(
            allowed,
            {
                "kryzzroute",
                "read:help.js",
                "read:view.js",
                "edit:view.js",
                "shell:pwd",
                "shell:wc -l view.js",
                "shell:wc -l help.js",
            },
        )
        self.assertEqual(cfg["share"], "disabled")
        self.assertNotIn("https:", dump(cfg))
        self.packet["source"]["opencode.json"] = "{}\n"
        with self.assertRaises(Blocked):
            self.broker()

    def test_container_no_mount_caps_image_pin_and_missing_quota(self):
        args = native_box.command(PIN, NAME)
        self.assertTrue(
            {
                "--network=none",
                "--read-only",
                "--user=65534:65534",
                "--cap-drop=ALL",
                "--log-driver=none",
                "--memory=1g",
                "--cpus=2",
                "--pids-limit=150",
                "--pull=never",
                "--security-opt=no-new-privileges",
            }
            <= set(args)
        )
        self.assertFalse(
            any(
                s.startswith(("-v", "--volume", "--mount", "--privileged", "--publish")) for s in args
            )
        )
        for pin, name in [("mutable:latest", NAME), (PIN, "bad")]:
            with self.assertRaises(Blocked):
                native_box.command(pin, name)
        self.p.data["native_runtime"] = dict(
            image=PIN, worker=digest(native_box.WORKER), live_supported=False
        )
        with self.assertRaises(Blocked):
            native_box.runtime(self.p)
        self.assertEqual(native_box.runtime(self.p, True), PIN)
        self.p.data["native_runtime"].update(live_supported=True, worker="changed")
        with self.assertRaises(Blocked):
            native_box.runtime(self.p)

    def test_unsafe_image_rejected_before_probe(self):
        for config in [
            dict(Entrypoint=["run"]),
            dict(Volumes={"/work": {}}),
            dict(Healthcheck={"Test": ["CMD"]}),
            dict(Env=["EXTRA=bad"]),
        ]:
            with (
                patch(
                    "kryzz.container.docker",
                    return_value=dump(dict(Os="linux", Id=PIN, Config=config)),
                ),
                patch.object(native_box, "exchange") as probe,
                self.assertRaises(Blocked),
            ):
                native_box.bind(self.p, "bad:example", Budget(self.p))
            probe.assert_not_called()

    def test_scoped_roles_exact_budget_authority_and_no_fallback(self):
        for role, model in [
            ("critic", "groq/example"),
            ("build", "deepseek/auto"),
            ("build", "local/model"),
            ("build", "openrouter/example"),
            ("build", "example"),
        ]:
            with self.assertRaises(Blocked):
                self.configure(role, "native", model)
        self.configure("build", "native", "deepseek/example")
        self.configure("critic", "groq", "example")
        settings = providers.routes(self.p)
        with (
            patch.dict(
                os.environ, {"DEEPSEEK_API_KEY": "fixture", "GROQ_API_KEY": "fixture"}, clear=True
            ),
            patch.object(native, "request_api") as send,
        ):
            self.assertEqual(providers.approve_budget(settings, True, True, 7, steps=6), 7)
            for steps, cap, live, spend in [
                (6, 6, True, True),
                (6, 7, False, True),
                (6, 7, True, False),
                (9, 10, True, True),
                (1, 7, True, True),
                (None, 7, True, True),
            ]:
                with self.assertRaises(Blocked):
                    providers.approve_budget(settings, live, spend, cap, steps=steps)
            for allowed in (False, True):
                with self.assertRaises(Blocked):
                    flow.cycle(
                        self.p,
                        self.plan,
                        self.out,
                        cap=7,
                        steps=6,
                        live=True,
                        spend=True,
                        allow_native=allowed,
                    )
            del os.environ["DEEPSEEK_API_KEY"]
            with self.assertRaises(Blocked):
                providers.approve_budget(settings, True, True, 7, steps=6)
            send.assert_not_called()
            self.assertFalse(self.out.exists())

    def test_fixture_cannot_accept_another_task_or_search(self):
        self.p.data["native_runtime"] = dict(
            image=PIN, worker=digest(native_box.WORKER), live_supported=False
        )
        for extra in [{}, dict(live=True), dict(spend=True), dict(references=["untrusted"])]:
            with patch.object(native_box, "exchange") as launch, self.assertRaises(Blocked):
                flow.cycle(
                    self.p,
                    self.plan,
                    self.out,
                    fixture={"view.js": "changed\n"},
                    cap=0,
                    steps=6,
                    allow_native=True,
                    **extra,
                )
            launch.assert_not_called()

    def test_model_input_rebuilt_and_history_must_match(self):
        b = self.broker()
        r = request(b)
        filtered = b.sanitized(r)
        for token in ("CLI environment data", "subagent", "export const", "owner.json"):
            self.assertNotIn(token, dump(filtered))
        self.assertEqual(len(filtered["tools"]), 4)
        for change in [
            dict(model="other"),
            dict(stream=False),
            dict(messages=[]),
            dict(tools=[]),
            dict(messages=r["messages"] + [{"role": "user", "content": "other"}]),
        ]:
            with self.assertRaises(Blocked):
                b.sanitized(dict(r, **change))

    def test_malformed_or_extra_events_blocked(self):
        b = self.broker()
        b.handle(dict(type="event", event="step_start", session="s", message="m"))
        for event, session, message in [
            ("step_start", "s", "m"),
            ("text", "s", "other"),
            ("tool_use", "s", "m"),
            ("text", "t", "m"),
            ("unknown", "s", "m"),
        ]:
            with self.assertRaises(Blocked):
                b.handle(dict(type="event", event=event, session=session, message=message))
        with (
            patch.object(native_box, "exchange", return_value=({}, self.packet["source"])),
            self.assertRaises(Blocked),
        ):
            b.run(PIN, "case")

    def test_stop_and_token_reservation_precede_transport(self):
        with patch.object(native, "request_api") as send:
            b = self.broker(tokens=64, output=32)
            with self.assertRaises(Blocked):
                b.request(request(b))
            b = self.broker()
            self.p.stop()
            with self.assertRaises(Blocked):
                b.request(request(b))
            send.assert_not_called()

    def test_mismatch_excess_usage_and_duplicate_tool_rejected(self):
        first = self.case["completions"][0]
        msg = first["choices"][0]["message"]
        two = dict(message=dict(msg, tool_calls=msg["tool_calls"] * 2), finish_reason="tool_calls")
        for change in [
            dict(model="other"),
            dict(usage=dict(prompt_tokens=1, completion_tokens=8000)),
            dict(usage=dict(prompt_tokens=24000, completion_tokens=1)),
            dict(choices=[two]),
            dict(choices=[]),
        ]:
            b = self.broker()
            with (
                patch.object(native, "request_api", return_value=dict(first, **change)),
                self.assertRaises(Blocked),
            ):
                b.request(request(b))
        b = self.broker()
        with patch.object(native, "request_api", return_value=first):
            b.request(request(b))
            with self.assertRaises(Blocked):
                b.request(request(b))

    def test_golden_two_turn_replay_at_three_fixed_https_origins(self):
        def bridge(image, budget, init, callback):
            self.assertFalse(init["fixture"])
            self.assertNotIn("owner.json", dump(init))
            for i, reason in enumerate(["tool-calls", "stop"]):
                base = dict(type="event", session="session", message=str(i))
                callback(dict(base, event="step_start"))
                reply = callback(dict(type="request", request=request(b)))
                self.assertTrue(reply["sse"].endswith("data: [DONE]\n\n"))
                if i == 0:
                    callback(
                        dict(
                            base, event="tool_use", call="action_1", tool="write", status="completed"
                        )
                    )
                callback(dict(base, event="step_finish", reason=reason))
            updated = init["files"].copy()
            updated["view.js"] = self.case["expected"]["changes"][0]["content"]
            return dict(version="v2.6.7", cgroup=True), updated

        def wire(cmd, wd, data, budget, **kw):
            self.assertEqual(kw["credential"], variable)
            self.assertEqual(Path(cmd[-1]).name, "gateway.py")
            self.assertNotIn("mock-authorization", data.decode())
            packet = parse(data)
            return gateway.post(packet["route"], packet["prompt"], native=packet["native"])

        for route in providers.NATIVE_SERVICES:
            self.events = []
            b = self.broker(route)
            host, path, variable = gateway.CLOUD[route]
            with (
                patch.dict(os.environ, {variable: "mock-authorization"}),
                patch.object(native_box, "exchange", side_effect=bridge),
                patch.object(native, "transport", side_effect=wire),
                patch("http.client.HTTPSConnection") as https,
            ):
                conn = https.return_value
                response = conn.getresponse.return_value
                response.status = 200
                response.read.side_effect = [dump(d).encode() for d in self.case["completions"]]
                answer, proof = b.run(PIN, "case")
                self.assertEqual(answer, self.case["expected"])
                self.assertEqual(self.events, self.case["event_kinds"])
                self.assertEqual(
                    proof["usage"], dict(input_tokens=670, output_tokens=40, cost_usd=None)
                )
                self.assertEqual(proof["calls"], 2)
                self.assertEqual(proof["service"], route)
                self.assertEqual(https.call_count, 2)
                self.assertEqual(https.call_args.args, (host,))
                self.assertTrue(https.call_args.kwargs["context"].check_hostname)
                for i, entry in enumerate(conn.request.call_args_list):
                    method, url, raw, headers = entry.args
                    self.assertEqual((method, url), ("POST", path))
                    self.assertTrue(headers["Authorization"].endswith(os.environ[variable]))
                    body = parse(raw)
                    self.assertEqual(body["model"], "example")
                    self.assertEqual("tools" in body, i == 0)
                    self.assertEqual("response_format" in body, False)
                    self.assertEqual(body["stream"], False)
                    self.assertNotIn("CLI environment", dump(body))
                    self.assertNotIn("mock-authorization", dump(proof))
                    self.assertNotIn("subagent", dump(body))

    def test_paired_desktop_metadata_legacy_and_mismatch(self):
        path = (
            self.root
            / "bundle"
            / "bin"
            / ("kryzz-desktop.exe" if os.name == "nt" else "kryzz-desktop")
        )
        path.parent.mkdir(parents=True)
        path.write_bytes(b"fixture")
        path.chmod(0o700)
        path.with_name("kryzz-desktop.version").write_text("0.3.0")
        source = path.parent.parent / "core" / "kryzz"
        source.mkdir(parents=True)
        (path.parent.parent / "LICENSE").write_text("fixture")
        for name in ("__main__.py", "cli.py"):
            (source / name).touch()
        (source / "__init__.py").write_text('__version__ = "0.3.0"\n')
        with patch.object(desktop.subprocess, "Popen") as spawn:
            self.assertEqual(desktop.launch(path, check=True)["bridge"], "paired-0.3")
            (source / "__init__.py").write_text('__version__ = "0.4.0"\n')
            with self.assertRaises(Blocked):
                desktop.launch(path)
            spawn.assert_not_called()

    def test_references_shared_only_on_explicit_native_build(self):
        for args in [dict(references=["x"]), dict(steps=3)]:
            with self.assertRaises(Blocked):
                flow.cycle(self.p, self.plan, self.out, **args)
        for extra in [["--references", "receipt.json"], ["--share-references"]]:
            with patch.object(flow, "cycle") as invoke, patch("sys.stderr", new=io.StringIO()):
                self.assertEqual(
                    cli.main(
                        [
                            "--home",
                            str(self.root),
                            "-p",
                            "workshop",
                            "app",
                            "cycle",
                            str(self.plan),
                            "--out",
                            str(self.out),
                            *extra,
                        ]
                    ),
                    2,
                )
                invoke.assert_not_called()

    def test_progress_cursor_ignores_unrecorded_content(self):
        record = dict(
            events=[dict(seq=1), dict(seq=2)], routes={}, state="checking", ignored="hidden"
        )
        snapshot.ledger(self.p)["cycles"] = {"fixture": record}
        self.p.save("cycle-checking", "fixture")
        current = flow.stream(Project(self.p.name, self.root), after=1)
        self.assertEqual(current["cursor"], 2)
        self.assertEqual(current["events"], [dict(seq=2)])
        self.assertNotIn("hidden", dump(current))
        with self.assertRaises(Blocked):
            flow.stream(self.p, after=-1)


@unittest.skipUnless(
    IMAGE and NATIVE_IMAGE, "Set both local Docker image variables for the real tool loop."
)
class DockerNative(unittest.TestCase):
    def test_pinned_binary_workshop_review_and_rollback_across_reloads(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve()

        def app(*args):
            output = io.StringIO()
            with redirect_stdout(output):
                rc = cli.main(
                    ["--home", str(root / "home"), "-p", "offline", "--json", "app", *map(str, args)]
                )
            self.assertEqual(rc, 0)
            return parse(output.getvalue())

        dest = root / "work"
        original = {x.name: x.read_bytes() for x in (W / "source").iterdir() if x.is_file()}
        app("runtime", "--image", IMAGE)
        info = app("native-runtime", "--image", NATIVE_IMAGE)
        if not info["live_supported"]:
            # Confirm the second, in-session boundary refuses even a non-project stub.
            with self.assertRaisesRegex(Blocked, "verified cgroup"):
                native_box.exchange(
                    info["image"], Budget(Project("offline", root / "home")), {"fixture": False}
                )

        with patch.object(
            native, "request_api", side_effect=AssertionError("A fixture cannot use a model")
        ):
            record = app("native-demo", W, "--out", dest)
        proof = record["proof"]["build"]
        self.assertTrue(record["fixture"] and record["passed"])
        self.assertEqual(proof["cli"], info["cli"])
        self.assertEqual(
            (proof["steps"], proof["tool_calls"], proof["calls"], proof["tool_errors"]), (6, 5, 0, 0)
        )
        self.assertEqual(record["attempts"], 0)
        feed = app("events")
        self.assertEqual(feed["schema"], "kryzz.events/v1")
        self.assertEqual(feed["state"], "complete")
        self.assertTrue(feed["fixture"])
        self.assertEqual(feed["events"][5:], app("events", record["id"], "--after", "5")["events"])
        self.assertEqual(list(range(1, feed["cursor"] + 1)), [e["seq"] for e in feed["events"]])
        self.assertTrue(all(e["parent_id"] is None for e in feed["events"]))
        self.assertEqual(
            [e["tool"] for e in feed["events"] if e["kind"] == "tool"],
            ["shell", "read", "edit", "write", "write"],
        )
        verdict = next(e for e in feed["events"] if e["kind"] == "verdict")
        self.assertEqual(len(verdict["checks"]), 8)
        self.assertTrue(all(verdict["checks"].values()))
        review = dest / "session" / "review"
        delta = (review / "candidate.diff").read_bytes()
        self.assertEqual(verdict["diff_sha256"], digest(delta))
        self.assertEqual(delta.count(b"+++ b/"), 3)
        self.assertNotIn("export function", dump(feed))
        self.assertEqual((W / "source" / "count.js").read_bytes(), original["count.js"])
        self.assertEqual(feed["step_cap"], 6)
        self.assertEqual(feed["attempts"], 0)
        self.assertEqual(feed["proposal"], record["proposal"])
        state = console.snapshot(Project("offline", root / "home"))
        for width in (24, 44, 68, 103):
            panel = console.frame(state, width=width, ascii_only=True)
            self.assertTrue(all(len(s) <= width for s in panel.splitlines()))
            self.assertIn("6/6 turns", panel)
            self.assertIn("OFFLINE DEMO", panel)
        self.assertTrue(record["proposal"])
        self.assertFalse(apps.active(Project("offline", root / "home")))
        accepted = app("approve", dest / "plan", review, "--out", root / "accepted")
        self.assertEqual(accepted["status"], "approved")
        restored = app("rollback", dest / "plan", accepted["id"], "--out", root / "restored")
        self.assertEqual(restored["status"], "rolled-back")
        self.assertEqual(original, {x.name: x.read_bytes() for x in (root / "restored").iterdir()})
