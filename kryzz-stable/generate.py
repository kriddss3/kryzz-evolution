"""Create the permanent bootstrap locally, then print the CMD only after independent hosting verification."""
from pathlib import Path
import base64,hashlib,sys,re,urllib.request
pin='b751601b8a079b8cbacff365715fa4f4dd769f90aed105cf517debc3903fcd91'
root=Path(__file__).resolve().parent
def digest(b):return hashlib.sha256(b).hexdigest()
def material():
    keys=(root/'trusted.jsonl').read_bytes()
    if digest(keys)!=pin:raise ValueError('Trust root mismatch')
    source=(root/'stable.ps1').read_bytes().replace(b'\r\n',b'\n')
    if source.count(b'@ROOTS@')!=1: raise ValueError('Unexpected bootstrap template')
    return source.replace(b'@ROOTS@',base64.b64encode(keys))
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args): return None
def line(commit,expected):
    data=material()
    if not re.fullmatch('[0-9a-f]{40}',commit) or digest(data)!=expected:raise ValueError('Unexpected bootstrap pin')
    url=f'https://raw.githubusercontent.com/kriddss3/kryzz-evolution/{commit}/kryzz-stable/bootstrap.ps1'
    with urllib.request.build_opener(NoRedirect).open(url,timeout=45) as response:
        if response.status!=200 or response.read(len(data)+1)!=data: raise ValueError('Unexpected hosted bytes')
    cmd=fr'''"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -Command "$ErrorActionPreference='Stop';$r=[Net.HttpWebRequest]::Create('{url}');$r.AllowAutoRedirect=$false;$s=$r.GetResponse();if([int]$s.StatusCode -ne 200){{throw 'HTTP'}};$b=New-Object byte[] {len(data)};$f=$s.GetResponseStream();$i=0;while($i -lt $b.Length){{$n=$f.Read($b,$i,$b.Length-$i);if(!$n){{throw 'Truncated'}};$i+=$n}};if($f.ReadByte() -ne -1){{throw 'Oversize'}};$s.Dispose();if([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)).Replace('-','') -ne '{expected}'){{throw 'Bootstrap mismatch'}};& ([scriptblock]::Create([Text.Encoding]::ASCII.GetString($b)))" && set "PATH=%LOCALAPPDATA%\KryzzStable\bin;%PATH%" && "%SystemRoot%\System32\where.exe" kryzz && kryzz --version'''
    if len(cmd)>2000:raise ValueError('Command too long')
    print(cmd)
if __name__=='__main__':
    if len(sys.argv)==1:
        b=material()
        (root/'bootstrap.ps1').write_bytes(b)
        print(digest(b))
    else:line(*sys.argv[1:])
