# Regression only. No installation or registry writes. Run under Windows PowerShell.
$ErrorActionPreference='Stop'
$file=Join-Path $PSScriptRoot '..\kryzz-stable\stable-test.ps1'
$source=[IO.File]::ReadAllText($file)
$start=$source.LastIndexOf('Push-Location $legacy',[StringComparison]::Ordinal)
if($start -lt 0 -or $source.TrimEnd() -notmatch '(?m)^exit 0\z'){throw 'Review stable-test exit contract'}
$tail=$source.Substring($start)
$dir=Join-Path $env:RUNNER_TEMP ('exit-'+[guid]::NewGuid())
New-Item -ItemType Directory -Path $dir | Out-Null
$fixture=@'
$base=$legacy=$stable=$PSScriptRoot
$active='fixture'
$markers=@("$base\active")
$hashes=@{}
$hashes[$markers[0]]=(Get-FileHash -LiteralPath $markers[0]).Hash
$reg=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$false)
$registered=$reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
'@
# Recreate the Actions wrapper around the actual final rejection and preservation checks.
$wrapper=@'
$ErrorActionPreference='Stop'
try { & "$PSScriptRoot\child.ps1" *> $null } catch { exit 1 }
if(Test-Path -LiteralPath variable:\LASTEXITCODE){exit $LASTEXITCODE}
'@
[IO.File]::WriteAllText("$dir\wrapper.ps1",$wrapper)
function Probe($body,$message,$status,$expected){
  [IO.File]::WriteAllText("$dir\active",'fixture')
  [IO.File]::WriteAllText("$dir\child.ps1",$fixture+"`n"+$body)
  [IO.File]::WriteAllText("$dir\test-command.cmd","@echo $message`r`n@exit /b $status`r`n")
  & "$PSHOME\powershell.exe" -NoProfile -NonInteractive -File "$dir\wrapper.ps1" *> $null
  if($LASTEXITCODE -ne $expected){throw "Expected wrapper exit $expected, got $LASTEXITCODE"}
}
Probe ($tail -replace '(?m)^exit 0\s*\z','') 'Kryzz is masked' 1 1
Probe $tail 'Kryzz is masked' 1 0
Probe $tail 'Kryzz is masked' 0 1
Probe $tail 'incorrect reason' 1 1
Probe ('[IO.File]::WriteAllText("$base\active","changed")' + [Environment]::NewLine + $tail) 'Kryzz is masked' 1 1
Write-Host 'Windows shell regression passed. The expected rejection alone permits success.'
exit 0
