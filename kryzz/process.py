"""Capped subprocess transport. No shell, inherited standard handles or environment dumps."""

import os
import signal
import subprocess
import threading
import time

from .catalog import CREDENTIALS
from .core import require


def environment(live=False, credential=None):
    keys = ["SystemRoot", "SYSTEMROOT", "WINDIR", "TMP", "TEMP", "LANG"]
    if credential is not None:
        require(
            credential in (CREDENTIALS | {"PARALLEL_API_KEY"})
            and os.environ.get(credential, "").strip(),
            "Missing selected provider environment variable.",
        )
        keys.append(credential)
    if live:
        keys += [
            "PATH",
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "CODEX_HOME",
            "XDG_RUNTIME_DIR",
        ]
    return {key: os.environ[key] for key in keys if key in os.environ}


def transport(
    command,
    cwd,
    payload,
    budget,
    *,
    live=False,
    cap=262144,
    seconds=4,
    combine=False,
    credential=None,
    isolated_home=False,
    loopback_key=None,
):
    """Stream bounded data from an isolated working directory. Never record stderr."""
    timeout = time.monotonic() + min(seconds, budget.config["call_seconds"])
    budget.check()
    env = environment(live, credential)
    if isolated_home:
        # Never inherit profile, provider config, proxy or session state into OpenCode.
        for key in (
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
            "TMPDIR",
            "TMP",
            "TEMP",
        ):
            env[key] = str(cwd)
        env["KRYZZ_LOCAL_STUB"] = loopback_key or "loopback"
    with subprocess.Popen(
        command,
        cwd=cwd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT if combine else subprocess.DEVNULL,
        env=env,
        start_new_session=os.name != "nt",
        creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == "nt" else 0,
    ) as proc:
        out = bytearray()
        overflow = threading.Event()

        def receive():
            while True:
                chunk = proc.stdout.read1(8192)
                if not chunk:
                    return
                if len(out) + len(chunk) > cap:
                    overflow.set()
                    return
                out.extend(chunk)

        def send():
            try:
                proc.stdin.write(payload)
                proc.stdin.close()
            except (BrokenPipeError, OSError):
                pass

        reader = threading.Thread(target=receive, daemon=True)
        writer = threading.Thread(target=send, daemon=True)
        try:
            reader.start()
            writer.start()
            while proc.poll() is None or reader.is_alive():
                budget.check()
                require(not overflow.is_set(), "Process output limit reached.")
                require(time.monotonic() < timeout, "Process time limit reached.")
                reader.join(0.01) if reader.is_alive() else time.sleep(0.01)
            require(not overflow.is_set(), "Process output limit reached.")
            require(proc.returncode == 0, "Process rejected input or failed. No score recorded.")
            return bytes(out)
        finally:
            if proc.poll() is None or reader.is_alive():
                try:
                    if os.name == "nt":
                        # Only a process we launched. Never invoke a shell or search PATH here.
                        killer = os.path.join(os.environ["SystemRoot"], "System32", "taskkill.exe")
                        subprocess.run(
                            [killer, "/PID", str(proc.pid), "/T", "/F"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL,
                            timeout=3,
                        )
                    else:
                        os.killpg(proc.pid, signal.SIGKILL)
                except (OSError, subprocess.SubprocessError, KeyError):
                    proc.kill()
            reader.join(1)
            writer.join(1)
