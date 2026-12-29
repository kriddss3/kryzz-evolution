# Disposable GitHub-hosted VM only. Does not install on a developer PC.
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if(!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_REPOSITORY -ne 'kriddss3/kryzz-evolution'){throw 'Requires the dedicated GitHub Windows proof job'}
foreach($pair in @(@('opencode-cli.exe',$env:CLI_SHA),@('native.zip',$env:NATIVE_SHA),@('reviewed.zip',$env:EXPECTED))){
  if((Get-FileHash $pair[0]).Hash -ne $pair[1]){throw "Artifact mismatch $($pair[0])"}
}
$work=$pwd.Path
$ci=(Resolve-Path -LiteralPath (Join-Path $work 'kryzz-ci')).ProviderPath
$cs=(Resolve-Path -LiteralPath (Join-Path $ci 'Launch.cs')).ProviderPath
$bootstrap=(Resolve-Path -LiteralPath (Join-Path $work 'kryzz-stable\bootstrap.ps1')).ProviderPath
$launcher=Join-Path $ci 'kryzz.exe'
if(Test-Path -LiteralPath "$work\kryzz.exe"){throw 'Unexpected launcher in test directory'}
$stage="$work/stage"
[IO.Compression.ZipFile]::ExtractToDirectory("$work/native.zip",$stage)
Copy-Item opencode-cli.exe "$stage/opencode-cli.exe"
Set-Content "$stage/opencode-cli.version" $env:VERSION -Encoding ascii
Set-Content "$stage/Kryzz-build.txt" "Kryzz $env:VERSION upstream e78283a2217c8c7501c5b45a4687ab1781f8e8c2 source $env:GITHUB_SHA tree $env:TREE patch-bundle $env:EXPECTED" -Encoding ascii
foreach($name in 'opencode-desktop.exe','opencode-desktop.dll','opencode-cli.exe'){
  $file=[IO.File]::OpenRead("$stage/$name")
  try{
    $rd=[IO.BinaryReader]::new($file)
    if($rd.ReadUInt16() -ne 0x5a4d){throw 'MZ'}
    $file.Position=60
    $file.Position=$rd.ReadUInt32()
    if($rd.ReadUInt32() -ne 0x4550 -or $rd.ReadUInt16() -ne 0x8664){throw "Expected x64 PE $name"}
  }finally{$file.Dispose()}
}
if(!(Test-Path "$stage/LICENSE-opencode") -or !(Test-Path "$stage/THIRD_PARTY_NOTICES.md")){throw 'Missing notices'}
foreach($rel in 'learning/index.js','catalog/index.js','workflows/index.js','magi/tui.tsx','knowledge/index.js','gamekit/tui.js','knowledge/tui.js','knowledge/desktop/init.js','catalog/tui.js','catalog/desktop/init.js','learning/tui.js','workflows/tui.js','swarm/index.js','swarm/tui.js','swarm/run.mjs','swarm/handoff.mjs','swarm/roles.mjs','learning/notes.mjs','learning/global.mjs','knowledge/broad.mjs','knowledge/practice-adapters.mjs','knowledge/practice-signals.mjs','knowledge/practice-store.mjs','knowledge/reflect.mjs','knowledge/graph.mjs','knowledge/global.mjs','knowledge/lessons.mjs','magi/lesson.tsx','magi/tree.tsx','magi/branches.mjs','completion/index.js','completion/predict.mjs','completion/service.mjs','completion/settings.mjs'){
  if(!(Test-Path -LiteralPath "$stage/kryzz/2.6.7/kryzz-$rel" -PathType Leaf)){throw "Missing plugin $rel"}
}
[IO.Compression.ZipFile]::CreateFromDirectory($stage,"$work/pair.zip")
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /optimize+ /platform:x64 /target:exe "/out:$launcher" "/resource:$bootstrap,Kryzz.Stable.ps1" $cs
if($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $launcher -PathType Leaf)){throw 'Launcher build failed'}
. (Join-Path $ci 'portable.ps1')
$proof="$work/proof"
$key=[Security.Cryptography.RSA]::Create(3072)
try{
  # Two packaging serials of this SAME tested pair. No previous release is fabricated.
  $a=New-Portable $stage "$work/pair.zip" $launcher $env:VERSION ([string]([long]$env:SERIAL-1)) $env:GITHUB_SHA "$work/prior" $key
  $b=New-Portable $stage "$work/pair.zip" $launcher $env:VERSION $env:SERIAL $env:GITHUB_SHA $proof $key
}finally{$key.Dispose()}
$root="$env:LOCALAPPDATA\KryzzPortable"
if(Test-Path $root){throw 'Expected clean runner'}
$before=[Environment]::GetEnvironmentVariable('Path','User')
$session=$env:Path
$shadow="$work\stale"
New-Item -Type Directory $shadow|Out-Null
Set-Content "$shadow\kryzz.cmd" '@exit /b 93' -Encoding ascii
$env:Path="$shadow;$session"
function Exercise([string]$File,[string]$Choice){
  # Only network transport and typed answers are replaced on this disposable VM.
  $env:PROOF_PARTS=Split-Path $File
  $env:PROOF_CHOICE=$Choice
  & "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -File (Join-Path $ci 'rehearse.ps1') -File $File
}
Exercise $a 'YES'
$old=[IO.File]::ReadAllText("$root\active")
Exercise $b 'YES'
$new=[IO.File]::ReadAllText("$root\active")
if($old -eq $new -or !$new.StartsWith("$env:SERIAL-")){throw 'Update failed'}
Exercise $b 'R'
if([IO.File]::ReadAllText("$root\active") -ne $old){throw 'Rollback failed'}
Exercise $b 'YES'
if([IO.File]::ReadAllText("$root\active") -ne $new){throw 'Reactivation failed'}
$env:Path="$root\bin;$shadow;$session"
$installed=Join-Path $root "versions\$new"
if((Get-FileHash "$installed\opencode-cli.exe").Hash -ne $env:CLI_SHA){throw 'CLI drift'}
$direct=(& "$installed\opencode-desktop.exe" --version | Out-String).Trim()
Write-Host "Direct desktop version [$direct]"
if($LASTEXITCODE -ne 0 -or $direct -ne "opencode-rune $env:VERSION (stable)"){throw 'Unexpected direct native version'}
$found=@(& where.exe kryzz)
if($found[0] -ne "$root\bin\kryzz.exe" -or $found -notcontains "$shadow\kryzz.cmd"){throw "Wrong resolution $found"}
$cli=(& cmd.exe /d /c 'kryzz --version'|Out-String).Trim()
$gui=(& cmd.exe /d /c 'kryzz desktop --version'|Out-String).Trim()
if($cli -ne "kryzz v$env:VERSION" -or $gui -ne "opencode-rune $env:VERSION (stable)"){throw "Unexpected versions $cli and $gui"}
foreach($item in @(@('kryzz --help','directory'),@('kryzz auth --help','login'),@('kryzz run --help','server'),@('kryzz session --help','session'),@('kryzz update --help','rollback'))){
  $help=(& cmd.exe /d /c $item[0]|Out-String)
  if($help -notmatch $item[1]){throw "Missing command $($item[0])"}
}
$paths=(& cmd.exe /d /c 'kryzz debug paths' | Out-String)
$profileRoot=[IO.Path]::GetFullPath("$env:USERPROFILE\.kryzz-evolution\profile-v2")
foreach($name in 'config','data','state','cache','db'){
  if($paths -notmatch "(?im)^$name\s+(.+)$"){throw "Missing debug path $name"}
  $location=$Matches[1].Trim()
  $expectedRoot=if($name -eq 'db'){Join-Path $profileRoot 'data'}else{Join-Path $profileRoot $name}
  $actualRoot=if($name -eq 'db'){Split-Path -Parent $location}else{$location}
  if([IO.Path]::GetFullPath($actualRoot) -ne $expectedRoot){throw "Unexpected profile $name $location"}
  Write-Host "Kryzz $name $location"
}
python (Join-Path $ci 'prompt.py') "$root\bin\kryzz.exe"
# Non-destructive portable uninstall test. Unregister only the managed PATH entry.
$reg=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true)
$raw=$reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
if(!$raw.StartsWith("$root\bin;")){throw 'Persistent PATH priority failed'}
$reg.SetValue('Path',$raw.Substring(("$root\bin;").Length),$reg.GetValueKind('Path'))
$env:Path=$session
if([string][Environment]::GetEnvironmentVariable('Path','User') -ne [string]$before){throw 'PATH not restored'}
if(Get-Command kryzz -ErrorAction SilentlyContinue){throw 'Still on PATH'}
$receipt=[ordered]@{source=$env:GITHUB_SHA;tree=$env:TREE;upstream='e78283a2217c8c7501c5b45a4687ab1781f8e8c2';version=$env:VERSION;serial=$env:SERIAL;cli=$cli;desktop=$gui;native_direct=$direct;packaging=$env:GITHUB_SHA;setup_sha256=(Get-FileHash $b).Hash;pair_sha256=(Get-FileHash pair.zip).Hash;launcher_sha256=(Get-FileHash -LiteralPath $launcher).Hash;checks='Local transport. Same binary pair at two package serials. CMD, prompt, update, rollback, PATH detach. No GUI interaction.'}
$receipt|ConvertTo-Json|Set-Content "$proof/receipt.json" -Encoding ascii
Copy-Item reviewed.zip $proof
Get-Content "$proof/receipt.json"

if($env:KRYZZ_ATTEST -eq 'true'){
  Copy-Item $launcher "$stage/KryzzLauncher.exe"
  [IO.Compression.ZipFile]::CreateFromDirectory($stage,"$work/Kryzz-windows-x64.zip")
  "stable=$((Get-FileHash Kryzz-windows-x64.zip).Hash)" >> $env:GITHUB_OUTPUT
}
