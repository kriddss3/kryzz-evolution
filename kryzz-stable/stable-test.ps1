# Exercises the actual Windows transaction. The release metadata is local.
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_REPOSITORY -ne 'kriddss3/kryzz-evolution'){throw 'Windows proof job only'}
$base="$env:GITHUB_WORKSPACE\candidate"
$asset='Kryzz-windows-x64.zip'
$tagName="kryzz-v$env:VERSION"
$assets=@(foreach($name in @($asset,"$asset.jsonl")){
  $path="$base\$name"
  @{name=$name;browser_download_url="https://github.com/kriddss3/kryzz-evolution/releases/download/$tagName/$name";size=(Get-Item $path).Length;state='uploaded';digest=('sha256:'+(Get-FileHash $path).Hash.ToLowerInvariant())}
})
@{immutable=$true;draft=$false;prerelease=$false;tag_name=$tagName;assets=$assets}|ConvertTo-Json -Depth 5|Set-Content "$base\release.json" -Encoding ascii
@{ref="refs/tags/$tagName";object=@{sha=$env:GITHUB_SHA;type='commit'}}|ConvertTo-Json -Depth 4|Set-Content "$base\tag.json" -Encoding ascii
$portable="$env:LOCALAPPDATA\KryzzPortable"
$stable="$env:LOCALAPPDATA\KryzzStable"
if((Test-Path $portable) -or (Test-Path $stable)){throw 'Expected disposable runner'}
$legacy="$env:LOCALAPPDATA\KryzzEvolution\bin"
if(Test-Path "$env:LOCALAPPDATA\KryzzEvolution"){throw 'Legacy fixture already exists'}
$oldWork=Join-Path $env:RUNNER_TEMP 'old release'
New-Item -Type Directory -Path $oldWork|Out-Null
$zip="$oldWork\old.zip"
$out=[IO.File]::Create($zip)
try{
  foreach($i in 1..6){
    $part='part-{0:00}.bin' -f $i
    $url="https://raw.githubusercontent.com/kriddss3/kryzz-evolution/3f4c59c4640bf339adc96dc4eebda1cc8f8cecbd/downloads/v0.3.0-desktop.1/$part"
    Invoke-WebRequest -UseBasicParsing -MaximumRedirection 0 -Uri $url -OutFile "$oldWork\$part"
    $stream=[IO.File]::OpenRead("$oldWork\$part")
    try{$stream.CopyTo($out)}finally{$stream.Dispose()}
  }
}finally{$out.Dispose()}
if((Get-FileHash -LiteralPath $zip).Hash -ne '9ad51ac44990d8bea710fe60269284b0197b9659c4669f4f6d8debc9bd9da176'){throw 'Legacy archive mismatch'}
Expand-Archive -LiteralPath $zip -DestinationPath "$oldWork\extracted"
# Stage the original payload at the actual install path without starting its old installer.
Copy-Item -LiteralPath "$oldWork\extracted\KryzzEvolution" -Destination "$env:LOCALAPPDATA\KryzzEvolution" -Recurse
$markers=@("$legacy\kryzz.exe","$legacy\kryzz-desktop.exe","$legacy\kryzz-desktop.version")
foreach($folder in '.kryzz-native','.kryzz-evolution','.config\opencode','.local\share\opencode','Kryzz project'){
  $d=Join-Path $env:USERPROFILE $folder
  [IO.Directory]::CreateDirectory($d)|Out-Null
  $file=Join-Path $d 'preserve-fixture.txt'
  if(Test-Path $file){throw 'Unexpected fixture'}
  [IO.File]::WriteAllText($file,'no credentials')
  $markers+=$file
}
$hashes=@{}
foreach($f in $markers){$hashes[$f]=(Get-FileHash -LiteralPath $f).Hash}
$reg=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true)
$raw=$reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
$kind=if($reg.GetValueNames() -contains 'Path'){$reg.GetValueKind('Path')}else{[Microsoft.Win32.RegistryValueKind]::ExpandString}
$reg.SetValue('Path',"$legacy;$raw",$kind)
$env:Path="$legacy;$env:Path"
if((& cmd.exe /d /c 'kryzz --version') -ne '0.3.0'){throw 'Expected original v0.3 executable'}
# Run the immutable public v1.0 installer with real transport. Automate only the YES response.
function InstallProof {
  function Read-Host([string]$Prompt){
    if($Prompt -ceq 'Type YES to continue'){return 'YES'}
    throw "Unexpected portable question $Prompt"
  }
  $pin='ef2947cc1bd8f586d550831e6efda55377496e8d'
  $r=[Net.HttpWebRequest]::Create("https://raw.githubusercontent.com/kriddss3/kryzz-evolution/$pin/releases/windows-x64/proof/2/setup.ps1")
  $r.AllowAutoRedirect=$false
  $response=$r.GetResponse()
  try{
    if([int]$response.StatusCode -ne 200){throw 'Proof setup HTTP error'}
    $mem=New-Object IO.MemoryStream
    $response.GetResponseStream().CopyTo($mem)
    $b=$mem.ToArray()
  }finally{$response.Dispose()}
  if([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)).Replace('-','') -ne 'd8963ea52c6c03dcb7683a4dc5883cccf2de9beb343896c8ab5e8330f10641c1'){throw 'Unexpected 1.0 installer'}
  & ([scriptblock]::Create([Text.Encoding]::ASCII.GetString($b))) $pin
}
InstallProof
if((& cmd.exe /d /c 'kryzz --version') -ne 'kryzz v1.0.0'){throw '1.0 activation failed'}
$prior=[IO.File]::ReadAllText("$portable\active")
$env:Path="$legacy;"+(($env:Path.Split(';')|Where-Object {$_ -notin "$portable\bin",$legacy}) -join ';')
$reg.SetValue('Path',"$legacy;$raw",$kind)
$found=@(& where.exe kryzz)
if($found.Count -ne 1 -or $found[0] -ne "$legacy\kryzz.exe"){throw "Expected only 0.3 on PATH. $found"}
$src=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'bootstrap.ps1') -Raw
$fixture=@'
function Read-Host([string]$Prompt){
  if($Prompt -eq 'Type YES to proceed'){return 'YES'}
  throw "Unexpected prompt"
}
function Download([uri]$url,$file,[long]$limit){
  if($url.AbsoluteUri -eq $cliURL){RealDownload $url $file $limit;return}
  $fixtureFile="$env:GITHUB_WORKSPACE\candidate\$([IO.Path]::GetFileName($file))"
  if((Get-Item $fixtureFile).Length -gt $limit){throw 'Fixture size'}
  Copy-Item $fixtureFile $file
}
'@
$src=$src.Replace('function Download(','function RealDownload(').Replace('# Begin Windows transaction',$fixture)
[IO.File]::WriteAllText("$base\test-bootstrap.ps1",$src,[Text.Encoding]::ASCII)
python (Join-Path $PSScriptRoot 'test-command.py') $base $env:GITHUB_SHA
if($LASTEXITCODE){throw 'Failed to render CMD'}
function ExerciseStable {
  & cmd.exe /d /c "call ""$base\test-command.cmd"""
  if($LASTEXITCODE){throw 'Stable CMD failed'}
}
ExerciseStable
if($reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -cne "$stable\bin;$raw"){throw 'Initial PATH cleanup failed'}
$reg.SetValue('Path',"$legacy;$portable\bin;%LOCALAPPDATA%\KryzzPortable\bin\;$stable\bin;$raw",$kind)
$env:Path="$portable\bin;$legacy;$env:Path"
ExerciseStable
$registered=$reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
if($registered -cne "$stable\bin;$raw"){throw "Unexpected persistent migration $registered"}
$env:Path=[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::ExpandEnvironmentVariables($registered)
if(@(& where.exe kryzz)[0] -ne "$stable\bin\kryzz.exe"){throw 'Fresh CMD PATH failed'}
if((& cmd.exe /d /c 'kryzz --version') -ne "kryzz v$env:VERSION"){throw 'Fresh CLI failed'}
# The distributed executable must reach its embedded update handler and cancel without network.
$unchanged=[IO.File]::ReadAllText("$stable\active")
$cancel=(& cmd.exe /d /c 'echo Q|kryzz update' | Out-String)
if($LASTEXITCODE -or $cancel -notmatch 'Kryzz update cancelled' -or [IO.File]::ReadAllText("$stable\active") -ne $unchanged){throw "Update cancellation failed $cancel"}
# Exercise the same C# command against real signed candidate bytes. Only the test
# executable embeds the release metadata transport fixture and scripted answers.
$fixtureDir=Join-Path $stable 'ci-only'
New-Item -ItemType Directory $fixtureDir|Out-Null
$source=(Resolve-Path -LiteralPath "$env:GITHUB_WORKSPACE\kryzz-ci\Launch.cs").ProviderPath
$testHost=Join-Path $fixtureDir 'kryzz.exe'
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /optimize+ /platform:x64 /target:exe "/out:$testHost" "/resource:$base\test-bootstrap.ps1,Kryzz.Stable.ps1" $source
if($LASTEXITCODE){throw 'Update fixture compilation failed'}
$log=(& cmd.exe /d /c "echo.|""$testHost"" update" | Out-String)
if($LASTEXITCODE -or $log -notmatch 'verified at' -or [IO.File]::ReadAllText("$stable\active") -ne $unchanged){throw "Verified update replay failed $log"}
Write-Host 'Real kryzz update cancellation and local release fixture replay passed.'
if((& "$portable\bin\kryzz.exe" --version) -ne 'kryzz v1.0.0' -or [IO.File]::ReadAllText("$portable\active") -ne $prior){throw 'Original proof was modified'}
$active=[IO.File]::ReadAllText("$stable\active")
Push-Location $legacy
try{
  $diagnostic=(& cmd.exe /d /c "call ""$base\test-command.cmd"" 2>&1" | Out-String)
  if(!$LASTEXITCODE -or $diagnostic -notmatch 'Kryzz is masked'){throw "Expected explicit current directory rejection. $diagnostic"}
}finally{Pop-Location}
if($active -ne [IO.File]::ReadAllText("$stable\active") -or $reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -cne $registered){throw 'Shadow test changed activation'}
foreach($f in $markers){if((Get-FileHash -LiteralPath $f).Hash -ne $hashes[$f]){throw "Changed $f"}}
$reg.Dispose()
Write-Host 'Verified original 0.3 launcher, real v1.0 proof, stable activation twice, fresh CMD and working-folder rejection.'
exit 0
