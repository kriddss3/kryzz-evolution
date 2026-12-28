"""Optional Cargo archive cache for the dedicated Windows proof only."""
import hashlib,os,re,shutil,sys,tomllib
from pathlib import Path
ACTION='0057852bfaa89a56745cba8c7296529d2fc39830'
def edit():
    path=Path('.github/workflows/kryzz-proof.yml')
    src=path.read_text()
    start='      - shell: bash\n        working-directory: up/packages/desktop'
    end='          cargo fetch --locked --target x86_64-pc-windows-msvc\n'
    if src.count(start)!=1 or src.count(end)!=1 or 'id: crates' in src: raise ValueError('Review proof changes')
    k="kryzz-archives-v1-windows-msvc-${{ hashFiles('up/packages/desktop/Cargo.lock','up/packages/desktop/rust-toolchain.toml') }}"
    restore="""      - if: vars.KRYZZ_CACHE == 'true'
        uses: actions/cache/restore@PIN
        id: crates
        with:
          key: KEY
          path: ${{ runner.temp }}/kryzz-crates
      - if: steps.crates.outputs.cache-hit == 'true'
        run: python kryzz-stable/cache.py restore
"""
    save="""      - if: vars.KRYZZ_CACHE == 'true' && steps.crates.outputs.cache-hit != 'true'
        id: pack
        run: python kryzz-stable/cache.py pack
      - if: steps.pack.outputs.ready == 'true'
        continue-on-error: true
        uses: actions/cache/save@PIN
        with:
          key: KEY
          path: ${{ runner.temp }}/kryzz-crates
"""
    # Only the native checkout needs this adjacent helper.
    start_index=src.index('  native:\n')
    src=src[:start_index]+src[start_index:].replace('          sparse-checkout: kryzz-ci','          sparse-checkout: |\n            kryzz-ci\n            kryzz-stable',1)
    src=src.replace(start,restore.replace('PIN',ACTION).replace('KEY',k)+start)
    src=src.replace(end,end+save.replace('PIN',ACTION).replace('KEY',k))
    path.write_bytes(src.encode())
def transfer(mode,lock,staging,cargo):
    if mode not in ('pack','restore'):raise ValueError('mode')
    checks={p['name']+'-'+p['version']+'.crate':p['checksum'] for p in tomllib.loads(lock.read_text(encoding='utf8'))['package'] if p.get('source')=='registry+https://github.com/rust-lang/crates.io-index'}
    src,dst=(cargo,staging) if mode=='pack' else (staging,cargo)
    if mode=='pack' and staging.exists():return 0
    tocopy=[]
    total=0
    if src.is_symlink() or getattr(src,'is_junction',lambda:False)():raise ValueError('Link')
    for file in src.glob('index.crates.io-*/*.crate'):
        if file.name not in checks or not re.fullmatch('index[.]crates[.]io-[a-f0-9]{16}',file.parent.name):continue
        if file.is_symlink() or file.parent.is_symlink() or file.resolve().parent.parent!=src.resolve() or not file.is_file():raise ValueError('Unexpected path')
        total+=file.stat().st_size
        if total>512*1024*1024:return 0
        if hashlib.sha256(file.read_bytes()).hexdigest()!=checks[file.name]:raise ValueError('Checksum mismatch '+file.name)
        tocopy.append((file,dst/file.parent.name/file.name))
    for file,out in tocopy:
        out.parent.mkdir(parents=True,exist_ok=True)
        if out.exists():continue
        with file.open('rb') as a,out.open('xb') as b:shutil.copyfileobj(a,b)
    return len(tocopy)
if __name__=='__main__':
    mode=sys.argv[1]
    if mode=='edit':edit()
    else:
        cargo=Path(os.environ.get('CARGO_HOME') or Path.home()/'.cargo')/'registry/cache'
        staging=Path(os.environ['RUNNER_TEMP'])/'kryzz-crates'
        n=transfer(mode,Path('up/packages/desktop/Cargo.lock'),staging,cargo)
        print(n,'verified archives')
        if n and mode=='pack':
            with open(os.environ['GITHUB_OUTPUT'],'a') as f:print('ready=true',file=f)
