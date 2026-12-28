"""Generate the permanent CMD bootstrap from an immutable reviewed commit."""
import hashlib,re,subprocess,sys,urllib.request
from pathlib import Path
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*a):return None
def line(commit,digest):
    if not re.fullmatch('[0-9a-f]{40}',commit) or not re.fullmatch('[0-9a-f]{64}',digest):raise ValueError('pin')
    url=f'https://raw.githubusercontent.com/kriddss3/kryzz-evolution/{commit}/kryzz-stable/bootstrap.ps1'
    return fr'''"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NoLogo -Command "$ErrorActionPreference='Stop';$r=[Net.HttpWebRequest]::Create('{url}');$r.AllowAutoRedirect=$false;$s=$r.GetResponse();if([int]$s.StatusCode -ne 200 -or $s.ContentLength -gt 262144){{throw 'Invalid response'}};$m=New-Object IO.MemoryStream;$s.GetResponseStream().CopyTo($m);$s.Dispose();$b=$m.ToArray();if([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)).Replace('-','') -ne '{digest}'){{throw 'Invalid installer digest'}};& ([scriptblock]::Create([Text.Encoding]::ASCII.GetString($b)))" && for /f "delims=" %K in ('%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -Command "$bin=$env:LOCALAPPDATA+'\KryzzStable\bin';$old=$env:LOCALAPPDATA+'\KryzzPortable\bin';$drop=(Test-Path -LiteralPath ($old+'\kryzz.exe')) -and (Get-FileHash -LiteralPath ($old+'\kryzz.exe')).Hash -eq 'ea281ebcf0fd3948113080625d7078f9d4fc951ccfeafe83ac2e79b21d268f55' -and (Test-Path -LiteralPath ($old+'\..\active')) -and [IO.File]::ReadAllText($old+'\..\active') -ceq '2-a20c42f1796ebf3fc5e433a5c11060a676db2416e1f8499e5d99755bd6ccd7c4';$legacy=$env:LOCALAPPDATA+'\KryzzEvolution\bin';$retire=(Test-Path -LiteralPath ($legacy+'\kryzz.exe')) -and (Get-FileHash -LiteralPath ($legacy+'\kryzz.exe')).Hash -eq '768ebdf9b129517d27c07cf8bb73e6b6fb1f21fd2dd18faf620b200d842cf74e';$p=foreach($e in $env:Path.Split(';')){{if($e.TrimEnd('\') -ne $bin -and (-not $drop -or $e.TrimEnd('\') -ne $old) -and (-not $retire -or $e.TrimEnd('\') -ne $legacy)){{$e}}}};(@($bin)+@($p)) -join ';'"') do @set "PATH=%K"'''
if __name__=='__main__':
    commit,digest=sys.argv[1:]
    cmd=line(commit,digest)
    path='kryzz-stable/bootstrap.ps1'
    data=subprocess.check_output(['git','show',commit+':'+path])
    if hashlib.sha256(data).hexdigest()!=digest or not data.isascii():raise ValueError('local pin')
    url=f'https://raw.githubusercontent.com/kriddss3/kryzz-evolution/{commit}/{path}'
    with urllib.request.build_opener(NoRedirect).open(url,timeout=30) as resp:
        if resp.status!=200 or resp.read(262145)!=data:raise ValueError('remote pin')
    print(cmd)
