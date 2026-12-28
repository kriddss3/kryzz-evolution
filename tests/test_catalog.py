"""Contract tests with real loopback I/O. All model responses and TLS connections are synthetic."""

import http.client
import io
import os
import ssl
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import Mock, patch
from urllib.parse import urlsplit

from test_routes import IMAGE, Session, W, chat, events

from kryzz import (
    apps,
    catalog,
    cli,
    console,
    container,
    flow,
    gateway,
    opencode,
    process,
    providers,
    relay,
    snapshot,
)
from kryzz.core import Blocked, Project, digest, dump, parse

# Independent expected destinations so an accidental hostname or path change fails.
DESTINATIONS = dict(
    line.split()
    for line in """
deepseek api.deepseek.com
openai api.openai.com/v1
anthropic api.anthropic.com/v1
gemini generativelanguage.googleapis.com/v1beta/openai
xai api.grok.com/v1
mistral api.mistral.ai/v1
groq api.groq.com/openai/v1
cerebras api.cerebras.ai/v1
together api.together.ai/v1
fireworks api.fireworks.ai/inference/v1
nvidia integrate.api.nvidia.com/v1
moonshot api.moonshot.ai/v1
zai api.z.ai/api/paas/v4
minimax api.minimax.io/v1
cohere api.cohere.ai/compatibility/v1
sambanova api.sambanova.ai/v1
nebius api.tokenfactory.nebius.com/v1
siliconflow api.siliconflow.com/v1
novita api.novita.ai/openai/v1
hyperbolic api.hyperbolic.ai/inference/v1
deepinfra api.deepinfra.com/v1/openai
chutes llm.chutes.ai/v1
baseten inference.baseten.co/v1
scaleway api.scaleway.ai/v1
ovhcloud oai.endpoints.kepler.ai.cloud.ovh.net/v1
upstage api.upstage.ai/v1
inception api.inceptionlabs.ai/v1
featherless api.featherless.ai/v1
venice api.venice.ai/api/v1
friendli api.friendli.ai/serverless/v1
morph api.morphllm.com/v1
""".strip().splitlines()
)
SCHEMA = {"required": ["observation"]}
EXAMPLE = {"observation": "Check capacity before quoting the total."}
ACCOUNTS = {k.upper() + "_API_KEY": "synthetic-" + k for k in DESTINATIONS}
TASK = "Return the requested JSON object."


def send(port, nonce, model, prompt, **extra):
    request = dict(
        model=model,
        stream=True,
        messages=[
            dict(role="system", content=opencode.SYSTEM + " example local context"),
            dict(role="user", content=prompt),
            dict(role="assistant", content="Only the final reply remains."),
        ],
        **extra,
    )
    client = http.client.HTTPConnection("127.0.0.1", port, timeout=4)
    try:
        client.request(
            "POST",
            "/v1/chat/completions",
            dump(request).encode(),
            {"Authorization": "Bearer " + nonce},
        )
        response = client.getresponse()
        return response.status, response.read()
    finally:
        client.close()


def simulated_cli(argv, wd, raw, budget, **options):
    assert options["isolated_home"] and options["credential"] is None
    if "--version" in argv:
        return b"opencode v2.6.7"
    if "--help" in argv:
        return b"--standalone --model --agent --format --title"
    cfg = Path(wd, "opencode.jsonc").read_text()
    assert options["loopback_key"] not in cfg and "_API_KEY" not in cfg
    route = parse(cfg)["providers"]["kryzzroute"]
    dest = urlsplit(route["settings"]["baseURL"])
    assert dest.hostname == "127.0.0.1" and route["env"] == ["KRYZZ_LOCAL_STUB"]
    model = argv[argv.index("--model") + 1].split("/", 1)[1]
    assert list(route["models"]) == [model]
    status, reply = send(dest.port, options["loopback_key"], model, raw.decode())
    if status != 200:
        raise Blocked("No usable response.")
    row = parse(reply.splitlines()[0].removeprefix(b"data: "))
    return events(parse(row["choices"][0]["delta"]["content"]))


def intercepted(argv, wd, payload, budget, **options):
    assert argv[1:4] == ["-I", "-S", "-B"]
    assert Path(argv[4]).name == "gateway.py"
    packet = parse(payload)
    env = process.environment(credential=options["credential"])
    assert set(env).intersection(catalog.CREDENTIALS) == {
        packet["route"]["provider"].upper() + "_API_KEY"
    }
    return gateway.post(packet["route"], packet["prompt"])


