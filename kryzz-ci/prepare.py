"""Seal a reviewed combined patch and reconstruct its exact tree on each worker."""
from pathlib import Path
import hashlib, json, os, re, subprocess, sys, zipfile
UP="e78283a2217c8c7501c5b45a4687ab1781f8e8c2"
REPO="https://github.com/anomalyco/opencode.git"
FILES=("combined.patch",)
BUNDLE=Path("reviewed.zip")
def require(ok,msg):
    if not ok: raise ValueError(msg)
def sha(b): return hashlib.sha256(b).hexdigest()
def emit(k,v):
    print(k,v)
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"],"a") as f: print(f"{k}={v}",file=f)
def validate(man,files):
    require(set(man)=={"upstream","version","serial","patches"} and man["upstream"]==UP,"unexpected upstream")
    require(re.fullmatch(r"(?:0|[1-9][0-9]{0,3})(?:\.(?:0|[1-9][0-9]{0,3})){2}",man["version"]),"numeric version required")
    require(re.fullmatch("[1-9][0-9]{0,10}",man["serial"]) and int(man["serial"])>1,"serial must be >=2")
    require(set(files)==set(FILES) and all(files.values()) and man["patches"]=={p:sha(b) for p,b in files.items()},"missing or changed patch")
def git(*args):
    return subprocess.check_output(["git","-C","up",*args]).decode().strip()
def apply(files):
    for name,data in files.items():
        subprocess.run(["git","-C","up","apply","--index","--whitespace=nowarn","-"],input=data,check=True)
        delta=git("diff","--cached","--name-status","--no-renames","HEAD").splitlines()
        require(delta,"no changes")
        for row in delta:
            state,p=row.split("\t")
            regular=re.fullmatch(r"packages/(?:(?:cli|tui|core|server|plugin|ui|theme|locale|util)/src|desktop/(?:apps|features|crates)/[\w-]+/src)/[\w./-]+\.(?:ts|tsx|rs|css|svg|png|json|md|txt)",p)
            addon=re.fullmatch(r"(?:kryzz/2\.6\.7|packages/desktop/plugins/kryzz-magi)/[\w./-]+",p)
            script=p in {"packages/cli/script/build.ts","packages/desktop/apps/installer/scripts/package.ps1"}
            require(state in {"A","M"} and (regular or addon or script),f"unreviewed path or deletion {p}")
            mode="100755 " if p=="packages/cli/script/build.ts" else "100644 "
            require(git("ls-files","-s","--",p).startswith(mode),"unexpected file mode "+p)
    paths=git("diff","--cached","--name-only","HEAD").splitlines()
    require(any(p.startswith("packages/desktop/") for p in paths) and any(p.startswith(("packages/cli/","packages/tui/","packages/core/","packages/server/","packages/plugin/")) for p in paths),"native and CLI/plugin changes required")
    src=Path("up/packages/cli/script/build.ts")
    key=b"OPENCODE_CLI_NAME: \"'opencode'\""
    original=subprocess.check_output(["git","-C","up","show","HEAD:packages/cli/script/build.ts"])
    require(original.count(key)==1,"upstream CLI define changed")
    branded=original.replace(key,key.replace(b"'opencode'",b"'kryzz'"))
    require(src.read_bytes() in (original,branded),"unexpected CLI build code")
    stage=Path("up/packages/desktop/apps/installer/scripts/package.ps1")
    require(sha(stage.read_bytes())=="71593ad46d352254458a6eb6ce5ed88ecc985d478369d57ae3a3c59e3a487316","review changes to the native plugin staging block before updating this pin")
    src.write_bytes(branded)
    git("add","packages/cli/script/build.ts")
    return git("write-tree")
def main(action,*args):
    if action in ("seal","review"):
        folder=Path("integration")
        files={p:(folder/p).read_bytes() for p in FILES}
        path=folder/"manifest.json"
        if action=="seal":
            version,serial=args
            m=dict(upstream=UP,version=version,serial=serial,patches={p:sha(b) for p,b in files.items()})
            validate(m,files)
            path.write_bytes((json.dumps(m,indent=2)+"\n").encode())
            print("Kryzz review "+sha(path.read_bytes()))
            return
        raw=path.read_bytes()
        require(os.environ["REVIEW"]==sha(raw),"manifest digest must match independently reviewed value")
        m=json.loads(raw)
        validate(m,files)
        with zipfile.ZipFile(BUNDLE,"x") as z:
            for p,b in files.items(): z.writestr(p,b)
            z.writestr("manifest.json",raw)
        emit("digest",sha(BUNDLE.read_bytes()))
        emit("version",m["version"])
        emit("serial",m["serial"])
    else:
        require(action=="build" and sha(BUNDLE.read_bytes())==os.environ["EXPECTED"],"invalid review bundle")
        with zipfile.ZipFile(BUNDLE) as z:
            files={p:z.read(p) for p in FILES}
            m=json.loads(z.read("manifest.json"))
        validate(m,files)
    Path("up").mkdir()
    git("init","-q")
    git("config","core.autocrlf","false")
    git("config","core.longpaths","true")
    git("config","core.symlinks","false")
    git("remote","add","origin",REPO)
    git("fetch","--depth=1","--no-tags","origin",UP)
    git("checkout","-q","--detach","FETCH_HEAD")
    require(git("rev-parse","HEAD")==UP,"upstream mismatch")
    tree=apply(files)
    if action=="review": emit("tree",tree)
    else: require(tree==os.environ["TREE"],"reviewed tree changed")
if __name__=="__main__": main(*sys.argv[1:])
