param([string]$Gh,[string]$Sample,[string]$Bundle)
$ErrorActionPreference='Stop'
$src=Get-Content "$PSScriptRoot/bootstrap.ps1" -Raw
$null=[scriptblock]::Create($src)
$env:LOCALAPPDATA=[IO.Path]::GetTempPath()
. ([scriptblock]::Create($src.Substring(0,$src.IndexOf('# Begin Windows transaction'))))
function Rejected([scriptblock]$t){
  $caught=$false
  try{& $t|Out-Null}catch{$caught=$true}
  if(!$caught){throw "Expected rejection $t"}
}
function Fixture([string]$v){
  $assets=@(foreach($n in @($asset,"$asset.jsonl")){
    @{name=$n;state='uploaded';size=1;digest=('sha256:'+('a'*64));browser_download_url="https://github.com/$repo/releases/download/kryzz-v$v/$n"}
  })
  return @{tag_name="kryzz-v$v";draft=$false;prerelease=$false;immutable=$true;assets=$assets}
}
$work=Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
[IO.Directory]::CreateDirectory($work)|Out-Null
try{
  $p=SelectStable (Fixture '1.2.3')
  $q=SelectStable (Fixture '1.10.0')
  if($p.number -ne 100020003 -or $q.number -ne 100100000){throw 'version math'}
  UpgradeCheck $q $p.id $p.id
  UpgradeCheck $q $q.id $q.id
  Rejected {UpgradeCheck $p $q.id $q.id}
  Rejected {UpgradeCheck $p $p.id $q.id}
  $bad=Fixture '1.10.0'
  $bad.assets[0].digest='sha256:'+('b'*64)
  Rejected {UpgradeCheck (SelectStable $bad) $q.id $q.id}
  foreach($field in 'prerelease','draft','immutable'){
    $bad=Fixture '1.2.3'
    $bad[$field]=!$bad[$field]
    Rejected {SelectStable $bad}
  }
  $bad=Fixture '1.2.3'
  $bad.assets[0].browser_download_url='https://example.org/file'
  Rejected {SelectStable $bad}
  Rejected {SelectStable (Fixture '1.2.03')}
  Rejected {SelectStable (Fixture '1.2.3-beta')}
  $bad=Fixture '1.2.3'
  $bad.assets+=$bad.assets[0]
  Rejected {SelectStable $bad}
  Put "$work/active" $p.id "$work/previous"
  Put "$work/active" $q.id "$work/previous"
  if([IO.File]::ReadAllText("$work/previous") -ne $p.id){throw 'rollback backup'}
  Put "$work/active" $p.id "$work/replaced"
  if([IO.File]::ReadAllText("$work/active") -ne $p.id){throw 'rollback'}
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $z=[IO.Compression.ZipFile]::Open("$work/test.zip",'Create')
  try{
    foreach($n in 'KryzzLauncher.exe','opencode-cli.exe','opencode-cli.version','opencode-desktop.exe','opencode-desktop.dll','LICENSE-opencode','THIRD_PARTY_NOTICES.md','kryzz/2.6.7/kryzz-catalog/index.js'){
      $w=[IO.StreamWriter]::new($z.CreateEntry($n).Open())
      $w.Write('verification test data only')
      $w.Dispose()
    }
  }finally{$z.Dispose()}
  InspectZip "$work/test.zip" "$work/files" $true
  InspectZip "$work/test.zip" "$work/files" $false
  [IO.File]::AppendAllText("$work/files/opencode-cli.version",'tamper')
  Rejected {InspectZip "$work/test.zip" "$work/files" $false}
  $z=[IO.Compression.ZipFile]::Open("$work/unsafe.zip",'Create')
  try{$null=$z.CreateEntry('../escape')}finally{$z.Dispose()}
  Rejected {InspectZip "$work/unsafe.zip" "$work/unsafe" $true}
  if(Test-Path "$work/escape"){throw 'Extraction escaped'}
  Write-Host 'Release selection, downgrade, collision, content, path and rollback checks passed'
  if($Gh){
    Copy-Item "$PSScriptRoot/trusted.jsonl" $work
    $env:GH_PROMPT_DISABLED='1'
    $env:GH_NO_UPDATE_NOTIFIER='1'
    $env:GH_TOKEN=$null
    $env:GITHUB_TOKEN=$null
    $env:GH_CONFIG_DIR="$work/config"
    $commit='2f28d66fec4786d7e0fe6e549407932b73435b81'
    Rejected {Verify $Gh $Sample $Bundle $commit}
    # Exercise the same verifier against the official GitHub CLI public sample identity.
    $repo='cli/cli'
    $workflow='cli/cli/.github/workflows/deployment.yml'
    $ref='refs/heads/trunk'
    $fixtureCode=(Get-Command Verify).Definition.Replace('1515047429','212613049').Replace('181084927','59704711')
    . ([scriptblock]::Create("function SampleCheck { $fixtureCode }"))
    SampleCheck $Gh $Sample $Bundle $commit
    Rejected {SampleCheck $Gh "$work/test.zip" $Bundle $commit}
    Rejected {SampleCheck $Gh $Sample $Bundle ('0'*40)}
    Write-Host 'Public offline provenance passed and wrong repository, wrong bytes and wrong commit rejected'
  }
}finally{if(Test-Path $work){Remove-Item -LiteralPath $work -Recurse -Force}}