class Automatic(Session):
    def contract(self, name):
        model = "accounts/example/models/text" if name == "fireworks" else "test-model"
        url = urlsplit("https://" + DESTINATIONS[name] + "/chat/completions")
        variable = name.upper() + "_API_KEY"
        for engine in (False, True):
            selected = providers.profile(
                "critic",
                "opencode" if engine else name,
                name + "/" + model if engine else model,
                output=147,
                tokens=1024,
            )
            with self.subTest(engine=engine), patch.dict(os.environ, ACCOUNTS):
                for live, spend, cap in [(False, True, 1), (True, False, 1), (True, True, 0)]:
                    with self.assertRaises(Blocked):
                        providers.approve_budget({"critic": selected}, live, spend, cap)
                with patch.dict(os.environ, {variable: ""}), self.assertRaises(Blocked):
                    providers.approve_budget({"critic": selected}, True, True, 1)
                with (
                    patch("kryzz.opencode.binary", return_value="opencode"),
                    patch("kryzz.opencode.transport", side_effect=simulated_cli) as oc,
                    patch("kryzz.providers.transport", side_effect=intercepted) as worker,
                    patch("kryzz.gateway.http.client.HTTPSConnection") as tls,
                ):
                    client = tls.return_value
                    response = client.getresponse.return_value
                    response.status = 200
                    response.read.return_value = dump(chat(EXAMPLE, model)).encode()
                    data, proof = providers.invoke(
                        self.p, selected, TASK, SCHEMA, live=True, spend=True
                    )
                    self.assertEqual(data, EXAMPLE)
                    self.assertEqual(oc.call_count, 3 if engine else 0)
                    self.assertEqual(worker.call_count, 1)
                    self.assertEqual(tls.call_count, 1)
                    self.assertEqual(tls.call_args.args, (url.hostname,))
                    self.assertEqual(tls.call_args.kwargs["context"].verify_mode, ssl.CERT_REQUIRED)
                    self.assertTrue(tls.call_args.kwargs["context"].check_hostname)
                    self.assertEqual(client.request.call_count, 1)
                    method, path, body, headers = client.request.call_args.args
                    self.assertEqual((method, path), ("POST", url.path))
                    self.assertEqual(headers["Authorization"], "Bearer " + ACCOUNTS[variable])
                    packet = parse(body)
                    self.assertEqual(packet["model"], model)
                    self.assertFalse(packet["stream"])
                    self.assertNotIn("tools", packet)
                    self.assertNotIn("provider", packet)
                    expected = opencode.SYSTEM + "\n" + TASK if engine else TASK
                    self.assertEqual(packet["messages"], [{"role": "user", "content": expected}])
                    field = (
                        "max_completion_tokens"
                        if name in ("groq", "cerebras", "openai", "xai", "minimax")
                        else "max_tokens"
                    )
                    self.assertEqual(packet[field], 147)
                    self.assertEqual("response_format" in packet, name == "deepseek")
                    if name == "deepseek":
                        self.assertEqual(packet["thinking"], {"type": "disabled"})
                    self.assertEqual(proof["endpoint"], url.geturl())
                    self.assertEqual(proof["service"], name)
                    self.assertEqual(proof["usage"]["output_tokens"], 8)
                    self.assertNotIn(
                        ACCOUNTS[variable], dump(proof) + dump(self.p.data) + body.decode()
                    )


def check_service(name):
    def test(self):
        self.contract(name)

    return test


for service in DESTINATIONS:
    setattr(Automatic, "test_" + service + "_direct_and_opencode", check_service(service))


