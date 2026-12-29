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
    "packages/desktop/apps/desktop/assets/icon-dev/128x128.png": "3c7271f538eac38e26c6cab890426af3e95de6a16c0e556047968fdca1ad0eda",
    "packages/desktop/apps/desktop/assets/icon-dev/128x128@2x.png": "6dcdf086b275873a7a829b17904a3c235102af2d3a7974d0b4bfaf520577a8e1",
    "packages/desktop/apps/desktop/assets/icon-dev/32x32.png": "ae95cb3fbcebf751a219ee136e4132e4fb2425b7cde240567b9db11c6fc9bc0e",
    "packages/desktop/apps/desktop/assets/icon-dev/64x64.png": "c39667724233a702c5ee457dc2a4fe0e47675bb853380a6afa84be7442bfb36d",
    "packages/desktop/apps/desktop/assets/icon-dev/art-512.png": "8950c037534c4a3e6eea97e2ea59218a3417732ea2b414f746f7e585da6513e2",
    "packages/desktop/apps/desktop/assets/icon-dev/icon-1024.png": "718a701c864a3dd14051b86c5b353f3fe3929e948ae66bf9e120a0061676c84e",
    "packages/desktop/apps/desktop/assets/icon-dev/icon.icns": "c7d896c683309cfd91c064ee94b14143932cb0a1285f239ed9c2bb29f4be49f6",
    "packages/desktop/apps/desktop/assets/icon-dev/icon.ico": "1709aa98966cff8877f44809b8ec515b68dbd93b6ae528821d5a985bbaf0e6ec",
    "packages/desktop/apps/desktop/assets/icon-dev/icon.png": "8950c037534c4a3e6eea97e2ea59218a3417732ea2b414f746f7e585da6513e2",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/128.png": "3c7271f538eac38e26c6cab890426af3e95de6a16c0e556047968fdca1ad0eda",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/16.png": "f92e0f07fcefaa6015d6021b3da2569a83bab9b22173b36400f190cd69c60ea8",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/22.png": "b34cddf9ca2d5eed8325492bd53c34de38911fa890eb97a72783654e439ce078",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/24.png": "d9425d37db8864a9eb380dbb1f09064566dee9f30f7a9df44363dc5a2a867dd7",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/256.png": "6dcdf086b275873a7a829b17904a3c235102af2d3a7974d0b4bfaf520577a8e1",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/32.png": "ae95cb3fbcebf751a219ee136e4132e4fb2425b7cde240567b9db11c6fc9bc0e",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/48.png": "d40924edd3598dec54e07903a3cdaabae32ac84ee5c4fc54ca55d385d48f8a2a",
    "packages/desktop/apps/desktop/assets/icon-dev/linux/64.png": "c39667724233a702c5ee457dc2a4fe0e47675bb853380a6afa84be7442bfb36d",
    "packages/desktop/apps/desktop/assets/icon-prod/128x128.png": "3c7271f538eac38e26c6cab890426af3e95de6a16c0e556047968fdca1ad0eda",
    "packages/desktop/apps/desktop/assets/icon-prod/128x128@2x.png": "6dcdf086b275873a7a829b17904a3c235102af2d3a7974d0b4bfaf520577a8e1",
    "packages/desktop/apps/desktop/assets/icon-prod/32x32.png": "ae95cb3fbcebf751a219ee136e4132e4fb2425b7cde240567b9db11c6fc9bc0e",
    "packages/desktop/apps/desktop/assets/icon-prod/64x64.png": "c39667724233a702c5ee457dc2a4fe0e47675bb853380a6afa84be7442bfb36d",
    "packages/desktop/apps/desktop/assets/icon-prod/art-512.png": "8950c037534c4a3e6eea97e2ea59218a3417732ea2b414f746f7e585da6513e2",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.icns": "c7d896c683309cfd91c064ee94b14143932cb0a1285f239ed9c2bb29f4be49f6",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.ico": "1709aa98966cff8877f44809b8ec515b68dbd93b6ae528821d5a985bbaf0e6ec",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.icon/Assets/icon.png": "718a701c864a3dd14051b86c5b353f3fe3929e948ae66bf9e120a0061676c84e",
    "packages/desktop/apps/desktop/assets/icon-prod/icon.png": "8950c037534c4a3e6eea97e2ea59218a3417732ea2b414f746f7e585da6513e2",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/128.png": "3c7271f538eac38e26c6cab890426af3e95de6a16c0e556047968fdca1ad0eda",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/16.png": "f92e0f07fcefaa6015d6021b3da2569a83bab9b22173b36400f190cd69c60ea8",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/22.png": "b34cddf9ca2d5eed8325492bd53c34de38911fa890eb97a72783654e439ce078",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/24.png": "d9425d37db8864a9eb380dbb1f09064566dee9f30f7a9df44363dc5a2a867dd7",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/256.png": "6dcdf086b275873a7a829b17904a3c235102af2d3a7974d0b4bfaf520577a8e1",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/32.png": "ae95cb3fbcebf751a219ee136e4132e4fb2425b7cde240567b9db11c6fc9bc0e",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/48.png": "d40924edd3598dec54e07903a3cdaabae32ac84ee5c4fc54ca55d385d48f8a2a",
    "packages/desktop/apps/desktop/assets/icon-prod/linux/64.png": "c39667724233a702c5ee457dc2a4fe0e47675bb853380a6afa84be7442bfb36d",
    "packages/desktop/apps/desktop/assets/icon.icns": "c7d896c683309cfd91c064ee94b14143932cb0a1285f239ed9c2bb29f4be49f6",
    "packages/desktop/apps/desktop/assets/icon.ico": "1709aa98966cff8877f44809b8ec515b68dbd93b6ae528821d5a985bbaf0e6ec",
    "packages/desktop/apps/desktop/assets/icon/art-512.png": "8950c037534c4a3e6eea97e2ea59218a3417732ea2b414f746f7e585da6513e2",
    "packages/desktop/apps/desktop/assets/icon/icon-1024.png": "718a701c864a3dd14051b86c5b353f3fe3929e948ae66bf9e120a0061676c84e",
    "packages/desktop/apps/desktop/assets/icon/linux/128.png": "3c7271f538eac38e26c6cab890426af3e95de6a16c0e556047968fdca1ad0eda",
    "packages/desktop/apps/desktop/assets/icon/linux/16.png": "f92e0f07fcefaa6015d6021b3da2569a83bab9b22173b36400f190cd69c60ea8",
    "packages/desktop/apps/desktop/assets/icon/linux/22.png": "b34cddf9ca2d5eed8325492bd53c34de38911fa890eb97a72783654e439ce078",
    "packages/desktop/apps/desktop/assets/icon/linux/24.png": "d9425d37db8864a9eb380dbb1f09064566dee9f30f7a9df44363dc5a2a867dd7",
    "packages/desktop/apps/desktop/assets/icon/linux/256.png": "6dcdf086b275873a7a829b17904a3c235102af2d3a7974d0b4bfaf520577a8e1",
    "packages/desktop/apps/desktop/assets/icon/linux/32.png": "ae95cb3fbcebf751a219ee136e4132e4fb2425b7cde240567b9db11c6fc9bc0e",
    "packages/desktop/apps/desktop/assets/icon/linux/48.png": "d40924edd3598dec54e07903a3cdaabae32ac84ee5c4fc54ca55d385d48f8a2a",
    "packages/desktop/apps/desktop/assets/icon/linux/64.png": "c39667724233a702c5ee457dc2a4fe0e47675bb853380a6afa84be7442bfb36d",
    "packages/desktop/apps/desktop/assets/windows/app.manifest": "5ce156a66376c28f478c62720a2785256c4a419075fc33e7cdd1d2f5656ee516",
    "packages/desktop/apps/desktop/build.rs": "5ce93f588c76410a84e9ec9694b4acb301aebd38fc8753b37382478b60a42fb1",
    "packages/desktop/apps/installer/build.rs": "5f6cfa923165ddbbd392f67593084bb6291b07bd1fbcc887e865ed03ed568822",
    "packages/desktop/crates/opencode-i18n/build.rs": "10dfc1f26f8c1e3fe90852423deff1f2c79a0d2b857e22132f08dace9948834d"
}
FONT_ASSETS = {
    "packages/desktop/THIRD_PARTY_NOTICES.md": ["M", "57df1e95676ac573da18c9356c0508b0c483e09f99ede9bb12f1183402dcc9e7"],
    "packages/desktop/apps/desktop/assets/fonts/Electrolize-Regular.ttf": ["A", "aa81ab9015fc0190bb5e68c50290565c7a4a723ddf32b88774aaff05cdd66bca"],
    "packages/desktop/apps/desktop/assets/fonts/Tektur.ttf": ["A", "a4c451e5336874811267c2a514efa09bca7bc8cabf32a310f0b44e111eacb933"],
    "packages/desktop/apps/web/fonts/Electrolize-Regular.woff2": ["A", "085a440680cb72c517d2df082060165646f22ccd0f4fe09c29d19ce6ba4de875"],
    "packages/desktop/apps/web/fonts/Tektur.woff2": ["A", "69ea1df1104b725fcb2c05fc186711afedf367a95f6d8d5e4054c9d473e4c071"],
}
def apply(files):
    for name,data in files.items():
        subprocess.run(["git","-C","up","apply","--index","--whitespace=nowarn","-"],input=data,check=True)
        delta=git("diff","--cached","--name-status","--no-renames","HEAD").splitlines()
        require(delta,"no changes")
        for row in delta:
            state,p=row.split("\t")
            if p in FONT_ASSETS:
                require(git("ls-files","-s","--",p).startswith("100644 "),"unexpected font file mode "+p)
                require([state,sha((Path("up")/p).read_bytes())]==FONT_ASSETS[p],f"unexpected font or notice {p}")
                continue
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
    require(sha(stage.read_bytes())=="aec32f0de23c70811a587a903ded0640f9bcf40caec635c33412ac1cc5a5bea5","review changes to the native plugin staging block before updating this pin")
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
