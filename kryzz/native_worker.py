"""Standalone supervisor, copied as bytes to a fresh, networkless Linux container only."""

import json
import os
import re
import resource
import signal
import stat
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ROOT = Path("/work/project")
EXE = "/usr/local/bin/opencode"
LOCK = threading.Lock()
ENV = dict.fromkeys(
    "HOME USERPROFILE LOCALAPPDATA APPDATA XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME TMPDIR TMP TEMP".split(),
    "/tmp",
)
ENV.update(PATH="/bin:/usr/bin:/usr/local/bin", SHELL="/bin/sh", KRYZZ_LOCAL_STUB="unused")


def guard(ok):
    if not ok:
        raise ValueError("Invalid isolated session")


def put(**data):
    with LOCK:
        print(json.dumps(data, separators=(",", ":")), flush=True)


def get():
    line = sys.stdin.buffer.readline(1600001)
    guard(line.endswith(b"\n") and len(line) <= 1600000)
    return json.loads(line)


def limits():
    status = Path("/proc/self/status").read_text()
    for k, p in {"CapEff": "0+", "NoNewPrivs": "1", "Seccomp": "2"}.items():
        guard(re.search(r"^" + k + r":\s+" + p + "$", status, re.M))
    mounts = {
        r.split()[4]: r.split()[5].split(",")
        for r in Path("/proc/self/mountinfo").read_text().splitlines()
    }
    guard("ro" in mounts["/"] and {"noexec", "nosuid", "nodev"} <= set(mounts["/tmp"]))
    guard({"noexec", "nosuid", "nodev"} <= set(mounts["/work"]))
    guard(os.getuid() == os.getgid() == 65534 and not Path("/var/run/docker.sock").exists())
    guard(
        [r.split(":")[0].strip() for r in Path("/proc/net/dev").read_text().splitlines()[2:]]
        == ["lo"]
    )
    guard(not Path("/etc/opencode").exists() and not Path("/opencode.jsonc").exists())
    guard(not any(x.endswith(("_KEY", "_TOKEN", "_SECRET")) and os.environ[x] for x in os.environ))
    for key, limit in [
        (resource.RLIMIT_CPU, 45),
        (resource.RLIMIT_NPROC, 150),
        (resource.RLIMIT_NOFILE, 1024),
        (resource.RLIMIT_FSIZE, 33554432),
        (resource.RLIMIT_CORE, 0),
    ]:
        guard(resource.getrlimit(key) == (limit, limit))
    try:
        folder = Path("/sys/fs/cgroup")
        ram = int((folder / "memory.max").read_text())
        pids = int((folder / "pids.max").read_text())
        quota, period = map(int, (folder / "cpu.max").read_text().split())
        return 0 < ram <= 1073741824 and 0 < pids <= 150 and 0 < quota <= 2 * period
    except (OSError, ValueError):
        return False


def safe(path):
    guard(
        re.fullmatch(r"[a-zA-Z0-9_.-]+(?:/[a-zA-Z0-9_.-]+)*", path)
        and all(part[0].isalnum() for part in path.split("/"))
    )
    return ROOT / path


def inventory(files, cfg):
    # Neither generated paths nor redirects can extend the selection.
    expected = {safe(k) for k in files}
    dirs = {p for f in expected for p in f.parents if ROOT in p.parents}
    observed = {}
    guard((ROOT / "opencode.jsonc").read_bytes() == cfg)
    for f in ROOT.rglob("*"):
        info = f.lstat()
        if stat.S_ISDIR(info.st_mode):
            guard(f in dirs)
            continue
        guard(stat.S_ISREG(info.st_mode) and info.st_nlink == 1)
        if f.name == "opencode.jsonc":
            guard(f == ROOT / "opencode.jsonc")
            continue
        guard(f in expected and info.st_size <= 49152)
        observed[f.relative_to(ROOT).as_posix()] = f.read_bytes().decode()
    guard(observed.keys() == files.keys())
    return observed


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        try:
            length = int(self.headers["Content-Length"])
            guard(
                self.path == "/v1/chat/completions"
                and 0 < length <= 512000
                and not self.headers.get("Transfer-Encoding")
            )
            put(type="request", request=json.loads(self.rfile.read(length)))
            answer = get()
            guard(answer["type"] == "response")
            raw = answer["sse"].encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)
        except Exception:
            os._exit(76)


def observe(row):
    event = row["type"]
    guard(event in ("step_start", "step_finish", "tool_use", "text"))
    part = row["part"]
    safe_row = dict(event=event, session=row["sessionID"], message=part["messageID"])
    if event == "tool_use":
        safe_row.update(tool=part["tool"], status=part["state"]["status"], call=part["id"])
    if event == "step_finish":
        safe_row.update(reason=part["reason"])
    put(type="event", **safe_row)


def main():
    signal.alarm(100)
    cgroup = limits()

    def check(args):
        return subprocess.check_output(
            [EXE, *args], env=ENV, stderr=subprocess.DEVNULL, timeout=12
        ).decode()

    version = check(["--version"]).strip()
    guard(re.fullmatch(r"(?:opencode )?v?2\.6\.7", version))
    helptext = check(["run", "--help"])
    guard(all(x in helptext for x in ("--standalone", "--format", "--agent", "--model", "--title")))
    put(type="ready", version=version, cgroup=cgroup)
    session = get()
    if session == {"type": "probe"}:
        return
    guard(session["type"] == "run" and (cgroup or session["fixture"] is True))
    ROOT.mkdir(mode=0o700)
    for name, content in session["files"].items():
        f = safe(name)
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(content.encode())
    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        config = session["config"]
        config["providers"]["kryzzroute"]["settings"]["baseURL"] = (
            f"http://127.0.0.1:{server.server_port}/v1"
        )
        cfg = json.dumps(config).encode()
        (ROOT / "opencode.jsonc").write_bytes(cfg)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        argv = [
            EXE,
            "run",
            "--standalone",
            "--model",
            "kryzzroute/" + session["model"],
            "--agent",
            "kryzz",
            "--format",
            "json",
            "--title",
            "Kryzz workspace",
        ]
        with subprocess.Popen(
            argv,
            cwd=ROOT,
            env=ENV,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            close_fds=True,
        ) as proc:
            proc.stdin.write(session["prompt"].encode())
            proc.stdin.close()
            total = 0
            while line := proc.stdout.readline(1048577):
                total += len(line)
                guard(len(line) <= 1048576 and total <= 4194304)
                observe(json.loads(line))
            guard(proc.wait() == 0)
    put(type="result", files=inventory(session["files"], cfg))


if __name__ == "__main__":
    main()
