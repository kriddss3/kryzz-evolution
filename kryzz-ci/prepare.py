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
NATIVE = {
    "packages/desktop/apps/desktop/assets/icon-dev/128x128.png": "c8c10e1aa651b620e67c840e15c9a32b8d8f8af34dde13e2e07d2f074a4f25b4",
    "packages/desktop/apps/desktop/assets/icon-dev/128x128@2x.png": "aeba65f6f1b4e2dee9a54284f516f46f4eb607cb6c16f1c4ad072861a9c8e4ae",
    "packages/desktop/apps/desktop/assets/icon-dev/32x32.png": "c8ab2d3ca1a9d5f7f3907b8f30f33cd0956453b0814b8221621e544a53cab59c",
    "packages/desktop/apps/desktop/assets/icon-dev/64x64.png": "52a827625907410131e9d1345c8896f05f03ae3a6b198272e8f90db7f78054cb",
    "packages/desktop/apps/desktop/assets/icon-dev/art-512.png": "db364a2543d5d879d8247e1a2f0b56d918e4ac4071241448b0b9fda45fee013b",
    "packages/desktop/apps/desktop/assets/icon-dev/icon-1024.png": "7d4ba1cbf94bbd2029b1d89e4c7580d6c82d09709e7cda0892696f175f0f7e5f",
    "packages/desktop/apps/desktop/assets/icon-dev/icon.ico": "38bad4698dfa4a038aeaa0c627f0de3c99a93e9dbca38ff09f67f6fa3a81b840",
    "packages/desktop/apps/desktop/assets/icon-dev/icon.png": "db364a2543d5d879d8247e1a2f0b56d918e4ac4071241448b0b9fda45fee013b",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/128.png": "c8c10e1aa651b620e67c840e15c9a32b8d8f8af34dde13e2e07d2f074a4f25b4",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/16.png": "5cbc7619a5d4d8b5c385567432dc19188399923340ed71fbb5d3e84e3cf5bfff",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/22.png": "0a50e376bf6fe9fcd458091df6404197872e0075f7f3335ed62bf74318fc5fb1",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/24.png": "c9d9f9f7825c9579a26411a7bac26b1be107f77e7ac4d8c3dc7f507fbd721c23",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/256.png": "aeba65f6f1b4e2dee9a54284f516f46f4eb607cb6c16f1c4ad072861a9c8e4ae",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/32.png": "c8ab2d3ca1a9d5f7f3907b8f30f33cd0956453b0814b8221621e544a53cab59c",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/48.png": "a3dbeae7a54a9a26bba6db622e5222e3b0e5307ea22e442d4d92936fd547d357",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/64.png": "52a827625907410131e9d1345c8896f05f03ae3a6b198272e8f90db7f78054cb",
    "packages/desktop/apps/desktop/assets/icon-prod/128x128.png": "c8c10e1aa651b620e67c840e15c9a32b8d8f8af34dde13e2e07d2f074a4f25b4",
    "packages/desktop/apps/desktop/assets/icon-prod/128x128@2x.png": "aeba65f6f1b4e2dee9a54284f516f46f4eb607cb6c16f1c4ad072861a9c8e4ae",
    "packages/desktop/apps/desktop/assets/icon-prod/32x32.png": "c8ab2d3ca1a9d5f7f3907b8f30f33cd0956453b0814b8221621e544a53cab59c",
    "packages/desktop/apps/desktop/assets/icon-prod/64x64.png": "52a827625907410131e9d1345c8896f05f03ae3a6b198272e8f90db7f78054cb",
    "packages/desktop/apps/desktop/assets/icon-prod/art-512.png": "db364a2543d5d879d8247e1a2f0b56d918e4ac4071241448b0b9fda45fee013b",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.ico": "38bad4698dfa4a038aeaa0c627f0de3c99a93e9dbca38ff09f67f6fa3a81b840",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.png": "db364a2543d5d879d8247e1a2f0b56d918e4ac4071241448b0b9fda45fee013b",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/128.png": "c8c10e1aa651b620e67c840e15c9a32b8d8f8af34dde13e2e07d2f074a4f25b4",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/16.png": "5cbc7619a5d4d8b5c385567432dc19188399923340ed71fbb5d3e84e3cf5bfff",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/22.png": "0a50e376bf6fe9fcd458091df6404197872e0075f7f3335ed62bf74318fc5fb1",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/24.png": "c9d9f9f7825c9579a26411a7bac26b1be107f77e7ac4d8c3dc7f507fbd721c23",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/256.png": "aeba65f6f1b4e2dee9a54284f516f46f4eb607cb6c16f1c4ad072861a9c8e4ae",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/32.png": "c8ab2d3ca1a9d5f7f3907b8f30f33cd0956453b0814b8221621e544a53cab59c",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/48.png": "a3dbeae7a54a9a26bba6db622e5222e3b0e5307ea22e442d4d92936fd547d357",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/64.png": "52a827625907410131e9d1345c8896f05f03ae3a6b198272e8f90db7f78054cb",
    "packages/desktop/apps/desktop/assets/windows/app.manifest": "5ce156a66376c28f478c62720a2785256c4a419075fc33e7cdd1d2f5656ee516",
    "packages/desktop/apps/desktop/build.rs": "5ce93f588c76410a84e9ec9694b4acb301aebd38fc8753b37382478b60a42fb1",
    "packages/desktop/apps/installer/build.rs": "5f6cfa923165ddbbd392f67593084bb6291b07bd1fbcc887e865ed03ed568822",
    "packages/desktop/crates/opencode-i18n/build.rs": "10dfc1f26f8c1e3fe90852423deff1f2c79a0d2b857e22132f08dace9948834d"
}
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
            require(state in {"A","M"} and (regular or addon or script or (state=="M" and p in NATIVE and sha((Path("up")/p).read_bytes())==NATIVE[p]) or (state=="M" and p=="packages/client/src/service-probe.ts")),f"unreviewed path or deletion {p}")
            mode="100755 " if p in {"packages/cli/script/build.ts","packages/cli/src/index.ts"} else "100644 "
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
    require(sha(stage.read_bytes())=="ea3964e9983363055bf7634f989829c5aabe2870d52d55934a705a0a710800d5","review changes to the native plugin staging block before updating this pin")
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
