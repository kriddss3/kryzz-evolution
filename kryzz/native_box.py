"""Bounded, bidirectional Docker stdio. The worker gets only the approved snapshot and task."""

import queue
import re
import secrets
import subprocess
import tempfile
import threading
from pathlib import Path

from . import container
from .core import Blocked, digest, dump, parse, require
from .process import environment

WORKER = Path(__file__).with_name("native_worker.py").read_bytes()
LIMIT = 1600000


def command(image, key):
    require(
        re.fullmatch(r"sha256:[a-f0-9]{64}", image) and re.fullmatch(r"kryzz-[a-f0-9]{24}", key),
        "Invalid native container pin.",
    )
    return [
        "run",
        "--rm",
        "--name",
        key,
        "--pull=never",
        "--interactive",
        "--network=none",
        "--ipc=none",
        "--read-only",
        "--user=65534:65534",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--log-driver=none",
        "--memory=1g",
        "--memory-swap=1g",
        "--cpus=2",
        "--pids-limit=150",
        "--ulimit=cpu=45:45",
        "--ulimit=nproc=150:150",
        "--ulimit=nofile=1024:1024",
        "--ulimit=fsize=33554432:33554432",
        "--ulimit=core=0:0",
        "--stop-timeout=1",
        "--tmpfs=/tmp:rw,nosuid,nodev,noexec,size=170m,mode=1777",
        "--tmpfs=/work:rw,nosuid,nodev,noexec,size=8m,mode=1777",
        "--env=GPG_KEY=",
        "--workdir=/tmp",
        "--entrypoint=/usr/bin/python3.13",
        image,
        "-I",
        "-S",
        "-B",
        "-c",
        f"import sys;exec(compile(sys.stdin.buffer.read({len(WORKER)}),'native_worker','exec'))",
    ]


def exchange(image, budget, init=None, handle=None):
    key = "kryzz-" + secrets.token_hex(12)
    with tempfile.TemporaryDirectory(prefix="kryzz-docker-") as wd:
        prefix = container.client() + ["--config", wd]
        proc = subprocess.Popen(
            prefix + command(image, key),
            cwd=wd,
            env=environment(),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        incoming = queue.Queue(maxsize=12)
        outgoing = queue.Queue(maxsize=2)

        def receive():
            try:
                for _ in range(72):
                    raw = proc.stdout.readline(LIMIT + 1)
                    if not raw or len(raw) > LIMIT or not raw.endswith(b"\n"):
                        break
                    incoming.put(raw, timeout=1)
            finally:
                incoming.put(None, timeout=1)

        def transmit():
            try:
                proc.stdin.write(WORKER)
                proc.stdin.flush()
                while (body := outgoing.get()) is not None:
                    proc.stdin.write(body)
                    proc.stdin.flush()
            except OSError:
                pass

        def send(row):
            budget.check()
            b = dump(row).encode() + b"\n"
            require(len(b) <= LIMIT, "Native packet exceeds the byte cap.")
            try:
                outgoing.put_nowait(b)
            except queue.Full:
                raise Blocked("Native worker backpressure.") from None

        def next_packet():
            while True:
                budget.check()
                try:
                    raw = incoming.get(timeout=0.04)
                except queue.Empty:
                    continue
                return parse(raw) if raw else None

        reader = threading.Thread(target=receive, daemon=True)
        writer = threading.Thread(target=transmit, daemon=True)
        try:
            reader.start()
            writer.start()
            info = next_packet()
            require(
                info
                and info.get("type") == "ready"
                and type(info.get("cgroup")) is bool
                and re.fullmatch(r"(?:opencode )?v?2\.6\.7", info["version"]),
                "Native probe failed. Check the isolated Linux image, OpenCode 2.6.7 and limits.",
            )
            if init:
                require(
                    info["cgroup"] or init["fixture"] is True,
                    "Live native sessions require verified cgroup v2 memory, CPU and PID limits.",
                )
                send(init)
            else:
                send(dict(type="probe"))
            result = None
            while (packet := next_packet()) is not None:
                require(init and result is None, "Unexpected native worker data.")
                if packet.get("type") == "result":
                    result = packet["files"]
                else:
                    reply = handle(packet)
                    if reply is not None:
                        send(reply)
            require(
                proc.wait(timeout=2) == 0 and (not init or type(result) is dict),
                "Native session failed or exceeded isolation limits. No candidate accepted.",
            )
            budget.check()
            return info, result
        finally:
            if proc.poll() is None:
                proc.kill()
                subprocess.run(
                    prefix + ["rm", "--force", key],
                    cwd=wd,
                    env=environment(),
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    timeout=6,
                )
                proc.wait(timeout=3)
            if not outgoing.full():
                outgoing.put_nowait(None)
            reader.join(1)
            writer.join(1)
            proc.stdin.close()
            proc.stdout.close()


def bind(project, tag, budget):
    project.check()
    require(
        re.fullmatch(r"[a-z0-9][a-z0-9./:_@-]{0,140}", tag), "Choose a trusted, local OpenCode image."
    )
    with tempfile.TemporaryDirectory(prefix="kryzz-image-") as wd:
        row = parse(
            container.docker(
                ["image", "inspect", "--format", "{{json .}}", tag],
                wd,
                b"",
                budget,
                cap=300000,
                seconds=12,
            )
        )
    cfg = row["Config"]
    require(
        row["Os"] == "linux"
        and not cfg.get("Volumes")
        and not cfg.get("Healthcheck")
        and not cfg.get("Entrypoint")
        and all(
            v.partition("=")[0]
            in {"PATH", "LANG", "TZ", "HOME", "GPG_KEY", "PYTHON_VERSION", "PYTHON_SHA256"}
            for v in cfg.get("Env") or []
        ),
        "Use a plain trusted runtime without credentials, mounts or startup hooks.",
    )
    image = row["Id"]
    info, _ = exchange(image, budget)
    pin = dict(image=image, worker=digest(WORKER), cli=info["version"], live_supported=info["cgroup"])
    old = project.data.get("native_runtime")
    require(not old or old == pin, "Start a fresh project to change the native runtime.")
    if not old:
        project.data["native_runtime"] = pin
        project.save("native-pinned", image)
    return pin


def runtime(project, fixture=False):
    pin = project.data.get("native_runtime")
    require(
        pin and pin["worker"] == digest(WORKER),
        "Use app native-runtime to verify an isolated engine image.",
    )
    require(
        fixture or pin["live_supported"] is True,
        "Missing cgroup quotas. Use app native-demo or manual exchange.",
    )
    return pin["image"]
