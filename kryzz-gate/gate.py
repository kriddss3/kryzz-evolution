"""No network in intent, request-attest or request-draft. Draft never publishes."""
import hashlib,json,os,re,subprocess,sys,tempfile,zipfile
from pathlib import Path
REPO='kriddss3/kryzz-evolution'
OWNER=181084927
RID=1515047429
BRANCH='ci/kryzz-windows'
REF='refs/heads/'+BRANCH
WF='.github/workflows/kryzz-proof.yml'
ZIP='Kryzz-windows-x64.zip'
SIG=ZIP+'.jsonl'
MAN=Path('integration/manifest.json')
APP=Path('integration/release-approval.json')
ATT=Path('integration/attest.txt')
JOBS={'review','web','native','cli','verify','provenance','stable-test'}
def ok(test,why):
    if not test: raise ValueError(why)
def sha(data):return hashlib.sha256(data).hexdigest()
def digest(file):
    with open(file,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def hexpin(s,n=64):
    ok(type(s)==str and re.fullmatch('[0-9a-f]{'+str(n)+'}',s),'invalid digest')
    return s
def num(x):
    ok(type(x)==int and 0<x<2**63,'invalid ID')
    return x
def git(*args):
    return subprocess.check_output(['git',*args],text=True).rstrip('\n')
def gh(*args,raw=False):
    data=subprocess.check_output(['gh',*args],env=dict(os.environ,GH_HOST='github.com',GH_NO_UPDATE_NOTIFIER='1',GH_PROMPT_DISABLED='1'))
    if raw:return data
    return json.loads(data)
def api(path,*args):return gh('api','repos/'+REPO+'/'+path,*args)
def emit(k,v):
    with open(os.environ['GITHUB_OUTPUT'],'a') as f: print(k+'='+v,file=f)
def identity(event):
    repo=event['repository']
    ok(repo['full_name']==REPO and repo['id']==RID and repo['owner']['id']==OWNER and repo['private'] is False,'repository identity')
    ok(os.environ['GITHUB_REF']==REF and git('rev-parse','HEAD')==os.environ['GITHUB_SHA'],'ref or head mismatch')
def owner(event):
    ok(os.environ['GITHUB_EVENT_NAME']=='push' and event['ref']==REF and not event.get('forced') and not event.get('deleted'),'requires ordinary push')
    ok(event['sender']['id']==OWNER and os.environ['GITHUB_ACTOR_ID']==str(OWNER) and os.environ['TRIGGER_LOGIN']==os.environ['GITHUB_ACTOR']=='kriddss3','requires owner push and owner trigger')
def approval(event,parent,path,subject):
    owner(event)
    hexpin(parent,40)
    ok(event['before']==parent and event['after']==os.environ['GITHUB_SHA'],'push must advance from exact reviewed SHA')
    ok(git('show','-s','--format=%P','HEAD')==parent,'single direct parent required')
    ok(git('diff','--name-only','--no-renames',parent,'HEAD')==str(path),'only the approval file may change')
    ok(git('ls-tree','HEAD','--',str(path)).startswith('100644 blob '),'approval must be a regular file')
    ok(git('show','-s','--format=%B','HEAD')==subject and event['head_commit']['message'].rstrip('\n')==subject,'commit message must be exact')
def intent(event):
    identity(event)
    h=digest(MAN)
    if os.environ['GITHUB_EVENT_NAME']=='workflow_dispatch':
        ok(os.environ.get('DISPATCH_MANIFEST')==h,'digest mismatch')
        return h,False
    msg=git('show','-s','--format=%B','HEAD')
    if msg=='Kryzz review '+h:return h,False
    parent=hexpin(event['before'],40)
    subject=f'Kryzz attest {parent} {h}'
    approval(event,parent,ATT,subject)
    ok(ATT.read_bytes()==(subject+'\n').encode(),'explicit attestation request missing')
    return h,True
def validate_receipt(a):
    ok(set(a)=={'source','run','attempt','artifact','artifact_sha256','zip_sha256','bundle_sha256','manifest_sha256','version'},'unexpected approval fields')
    hexpin(a['source'],40)
    for k in ('run','attempt','artifact'):num(a[k])
    for k in ('zip_sha256','bundle_sha256','artifact_sha256','manifest_sha256'):hexpin(a[k])
    ok(re.fullmatch(r'(?:0|[1-9][0-9]{0,3})(?:\.(?:0|[1-9][0-9]{0,3})){2}',a['version']) and a['version']!='0.0.0','invalid version')
    ok(digest(MAN)==a['manifest_sha256'] and json.loads(MAN.read_bytes())['version']==a['version'],'manifest mismatch')
    return a
def load(event):
    identity(event)
    a=validate_receipt(json.loads(APP.read_bytes()))
    approval(event,a['source'],APP,'Kryzz draft '+digest(APP))
    return a
def checkrun(a,run,jobs,artifact):
    ok(run['repository']['id']==run['head_repository']['id']==RID and run['id']==a['run'] and run['run_attempt']==a['attempt'],'run or repository')
    ok(run['path']==WF and run['event']=='push' and run['head_sha']==a['source'] and run['head_branch']==BRANCH,'wrong workflow or source')
    ok(run['actor']['id']==run['triggering_actor']['id']==OWNER and run['status']=='completed' and run['conclusion']=='success','run failed or wrong actor')
    ok(jobs['total_count']==len(jobs['jobs'])==len(JOBS) and {j['name'] for j in jobs['jobs']}==JOBS,'missing or extra jobs')
    for j in jobs['jobs']:
        ok(j['conclusion']=='success' and j['run_id']==a['run'] and j['head_sha']==a['source'] and j['run_attempt']==a['attempt'],'wrong job status')
    ok(artifact['id']==a['artifact'] and artifact['name']=='stable-pair-'+str(a['attempt']) and artifact['expired'] is False and artifact['digest']=='sha256:'+a['artifact_sha256'],'artifact identity or expiry')
    w=artifact['workflow_run']
    ok(w['id']==a['run'] and w['repository_id']==w['head_repository_id']==RID and w['head_sha']==a['source'] and w['head_branch']==BRANCH,'artifact from different run')
    ok(0<artifact['size_in_bytes']<=1100000000,'oversize artifact')
def checkcert(a,cert):
    ok(cert['sourceRepositoryIdentifier']==str(RID) and cert['sourceRepositoryOwnerIdentifier']==str(OWNER) and cert['runnerEnvironment']=='github-hosted','wrong signer')
    ok(cert['subjectAlternativeName']==f'https://github.com/{REPO}/{WF}@{REF}','workflow identity')
    ok(cert['runInvocationURI']==f"https://github.com/{REPO}/actions/runs/{a['run']}/attempts/{a['attempt']}",'attested by different run')
def unpack(a,outer,d):
    ok(digest(outer)==a['artifact_sha256'],'download digest mismatch')
    with zipfile.ZipFile(outer) as arc:
        ok(sorted(arc.namelist())==[ZIP,SIG],'unexpected artifact entries')
        for f,k,limit in [(ZIP,'zip_sha256',1073741824),(SIG,'bundle_sha256',4194304)]:
            ok(0<arc.getinfo(f).file_size<=limit,'invalid asset size')
            arc.extract(f,d)
            ok(digest(d/f)==a[k],'approved asset bytes changed')
def inspect(a,d):
    base=f"actions/runs/{a['run']}"
    item=api(f"actions/artifacts/{a['artifact']}")
    checkrun(a,api(base),api(base+f"/attempts/{a['attempt']}/jobs?per_page=100"),item)
    outer=d/'approved.zip'
    with outer.open('xb') as out:
        subprocess.run(['gh','api',f"repos/{REPO}/actions/artifacts/{a['artifact']}/zip"],stdout=out,check=True)
    unpack(a,outer,d)
    result=gh('attestation','verify',str(d/ZIP),'--bundle',str(d/SIG),'--custom-trusted-root','kryzz-stable/trusted.jsonl','--repo',REPO,'--source-ref',REF,'--source-digest',a['source'],'--deny-self-hosted-runners','--signer-workflow',REPO+'/'+WF,'--format','json')
    ok(len(result)==1,'Expected one statement')
    checkcert(a,result[0]['verificationResult']['signature']['certificate'])
    with zipfile.ZipFile(d/ZIP) as z:
        ok(z.read('opencode-cli.version').decode('ascii').strip()==a['version'],'version mismatch')
        ok(('source '+a['source']+' ') in z.read('Kryzz-build.txt').decode('ascii'),'package source mismatch')
    print('Verified run',a['run'],'attempt',a['attempt'],'source',a['source'])
def tag(a):return 'kryzz-v'+a['version']
def release_check(a,r,draft):
    ok(r['draft'] is draft and r['prerelease'] is False and r['tag_name']==tag(a),'release identity')
    if draft:ok(r['target_commitish']==a['source'],'draft target mismatch')
    else:ok(r['immutable'] is True,'Published release was not locked. Stop distribution.')
    ok(len(r['assets'])==2 and {x['name']:x['digest'] for x in r['assets'] if x['state']=='uploaded'}=={ZIP:'sha256:'+a['zip_sha256'],SIG:'sha256:'+a['bundle_sha256']},'unexpected release assets')
def draft(a,d):
    ok(not any(x['ref']=='refs/tags/'+tag(a) for x in api('git/matching-refs/tags/'+tag(a))),'tag already exists')
    gh('release','create',tag(a),str(d/ZIP),str(d/SIG),'--draft','--target',a['source'],'--repo',REPO,'--title','Kryzz '+a['version'],'--notes','Kryzz Windows x64 portable. See the verified installation instructions.',raw=True)
    matches=[r for r in api('releases?per_page=100') if r['tag_name']==tag(a)]
    ok(len(matches)==1,'Inspect draft manually. Never retry automatically.')
    release_check(a,matches[0],True)
    print('Draft only. Release ID',matches[0]['id'])
def require_admin():
    ok(gh('api','user')['id']==OWNER,'Use the authenticated repository owner')
    ok(api('immutable-releases')['enabled'] is True,'Immutability is not enabled')
def publish(release,approval_hash):
    ok(os.environ.get('GITHUB_ACTIONS')!='true','Local owner operation only')
    ok(digest(APP)==hexpin(approval_hash),'reviewed approval hash required')
    a=validate_receipt(json.loads(APP.read_bytes()))
    rid='releases/'+str(num(int(release)))
    require_admin()
    release_check(a,api(rid),True)
    with tempfile.TemporaryDirectory() as tmp:inspect(a,Path(tmp))
    text=f"Publish {tag(a)} {a['source']} {approval_hash}"
    print('Review the exact approval and digests, then type',text)
    ok(input()==text,'Cancelled')
    require_admin()
    release_check(a,api(rid),True)
    refs=[r for r in api('git/matching-refs/tags/'+tag(a)) if r['ref']=='refs/tags/'+tag(a)]
    if not refs:api('git/refs','--method','POST','-f','ref=refs/tags/'+tag(a),'-f','sha='+a['source'])
    def verify_tag():
        target=api('git/ref/tags/'+tag(a))['object']
        ok(target['type']=='commit' and target['sha']==a['source'],'wrong tag')
    verify_tag()
    require_admin()
    release_check(a,api(rid),True)
    r=api(rid,'--method','PATCH','-F','draft=false','-F','prerelease=false','-f','make_latest=true')
    release_check(a,r,False)
    verify_tag()
    ok(api('releases/latest')['id']==r['id'],'verify latest manually')
    print('Verified immutable public release',r['html_url'])
def main(cmd,*args):
    if cmd=='request-attest':
        msg='Kryzz attest '+hexpin(git('rev-parse','HEAD'),40)+' '+digest(MAN)
        ATT.write_bytes((msg+'\n').encode())
        print(msg)
    elif cmd=='request-draft':
        run,attempt,aid,outer,ziphash,bundlehash=args
        a=validate_receipt(dict(source=git('rev-parse','HEAD'),run=int(run),attempt=int(attempt),artifact=int(aid),artifact_sha256=outer,zip_sha256=ziphash,bundle_sha256=bundlehash,manifest_sha256=digest(MAN),version=json.loads(MAN.read_bytes())['version']))
        APP.write_bytes((json.dumps(a,sort_keys=True,indent=2)+'\n').encode())
        print('Kryzz draft '+digest(APP))
    elif cmd=='publish':publish(*args)
    else:
        event=json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_bytes())
        if cmd=='intent':
            h,on=intent(event)
            emit('manifest',h);emit('attest',str(on).lower())
        elif cmd in ('inspect','draft'):
            a=load(event)
            with tempfile.TemporaryDirectory() as tmp:
                inspect(a,Path(tmp))
                if cmd=='draft':draft(a,Path(tmp))
        else:raise ValueError('unknown operation')
if __name__=='__main__':main(*sys.argv[1:])
