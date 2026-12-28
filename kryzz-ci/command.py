"""After independent review and authorized hosting only. Reads GitHub raw files and prints one line."""
from pathlib import Path
import json,re,sys,hashlib,urllib.request,base64
def require(ok,msg):
    if not ok: raise ValueError(msg)
def sha(b): return hashlib.sha256(b).hexdigest()
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args): return None
def make(c,serial,h):
    require(re.fullmatch('[a-f0-9]{40}',c) and re.fullmatch('[1-9][0-9]{0,11}',serial) and re.fullmatch('[a-f0-9]{64}',h),'bad pin')
    url=f'https://raw.githubusercontent.com/kriddss3/kryzz-evolution/{c}/releases/windows-x64/proof/{serial}/setup.ps1'
    cmd=fr"""powershell.exe -NoProfile -NoLogo -Command "$ErrorActionPreference='Stop';$r=[Net.HttpWebRequest]::Create('{url}');$r.AllowAutoRedirect=$false;$s=$r.GetResponse();if([int]$s.StatusCode -ne 200){{throw 'HTTP'}};$m=New-Object IO.MemoryStream;$s.GetResponseStream().CopyTo($m);$s.Dispose();$b=$m.ToArray();if([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)).Replace('-','') -ne '{h}'){{throw 'Invalid Kryzz setup digest'}};& ([scriptblock]::Create([Text.Encoding]::ASCII.GetString($b))) '{c}'" && set "PATH=%LOCALAPPDATA%\KryzzPortable\bin;%PATH%" && where.exe kryzz && kryzz --version"""
    require(len(cmd)<7900,'oversize CMD')
    return cmd
def main(folder,c,pin):
    base=Path(folder)
    r=json.loads((base/'receipt.json').read_text(encoding='ascii'))
    serial=r['serial']
    cmd=make(c,serial,pin)
    root=base/'releases/windows-x64/proof'/serial
    raw=(root/'setup.ps1').read_bytes()
    require(sha(raw)==pin==r['setup_sha256'].lower(),'compare independently reviewed SHA-256')
    env=json.loads(base64.b64decode(re.search(rb"\}else\{\$manifest=\[Convert\]::FromBase64String\('([^']+)'\)",raw)[1]))
    m=json.loads(base64.b64decode(env['payload']))
    require(m['serial']==serial and m['commit']==r['source'] and m['version']==r['version'],'receipt does not match')
    def verify(name,digest):
        url=f'https://raw.githubusercontent.com/kriddss3/kryzz-evolution/{c}/releases/windows-x64/proof/{serial}/{name}'
        with urllib.request.build_opener(NoRedirect).open(url,timeout=120) as response:
            data=response.read(25165825)
            require(response.status==200 and len(data)<=25165824 and sha(data)==digest and (root/name).read_bytes()==data,'remote mismatch '+name)
            return data
    verify('setup.ps1',pin)
    total=hashlib.sha256()
    for i,d in enumerate(m['chunks']): total.update(verify(f'parts/{serial}/{i}',d))
    require(total.hexdigest()==m['sha']==r['pair_sha256'].lower(),'pair digest')
    print(cmd)
if __name__=='__main__': main(*sys.argv[1:])
