"""Fixed, local-only Docker transport. Candidate bytes travel on stdin, never in a command."""

import os
import re
import secrets
import shutil
import subprocess
import tempfile
from pathlib import Path
from time import monotonic

from .core import Blocked, digest, dump, exact, parse, require
from .process import environment, transport

DEFAULT_IMAGE = "node:24-bookworm"
RUNTIME = "/usr/local/bin/node"
ADDRESS = 805306368
# The host holds every expectation. The worker can only produce raw observations.
WORKER = r"""
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), path=require('node:path').posix;
const limits=fs.readFileSync('/proc/self/limits','utf8');
const status=fs.readFileSync('/proc/self/status','utf8');
const checks={'Max cpu time':4,'Max open files':64,'Max processes':16,
              'Max address space':805306368,'Max file size':0,'Max core file size':0};
function safe() {
 if (process.getuid()!==65534 || !process.version.startsWith('v24.') ||
     !(/^NoNewPrivs:\s+1$/m.test(status) && /^Seccomp:\s+2$/m.test(status) &&
       /^CapEff:\s+0+$/m.test(status))) return false;
 for(const [name,n] of Object.entries(checks)){
   const line=limits.split('\n').find(l=>l.startsWith(name));
   if(!line || !line.slice(name.length).trim().split(/\s+/).slice(0,2).every(x=>x===String(n))) return false;
 }
 return !process.permission.has('child') && !process.permission.has('worker') &&
        !process.permission.has('fs.write','/') && !process.permission.has('fs.read','/etc/passwd');
}
if(!safe()) process.exit(78);
const query=JSON.parse(fs.readFileSync(0,'utf8'));
const send=x=>process.stdout.write(JSON.stringify(x));
async function run() {
 if(query.op==='probe')return {version:process.version,limits:checks,uid:process.getuid(),seccomp:true};
 const context=vm.createContext(Object.create(null),{codeGeneration:{strings:false,wasm:false}});
 const modules=new Map();
 for (const [name,source] of Object.entries(query.files)){
   if(/\.m?js$/.test(name))
     modules.set(name,new vm.SourceTextModule(source,{identifier:name,context}));
 }
 function link(specifier,from){
   if(!/^\.{1,2}\//.test(specifier))throw Error();
   const key=path.normalize(path.join(path.dirname(from.identifier),specifier));
   if(!modules.has(key))throw Error();
   return modules.get(key);
 }
 for(const mod of modules.values()) if(mod.status==='unlinked') await mod.link(link);
 if(query.op==='link')return {value:true};
 const entry=modules.get(query.file);
 await entry.evaluate({timeout:400});
 const fn=entry.namespace[query.name];
 if(typeof fn!=='function')throw Error();
 const args=vm.runInContext('('+JSON.stringify(query.args)+')',context,{timeout:100});
 const value=await fn(...args);
 if(value===undefined)throw Error();
 return {value};
}
run().then(send).catch(()=>send({failed:true}));
"""


def client():
    binary = shutil.which("docker.exe" if os.name == "nt" else "docker")
    require(
        binary
        and Path(binary).is_absolute()
        and Path(binary).parent.resolve() != Path.cwd().resolve(),
        "Docker CLI required. Project execution is disabled.",
    )
    endpoint = "npipe:////./pipe/docker_engine" if os.name == "nt" else "unix:///var/run/docker.sock"
    return [binary, "--host=" + endpoint]


def launch(image, name):
    require(re.fullmatch("sha256:[0-9a-f]{64}", image), "Pin a local image id with app runtime.")
    require(re.fullmatch("kryzz-[0-9a-f]{24}", name), "Bad container name.")
    return [
        "run",
        "--pull=never",
        "--rm",
        "--name",
        name,
        "--interactive",
        "--network=none",
        "--ipc=none",
        "--read-only",
        "--user=65534:65534",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--log-driver=none",
        "--ulimit=cpu=4:4",
        "--ulimit=nproc=16:16",
        "--ulimit=nofile=64:64",
        "--ulimit=fsize=0:0",
        "--ulimit=core=0:0",
        "--stop-timeout=1",
        "--workdir=/",
        "--entrypoint=/usr/bin/prlimit",
        image,
        f"--as={ADDRESS}:{ADDRESS}",
        "--",
        RUNTIME,
        "--jitless",
        "--max-old-space-size=48",
        "--v8-pool-size=1",
        "--no-addons",
        "--permission",
        "--allow-fs-read=/proc/self/limits",
        "--allow-fs-read=/proc/self/status",
        "--experimental-vm-modules",
        "--no-warnings",
        "-e",
        WORKER,
    ]


