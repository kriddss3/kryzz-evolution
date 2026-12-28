"""Offline tests. All GitHub access and publishing are mocked."""
import gate as g
from pathlib import Path
import tempfile,subprocess,json,os,io,contextlib,zipfile
from unittest.mock import patch
from copy import deepcopy
def reject(fn,*args):
    try:fn(*args)
    except (ValueError,KeyError):return
    raise AssertionError('unexpected acceptance')
def commit(message):
    g.git('add','.')
    g.git('-c','user.name=Local','-c','user.email=test@example.invalid','commit','-q','-m',message)
    return g.git('rev-parse','HEAD')
def generate(*cmd):
    out=io.StringIO()
    with contextlib.redirect_stdout(out):g.main(*cmd)
    return out.getvalue().strip()
def event(parent,head,msg):
    os.environ.update(GITHUB_EVENT_NAME='push',GITHUB_REF=g.REF,GITHUB_SHA=head,GITHUB_ACTOR_ID=str(g.OWNER),GITHUB_ACTOR='kriddss3',TRIGGER_LOGIN='kriddss3')
    return dict(repository=dict(full_name=g.REPO,id=g.RID,owner=dict(id=g.OWNER),private=False),before=parent,after=head,ref=g.REF,sender=dict(id=g.OWNER),head_commit=dict(message=msg))
def fixtures():
    g.git('init','-q')
    g.MAN.parent.mkdir()
    g.MAN.write_text('{"version":"1.0.0"}')
    init=commit('Initial review')
    review='Kryzz review '+g.digest(g.MAN)
    Path('docs').write_text('review')
    base=commit(review)
    assert g.intent(event(init,base,review))[1] is False
    msg=generate('request-attest')
    source=commit(msg)
    e=event(base,source,msg)
    assert g.intent(e)==(g.digest(g.MAN),True)
    for key,bad in [('forced',True),('before','0'*40),('after','1'*40),('sender',dict(id=10)),('ref','refs/heads/main'),('head_commit',dict(message=msg+' extra'))]:
        reject(g.intent,{**e,key:bad})
    with patch.dict(os.environ,TRIGGER_LOGIN='other'):reject(g.intent,e)
    with patch.dict(os.environ,GITHUB_EVENT_NAME='workflow_dispatch',DISPATCH_MANIFEST=g.digest(g.MAN)):assert not g.intent(e)[1]
    content=b'unit test inert data'
    sig=b'test signature bytes'
    outer=Path('artifact.zip')
    outer_data=io.BytesIO()
    with zipfile.ZipFile(outer_data,'w') as z:z.writestr(g.ZIP,content);z.writestr(g.SIG,sig)
    msg=generate('request-draft','11','1','33',g.sha(outer_data.getvalue()),g.sha(content),g.sha(sig))
    target=commit(msg)
    e=event(source,target,msg)
    a=g.load(e)
    reject(g.load,{**e,'before':'0'*40})
    outer.write_bytes(outer_data.getvalue())
    out=Path('test');out.mkdir()
    g.unpack(a,outer,out)
    reject(g.unpack,{**a,'zip_sha256':'b'*64},outer,out)
    with zipfile.ZipFile(outer,'a') as z:z.writestr('../escape','test')
    reject(g.unpack,{**a,'artifact_sha256':g.digest(outer)},outer,out)
    assert not Path('escape').exists()
    r=dict(id=11,run_attempt=1,actor=dict(id=g.OWNER),triggering_actor=dict(id=g.OWNER),head_branch=g.BRANCH,head_sha=source,event='push',repository=dict(id=g.RID),head_repository=dict(id=g.RID),status='completed',conclusion='success',path=g.WF)
    jobs=dict(total_count=len(g.JOBS),jobs=[dict(name=n,conclusion='success',run_id=11,run_attempt=1,head_sha=source) for n in g.JOBS])
    art=dict(id=33,name='stable-pair-1',expired=False,digest='sha256:'+a['artifact_sha256'],size_in_bytes=413,workflow_run=dict(id=11,repository_id=g.RID,head_repository_id=g.RID,head_branch=g.BRANCH,head_sha=source))
    g.checkrun(a,r,jobs,art)
    for k,v in [('conclusion','failure'),('path','other.yml'),('event','pull_request'),('head_sha',base),('head_branch','main'),('run_attempt',2),('actor',dict(id=404))]:
        reject(g.checkrun,a,{**r,k:v},jobs,art)
    for k,v in [('expired',True),('name','other'),('digest','sha256:'+'0'*64),('id',444)]:
        reject(g.checkrun,a,r,jobs,{**art,k:v})
    j=deepcopy(jobs);j['jobs'][0]['conclusion']='skipped'
    reject(g.checkrun,a,r,j,art)
    cert=dict(sourceRepositoryIdentifier=str(g.RID),sourceRepositoryOwnerIdentifier=str(g.OWNER),runnerEnvironment='github-hosted',subjectAlternativeName=f'https://github.com/{g.REPO}/{g.WF}@{g.REF}',runInvocationURI=f'https://github.com/{g.REPO}/actions/runs/11/attempts/1')
    g.checkcert(a,cert)
    reject(g.checkcert,a,{**cert,'runInvocationURI':cert['runInvocationURI']+'0'})
    d=dict(id=1,draft=True,prerelease=False,tag_name=g.tag(a),target_commitish=source,assets=[dict(name=g.ZIP,state='uploaded',digest='sha256:'+a['zip_sha256']),dict(name=g.SIG,state='uploaded',digest='sha256:'+a['bundle_sha256'])])
    g.release_check(a,d,True)
    reject(g.release_check,a,{**d,'draft':False,'immutable':False},False)
    reject(g.release_check,a,{**d,'target_commitish':base},True)
    log=[]
    def fake(path,*args):
        log.append((path,args))
        if path=='immutable-releases':return {'enabled':True}
        if path.startswith('git/matching-refs'):return []
        if path=='git/refs':return {}
        if path.startswith('git/ref/'):return dict(object=dict(type='commit',sha=source))
        if path=='releases/latest':return dict(id=1)
        if path=='releases/1':
            if not args:return d
            return {**d,'draft':False,'immutable':True,'html_url':'LOCAL-TEST'}
        raise AssertionError(path)
    approval=g.digest(g.APP)
    with patch.dict(os.environ,GITHUB_ACTIONS='false'),patch.object(g,'gh',return_value={'id':g.OWNER}),patch.object(g,'inspect'),patch.object(g,'api',return_value={'enabled':False}) as blocked:
        reject(g.publish,1,approval)
        assert blocked.call_count==1
    with patch.dict(os.environ,GITHUB_ACTIONS='false'),patch.object(g,'gh',return_value={'id':g.OWNER}),patch.object(g,'inspect'),patch.object(g,'api',side_effect=fake),patch('builtins.input',return_value=f'Publish {g.tag(a)} {source} {approval}'):
        generate('publish',1,approval)
    assert [args[1] for _,args in log if args]==['POST','PATCH']
    assert [p for p,_ in log].count('immutable-releases')==3
    other=generate('request-attest');Path('docs').write_text('unauthorized adjacent edit')
    reject(g.intent,event(target,commit(other),other))
    print('PASS owner intent, parent adjacency, source pin, run and attempt, complete jobs, artifacts, bundle, owner-only draft approval, admin refusal and simulated release')
if __name__=='__main__':
    initial=Path.cwd()
    with tempfile.TemporaryDirectory() as d:
        os.chdir(d)
        try:fixtures()
        finally:os.chdir(initial)