class Directory(Session):
    def test_distinct_names_hosts_accounts_and_help(self):
        self.assertEqual(len(DESTINATIONS), 31)
        self.assertEqual(set(DESTINATIONS), {r.id for r in catalog.ADDED})
        self.assertEqual(len({r.host for r in catalog.ENDPOINTS.values()}), 33)
        self.assertEqual(len(catalog.CREDENTIALS), 33)
        for row in catalog.ADDED:
            self.assertTrue(row.docs.startswith("https://"))
            self.assertEqual(row.origin, "https://" + DESTINATIONS[row.id])
        for role in providers.ROLES:
            for mode in ("api", "opencode"):
                self.assertEqual(providers.directory(new=True, role=role, via=mode)["count"], 31)
        self.assertEqual(providers.directory("alibaba", via="api")["count"], 0)
        self.assertEqual(providers.directory("rules", role="build")["count"], 0)
        self.assertEqual(providers.directory("manual", role="critic")["count"], 0)
        self.assertEqual(providers.directory("gemini", via="cli")["count"], 0)
        self.assertEqual(providers.directory("openrouter", via="opencode")["count"], 0)
        self.assertEqual(providers.directory("KIMI")["providers"][0]["id"], "moonshot")
        self.assertEqual(providers.directory("GLM")["providers"][0]["id"], "zai")
        self.assertEqual(providers.directory("missing")["count"], 0)

    def test_search_cli_does_not_touch_project_or_credentials(self):
        root = self.root / "absent"
        for args in (["providers", "--new", "--via", "opencode"], ["app", "providers", "deepseek"]):
            out = io.StringIO()
            with (
                redirect_stdout(out),
                patch.dict(os.environ, ACCOUNTS),
                patch("kryzz.providers.invoke") as tx,
            ):
                self.assertEqual(cli.main(["--home", str(root), "--json", *args]), 0)
            self.assertFalse(root.exists())
            tx.assert_not_called()
            self.assertNotIn("synthetic-deepseek", out.getvalue())
            data = parse(out.getvalue())
            self.assertEqual(data["count"], 31 if args[0] == "providers" else 1)
            self.assertEqual(data["providers"][0]["variable"], "DEEPSEEK_API_KEY")

    def test_interactive_setup_search_and_restart(self):
        inputs = [
            "setup",
            "build",
            "?deepseek",
            "opencode",
            "deepseek/fixture",
            "routes",
            "providers kimi",
            "exit",
        ]
        out = io.StringIO()
        with (
            patch.dict(os.environ, {"NO_COLOR": "1"}),
            redirect_stdout(out),
            patch("builtins.input", side_effect=inputs),
        ):
            self.assertEqual(cli.main(["--home", str(self.root), "-p", "workshop", "shell"]), 0)
        displayed = out.getvalue()
        self.assertIn("DEEPSEEK_API_KEY", displayed)
        self.assertIn("MOONSHOT_API_KEY", displayed)
        self.assertNotIn("\033", displayed)
        self.assertEqual(
            providers.routes(Project("workshop", self.root))["build"]["model"], "deepseek/fixture"
        )

    def test_catalog_width_no_ansi_or_clipping(self):
        for query in ("", "mistral", "deep", "missing", "ovhcloud"):
            for width in (24, 32, 45, 58, 74, 76, 88, 100, 120):
                view = console.catalog_frame(providers.directory(query), width, ascii_only=True)
                self.assertTrue(view.isascii())
                self.assertNotIn("\033", view)
                self.assertLessEqual(max(map(len, view.splitlines())), width)

    def test_reject_implicit_routing_custom_hosts_and_bad_paths(self):
        for model in [
            "deepseek",
            "deepseek/",
            "deepseek//r",
            "deepseek/auto:x",
            "deepseek/x/../y",
            "deepseek/--flag",
            "deepseek/a/",
            "openrouter/vendor/name",
            "zai/auto",
            "zai/http://server",
            "deepseek/agent?key",
        ]:
            with self.assertRaises(Blocked):
                providers.profile("critic", "opencode", model)
        for name in DESTINATIONS:
            for extra in [dict(port=12345), dict(endpoint="https://other.invalid")]:
                with self.assertRaises(Blocked):
                    providers.profile("reviewer", name, "fixed", **extra)

    def test_account_isolation_and_rejection_of_reflected_keys(self):
        p = providers.profile("critic", "deepseek", "test-model")
        expected = ACCOUNTS["DEEPSEEK_API_KEY"]
        with patch.dict(
            os.environ,
            {
                **ACCOUNTS,
                "OPENAI_BASE_URL": "https://other.invalid",
                "HTTPS_PROXY": "https://other.invalid",
            },
        ):
            env = process.environment(credential="DEEPSEEK_API_KEY")
            self.assertNotIn("OPENAI_BASE_URL", env)
            self.assertNotIn("HTTPS_PROXY", env)
            self.assertNotIn("OPENAI_API_KEY", env)
            self.assertEqual(env["DEEPSEEK_API_KEY"], expected)
            with self.assertRaises(Blocked):
                process.environment(credential="OTHER")
            with (
                patch(
                    "kryzz.providers.transport",
                    return_value=dump(chat(dict(observation=expected), "test-model")).encode(),
                ),
                self.assertRaises(Blocked),
            ):
                providers.invoke(self.p, p, TASK, SCHEMA, live=True, spend=True)
            self.assertNotIn(expected, dump(self.p.data))
        for prefix in ["nvapi-", "gsk_", "AIza", "xai-", "csk-"]:
            with self.assertRaises(Blocked):
                providers.profile("critic", "deepseek", prefix + "a" * 28)

    def test_single_use_loopback_rejects_replay_tools_wrong_user_model_or_key(self):
        tx = Mock(return_value=(EXAMPLE, dict(input_tokens=4, output_tokens=5)))
        with relay.session("name", TASK, opencode.SYSTEM, tx) as (port, nonce, receipt):
            for key, model, prompt, extra in [
                (nonce, "other", TASK, {}),
                ("bad", "name", TASK, {}),
                (nonce, "name", TASK + "extra", {}),
                (nonce, "name", TASK, dict(tools=[{}])),
            ]:
                self.assertEqual(send(port, key, model, prompt, **extra)[0], 400)
            tx.assert_not_called()
            self.assertEqual(send(port, nonce, "name", TASK)[0], 200)
            self.assertEqual(send(port, nonce, "name", TASK)[0], 400)
            self.assertEqual(receipt["data"], EXAMPLE)
            tx.assert_called_once_with(opencode.SYSTEM + "\n" + TASK)

    def test_failed_worker_never_retries(self):
        tx = Mock(side_effect=Blocked("failure"))
        with relay.session("name", TASK, opencode.SYSTEM, tx) as (port, nonce, receipt):
            for _ in range(2):
                self.assertEqual(send(port, nonce, "name", TASK)[0], 400)
            tx.assert_called_once()
            self.assertNotIn("data", receipt)

    def test_unrelated_cli_response_is_rejected(self):
        p = providers.profile("critic", "opencode", "deepseek/fixture")
        with (
            patch.dict(os.environ, ACCOUNTS),
            patch("kryzz.opencode.binary", return_value="opencode"),
            patch(
                "kryzz.opencode.transport",
                side_effect=[
                    b"opencode v2.6.7",
                    b"--standalone --model --agent --format --title",
                    events(EXAMPLE),
                ],
            ),
            self.assertRaises(Blocked),
        ):
            providers.invoke(self.p, p, TASK, SCHEMA, live=True, spend=True)