def docker(args, wd, payload, budget, **kwargs):
    cmd = client() + ["--config", wd] + args
    try:
        return transport(cmd, wd, payload, budget, **kwargs)
    except (Blocked, OSError):
        budget.check()
        raise Blocked(
            "Docker unavailable, unsafe or over limit. No result. Check app runtime and the pinned local image."
        ) from None


def observe(image, request, budget):
    budget.check()
    key = "kryzz-" + secrets.token_hex(12)
    with tempfile.TemporaryDirectory(prefix="kryzz-engine-") as wd:
        try:
            raw = docker(
                launch(image, key), wd, dump(request).encode(), budget, cap=65536, seconds=10
            )
        except BaseException:
            # Only remove the unpredictable disposable container created by this invocation.
            subprocess.run(
                client() + ["--config", wd, "rm", "--force", key],
                cwd=wd,
                env=environment(),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                timeout=6,
            )
            raise
    budget.check()
    return parse(raw)


def probe(image, budget):
    r = observe(image, {"op": "probe"}, budget)
    exact(r, "version limits uid seccomp")
    require(
        r["version"].startswith("v24.")
        and r["seccomp"] is True
        and r["uid"] == 65534
        and r["limits"]
        == {
            "Max cpu time": 4,
            "Max open files": 64,
            "Max processes": 16,
            "Max address space": ADDRESS,
            "Max file size": 0,
            "Max core file size": 0,
        },
        "Container isolation self-check failed.",
    )
    return r


def bind(project, tag, budget):
    project.check()
    require(re.fullmatch(r"[a-z0-9][a-z0-9./:_@-]{0,140}", tag), "Use a trusted local Docker image.")
    with tempfile.TemporaryDirectory(prefix="kryzz-lookup-") as wd:
        row = parse(
            docker(["image", "inspect", "--format", "{{json .}}", tag], wd, b"", budget, cap=300000)
        )
    require(
        row.get("Os") == "linux"
        and not row["Config"].get("Volumes")
        and not row["Config"].get("Healthcheck"),
        "Use a plain Linux Node 24 image.",
    )
    # Image environment must not override Node or loader configuration.
    require(
        all(
            v.split("=")[0] in {"PATH", "NODE_VERSION", "YARN_VERSION", "LANG", "TZ", "HOME"}
            for v in row["Config"].get("Env") or []
        ),
        "Unexpected environment in runtime image.",
    )
    image = row["Id"]
    proof = probe(image, budget)
    rec = dict(image=image, worker=digest(WORKER), proof=proof)
    old = project.data.get("app_runtime")
    require(not old or rec == old, "Use a new project to change the pinned runtime.")
    if not old:
        project.data["app_runtime"] = rec
        project.save("runtime-pinned", image)
    return rec


def runtime(project):
    pin = project.data.get("app_runtime")
    require(
        pin and pin["worker"] == digest(WORKER), "Pin a verified Docker runtime with app runtime."
    )
    return pin["image"]


def grade(project, manifest, files, budget):
    """Build and behavioral evaluations. No candidate code evaluated by Python."""
    image = runtime(project)
    begin = monotonic()
    probe(image, budget)
    outcomes = {}
    modules = {path: src for path, src in files.items() if path.endswith((".js", ".mjs"))}
    linked = observe(image, dict(op="link", files=modules), budget)
    require(linked in ({"value": True}, {"failed": True}), "No reliable build result.")
    outcomes["build"] = linked == {"value": True}
    for check in manifest["checks"]:
        budget.check()
        kind = check["kind"]
        if kind == "call":
            if not outcomes["build"]:
                outcomes[check["id"]] = False
                continue
            observation = observe(
                image,
                dict(
                    op="call",
                    files=modules,
                    file=check["file"],
                    name=check["name"],
                    args=check["args"],
                ),
                budget,
            )
            require(
                type(observation) is dict
                and (set(observation) == {"value"} or observation == {"failed": True}),
                "Malformed observation. Batch stopped.",
            )
            ok = "value" in observation and dump(observation["value"]) == dump(check["expect"])
        else:
            ok = (check["text"] in files[check["file"]]) == (kind == "contains")
        outcomes[check["id"]] = ok
    return {
        "runtime": image,
        "worker": digest(WORKER),
        "checks": outcomes,
        "passed": all(outcomes.values()),
        "wall_ms": round((monotonic() - begin) * 1000, 2),
    }
