"""Generate a batch rehearsal. Substitute only the approved local bootstrap transport."""
import hashlib,sys
from pathlib import Path
from importlib.util import spec_from_file_location,module_from_spec
spec=spec_from_file_location("installer",Path(__file__).with_name("stable-command.py"))
mod=module_from_spec(spec)
spec.loader.exec_module(mod)
base=Path(sys.argv[1])
data=(base/'test-bootstrap.ps1').read_bytes()
line=mod.line(sys.argv[2],hashlib.sha256(data).hexdigest())
line=line[:line.index('$r=[Net.HttpWebRequest]')]+r"$b=[IO.File]::ReadAllBytes($env:GITHUB_WORKSPACE+'\candidate\test-bootstrap.ps1');"+line[line.index('if([BitConverter]'):]
line=line.replace('%K','%%K')
batch=r'''@echo off
setlocal DisableDelayedExpansion
'''+line+r'''
if errorlevel 1 exit /b 55
where.exe kryzz
if errorlevel 1 exit /b 56
powershell.exe -NoProfile -Command "if(@(& where.exe kryzz)[0] -ne ($env:LOCALAPPDATA+'\KryzzStable\bin\kryzz.exe')){throw 'CMD would invoke a stale launcher'}"
if errorlevel 1 exit /b 59
kryzz --version
if errorlevel 1 exit /b 57
kryzz desktop --version
if errorlevel 1 exit /b 58
powershell.exe -NoProfile -Command "$p=$env:Path.Split(';');$b=$env:LOCALAPPDATA+'\KryzzStable\bin';if($p[0] -ne $b -or @($p -eq $b).Count -ne 1 -or $p -contains ($env:LOCALAPPDATA+'\KryzzPortable\bin') -or $p -contains ($env:LOCALAPPDATA+'\KryzzEvolution\bin')){throw 'CMD PATH migration failed'}"
exit /b %errorlevel%
'''
(base/'test-command.cmd').write_bytes(batch.replace('\n','\r\n').encode('ascii'))