@unittest.skipUnless(IMAGE, "Enable Docker for the mixed provider integration.")
class Mixed(Session):
    def test_mock_services_with_real_docker_check(self):
        container.bind(self.p, IMAGE, providers.Budget(self.p))
        self.configure("build", "opencode", "deepseek/mock-build")
        self.configure("critic", "groq", "mock-critic", output=350, tokens=1024)
        self.configure("reviewer", "gemini", "mock-review", output=200, tokens=1500)
        requests = []

        def reply(argv, wd, payload, budget, **kwargs):
            packet = parse(payload)
            route = packet["route"]
            prompt = packet["prompt"]
            requests.append((route["provider"], route["output"]))
            if route["role"] == "build":
                task = parse(prompt.split("\n")[-1])
                self.assertNotIn("checks", task["task"])
                answer = dict(ticket=task["ticket"], changes=snapshot.read_json(W / "fixed.json"))
            elif route["role"] == "critic":
                self.assertNotIn("owner.json", prompt)
                answer = EXAMPLE
            else:
                self.assertIn(EXAMPLE["observation"], prompt)
                answer = dict(lesson="Keep quantities within the remaining capacity.")
            return dump(chat(answer, route["model"])).encode()

        with (
            patch.dict(os.environ, ACCOUNTS),
            patch("kryzz.opencode.binary", return_value="opencode"),
            patch("kryzz.opencode.transport", side_effect=simulated_cli),
            patch("kryzz.providers.transport", side_effect=reply),
        ):
            result = flow.cycle(self.p, self.plan, self.out, live=True, spend=True, cap=3)
        self.assertTrue(result["passed"])
        self.assertEqual(requests, [("deepseek", 4096), ("groq", 350), ("gemini", 200)])
        p = Project("workshop", self.root)
        proof = apps.inspect(p, result["id"])["proof"]
        self.assertEqual(
            [proof[k]["service"] for k in providers.ROLES], ["deepseek", "groq", "gemini"]
        )
        lesson = apps.inspect(p, result["proposal"])
        self.assertEqual(lesson["routing_sha256"], digest(proof))
        self.assertEqual(lesson["state"], "proposed")
        self.assertFalse(apps.active(p))
