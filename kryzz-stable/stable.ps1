# Immutable bootstrap for the dedicated stable Windows x64 channel.
$ErrorActionPreference='Stop'
$repo='kriddss3/kryzz-evolution'
$api="https://api.github.com/repos/$repo"
$asset='Kryzz-windows-x64.zip'
$root=Join-Path $env:LOCALAPPDATA 'KryzzStable'
$bin="$root\bin"
$launcher="$bin\kryzz.exe"
$active="$root\active"
$previous="$root\previous"
$work="$root\work-$([guid]::NewGuid())"
$ghHash='0f91a3524706cd8dd4842ba269d972952683e5380dbf73c86330195e7a6e8cab'
$ghZip='fbf16c540c4c167fd0b55da15e52cd62ee47a36bdb54e3092583699eff301ef7'
$cliURL='https://github.com/cli/cli/releases/download/v2.108.0/gh_2.108.0_windows_amd64.zip'
$workflow="$repo/.github/workflows/kryzz-proof.yml"
$ref='refs/heads/ci/kryzz-windows'
function HashFile($file){(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()}
function RejectLink($f){
  if((Test-Path -LiteralPath $f) -and ((Get-Item -Force -LiteralPath $f).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Refusing link $f"}
}
function Download([uri]$url,$file,[long]$limit){
  for($hop=0;$hop -lt 2;$hop++){
    if($url.Scheme -ne 'https' -or $url.Port -ne 443 -or $url.UserInfo -or $url.Host -notin @('api.github.com','github.com','release-assets.githubusercontent.com')){throw 'Unexpected download origin'}
    $r=[Net.HttpWebRequest]::Create($url)
    $r.UserAgent='KryzzStable/1'
    $r.AllowAutoRedirect=$false
    $r.Timeout=90000
    $s=$r.GetResponse()
    try{
      if([int]$s.StatusCode -in 301,302,303,307,308){
        $url=[uri]$s.Headers['Location']
        if($url.Host -ne 'release-assets.githubusercontent.com'){throw 'Unexpected redirect'}
        continue
      }
      if([int]$s.StatusCode -ne 200 -or $s.ContentLength -gt $limit){throw 'HTTP failure or oversized input'}
      $reader=$s.GetResponseStream()
      $buf=New-Object byte[] 131072
      $out=[IO.File]::Open($file,'CreateNew','Write','None')
      try{
        while(($n=$reader.Read($buf,0,$buf.Length)) -gt 0){
          if($out.Length+$n -gt $limit){throw 'Size limit exceeded'}
          $out.Write($buf,0,$n)
        }
      }finally{$out.Dispose()}
      return
    }finally{$s.Dispose()}
  }
  throw 'Too many redirects'
}
function VersionNumber([string]$v){
  if($v -cnotmatch '^(0|[1-9][0-9]{0,3})\.(0|[1-9][0-9]{0,3})\.(0|[1-9][0-9]{0,3})$'){throw 'Invalid stable version'}
  return ([long]$Matches[1]*100000000+[long]$Matches[2]*10000+[long]$Matches[3])
}
function SelectStable($release){
  if($release.immutable -isnot [bool] -or !$release.immutable -or $release.draft -ne $false -or $release.prerelease -ne $false -or $release.tag_name -cnotmatch '^kryzz-v([0-9.]+)$'){throw 'Latest release must be a published immutable Kryzz stable tag'}
  $v=$Matches[1]
  $num=VersionNumber $v
  if(!$num){throw 'Version zero'}
  $downloads=@{}
  foreach($name in @($asset,"$asset.jsonl")){
    $entry=@($release.assets|Where-Object {$_.name -ceq $name})
    if($entry.Count -ne 1){throw "Expected exactly one $name"}
    $item=$entry[0]
    $expected="https://github.com/$repo/releases/download/kryzz-v$v/$name"
    $cap=if($name -eq $asset){1073741824}else{4194304}
    if($item.state -ne 'uploaded' -or $item.browser_download_url -cne $expected -or $item.digest -cnotmatch '^sha256:[a-f0-9]{64}$' -or [long]$item.size -lt 1 -or [long]$item.size -gt $cap){throw 'Invalid asset metadata'}
    $downloads[$name]=@{url=$expected;sha=$item.digest.Substring(7);size=[long]$item.size}
  }
  return @{version=$v;number=$num;parts=$downloads;id="$num-$($downloads[$asset].sha)"}
}
function ValidId([string]$id){if($id -cnotmatch '^[1-9][0-9]{0,11}-[a-f0-9]{64}$'){throw 'Invalid activation record'}}
function UpgradeCheck($item,$old,$floor){
  ValidId $item.id
  foreach($v in @($old,$floor)){
    if(!$v){continue}
    ValidId $v
    if($v -ne $item.id -and [long]$item.number -le [long]$v.Split('-')[0]){throw 'Refusing replay or conflicting version'}
  }
}
function Put($file,$value,$backup){
  $tmp="$work\$([guid]::NewGuid())"
  [IO.File]::WriteAllText($tmp,$value,[Text.Encoding]::ASCII)
  if([IO.File]::Exists($file)){[IO.File]::Replace($tmp,$file,$backup)}else{[IO.File]::Move($tmp,$file)}
}
function Verify($gh,$zip,$bundle,$commit){
  if($commit -cnotmatch '^[a-f0-9]{40}$'){throw 'Invalid tag commit'}
  $json=& $gh attestation verify $zip --repo $repo --bundle $bundle --custom-trusted-root "$work/trusted.jsonl" --deny-self-hosted-runners --source-ref $ref --source-digest $commit --signer-workflow $workflow --format json
  if($LASTEXITCODE){throw 'Build provenance verification failed'}
  $reports=@(($json|Out-String|ConvertFrom-Json))
  if($reports.Count -ne 1){throw 'Expected one attestation'}
  $cert=$reports[0].verificationResult.signature.certificate
  if($cert.sourceRepositoryIdentifier -ne '1515047429' -or $cert.sourceRepositoryOwnerIdentifier -ne '181084927' -or $cert.runnerEnvironment -ne 'github-hosted' -or $cert.subjectAlternativeName -cne "https://github.com/$workflow@$ref"){throw 'Unexpected repository or builder identity'}
}
function InspectZip($zip,$dest,[bool]$create){
  $arc=[IO.Compression.ZipFile]::OpenRead($zip)
  $seen=@{}
  $total=0L
  try{
    foreach($entry in $arc.Entries){
      $n=$entry.FullName.Replace('\','/')
      if($n.EndsWith('/') -and !$entry.Length){continue}
      $total+=$entry.Length
      if($total -gt 2147483648 -or $seen.Count -ge 8000 -or $seen.ContainsKey($n) -or $n -cnotmatch '^[A-Za-z0-9_./-]+$'){throw 'Unsafe archive'}
      $seen[$n]=$true
      foreach($part in $n.Split('/')){
        if(!$part -or $part.EndsWith('.') -or $part -match '^(CON|AUX|PRN|NUL|COM[1-9]|LPT[1-9])(\.|$)'){throw 'Unsafe path'}
      }
      $path=Join-Path $dest $n
      if($create){
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))|Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$path,$false)
      }
      $inputStream=$entry.Open()
      $algo=[Security.Cryptography.SHA256]::Create()
      try{$h=[BitConverter]::ToString($algo.ComputeHash($inputStream)).Replace('-','')}finally{$inputStream.Dispose();$algo.Dispose()}
      if((HashFile $path) -ne $h){throw "Local file mismatch $n"}
    }
  }finally{$arc.Dispose()}
  foreach($n in 'KryzzLauncher.exe','opencode-cli.exe','opencode-cli.version','opencode-desktop.exe','opencode-desktop.dll','LICENSE-opencode','THIRD_PARTY_NOTICES.md'){
    if(!$seen.ContainsKey($n)){throw "Missing $n"}
  }
  if(@(Get-ChildItem -LiteralPath $dest -Force -Recurse -File).Count -ne $seen.Count){throw 'Unexpected files in version folder'}
}
function Smoke($v){
  $found=@(& "$env:SystemRoot\System32\where.exe" kryzz)
  if(!$found -or $found[0] -ne $launcher){throw "CMD command shadowed by $($found[0])"}
  $cli=(& "$env:SystemRoot\System32\cmd.exe" /d /c 'kryzz --version'|Out-String).Trim()
  if($LASTEXITCODE -or $cli -ne "kryzz v$v"){throw "CLI mismatch $cli"}
  $gui=(& "$env:SystemRoot\System32\cmd.exe" /d /c 'kryzz desktop --version'|Out-String).Trim()
  if($LASTEXITCODE -or $gui -ne "opencode-rune $v (stable)"){throw "Desktop mismatch $gui"}
  Write-Host "$cli and $gui verified. Use kryzz desktop to launch."
}
# Begin Windows transaction
if([Environment]::OSVersion.Platform -ne 'Win32NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64'){throw 'Requires 64-bit Windows CMD'}
if(@(& "$env:SystemRoot\System32\doskey.exe" /macros:cmd.exe) -match '^kryzz='){throw 'A DOSKEY macro masks kryzz'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
foreach($p in @($root,$active,$previous,$bin,$launcher,"$root\versions","$root\cache","$root\high","$root\lock","$root\launcher.sha")){RejectLink $p}
[IO.Directory]::CreateDirectory($root)|Out-Null
$lock=[IO.File]::Open("$root\lock",'OpenOrCreate','ReadWrite','None')
try{
  foreach($p in @($work,$bin,"$root\versions","$root\cache")){[IO.Directory]::CreateDirectory($p)|Out-Null}
  $env:GH_NO_UPDATE_NOTIFIER='1'
  $env:GH_PROMPT_DISABLED='1'
  $env:GH_CONFIG_DIR="$work\ghconfig"
  $env:GH_TOKEN=$null
  $env:GITHUB_TOKEN=$null
  $env:GH_HOST='github.com'
  $env:OPENCODE_DISABLE_AUTOUPDATE='1'
  $env:OPENCODE_DISABLE_MODELS_FETCH='1'
  $old=if(Test-Path $active){[IO.File]::ReadAllText($active)}
  if($old){ValidId $old}
  $floor=if(Test-Path "$root\high"){[IO.File]::ReadAllText("$root\high")}
  $rollback=(Test-Path $previous) -and (Read-Host 'R for rollback or Enter for latest stable') -ceq 'R'
  if($rollback){
    $id=[IO.File]::ReadAllText($previous)
    ValidId $id
    RejectLink "$root\cache\$id"
    $cache="$root\cache\$id"
    $item=SelectStable (Get-Content "$cache\release.json" -Raw|ConvertFrom-Json)
    if($id -ne $item.id){throw 'Rollback history changed'}
  }else{
    Download "$api/releases/latest" "$work/release.json" 4194304
    $item=SelectStable (Get-Content "$work/release.json" -Raw|ConvertFrom-Json)
    $id=$item.id
    UpgradeCheck $item $old $floor
    $cache="$root\cache\$id"
    RejectLink $cache
  }
  Write-Host "Current $old. Selected Kryzz $($item.version) for $root. User PATH will prefer $bin."
  Write-Host "Fetches a pinned GitHub CLI verifier and the verified package from GitHub when uncached. Windows binaries are not Authenticode signed."
  if((Read-Host 'Type YES to proceed') -cne 'YES'){throw 'Cancelled'}
  $gh="$root\cache\gh-$ghHash.exe"
  RejectLink $gh
  if(!(Test-Path $gh)){
    Download $cliURL "$work\gh.zip" 67108864
    if((HashFile "$work\gh.zip") -ne $ghZip){throw 'Verifier archive mismatch'}
    $arc=[IO.Compression.ZipFile]::OpenRead("$work\gh.zip")
    try{[IO.Compression.ZipFileExtensions]::ExtractToFile($arc.GetEntry('bin/gh.exe'),"$work\gh.exe",$false)}finally{$arc.Dispose()}
    [IO.File]::Move("$work\gh.exe",$gh)
  }
  if((HashFile $gh) -ne $ghHash){throw 'Verifier mismatch'}
  [IO.File]::WriteAllBytes("$work\trusted.jsonl",[Convert]::FromBase64String('@ROOTS@'))
  if(!(Test-Path $cache)){
    if($rollback){throw 'Missing cached release'}
    $cache="$work\cache"
    [IO.Directory]::CreateDirectory($cache)|Out-Null
    Copy-Item "$work/release.json" $cache
    Download "$api/git/ref/tags/kryzz-v$($item.version)" "$cache/tag.json" 65536
    foreach($n in @($asset,"$asset.jsonl")){Download $item.parts[$n].url "$cache\$n" $item.parts[$n].size}
  }
  $tag=Get-Content "$cache/tag.json" -Raw|ConvertFrom-Json
  if($tag.object.type -ne 'commit' -or $tag.ref -cne "refs/tags/kryzz-v$($item.version)"){throw 'Expected matching lightweight tag'}
  foreach($n in @($asset,"$asset.jsonl")){
    RejectLink "$cache\$n"
    if((HashFile "$cache\$n") -ne $item.parts[$n].sha){throw "Digest mismatch $n"}
  }
  Verify $gh "$cache\$asset" "$cache\$asset.jsonl" $tag.object.sha
  $dir="$root\versions\$id"
  RejectLink $dir
  if(Test-Path $dir){
    foreach($e in Get-ChildItem -LiteralPath $dir -Force -Recurse){RejectLink $e.FullName}
    InspectZip "$cache\$asset" $dir $false
  }else{
    InspectZip "$cache\$asset" "$work\stage" $true
    [IO.Directory]::Move("$work\stage",$dir)
  }
  if([IO.File]::ReadAllText("$dir\opencode-cli.version").Trim() -cne $item.version){throw 'Version mismatch'}
  if($cache -eq "$work\cache"){[IO.Directory]::Move($cache,"$root\cache\$id")}
  if(!(Test-Path $launcher)){
    if($old){throw 'Previous launcher missing'}
    [IO.File]::Copy("$dir\KryzzLauncher.exe",$launcher,$false)
    Put "$root\launcher.sha" (HashFile "$dir\KryzzLauncher.exe") "$work\prior-hash"
  }
  if((HashFile $launcher) -ne [IO.File]::ReadAllText("$root\launcher.sha")){throw 'Launcher changed'}
  $reg=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true)
  $user=$reg.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
  $kind=if($reg.GetValueNames() -contains 'Path'){$reg.GetValueKind('Path')}else{[Microsoft.Win32.RegistryValueKind]::ExpandString}
  $future=(@($bin)+@($user -split ';'|Where-Object {$_ -ne $bin})) -join ';'
  $session=$env:Path
  $env:Path=[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::ExpandEnvironmentVariables($future)
  $first=@(& "$env:SystemRoot\System32\where.exe" kryzz)[0]
  $env:Path="$bin;$session"
  if($first -ne $launcher){throw "Machine PATH or working folder masks Kryzz at $first"}
  $changed=$old -ne $id
  if($changed){Put $active $id $previous}
  try{
    Smoke $item.version
    if(!$rollback){Put "$root\high" $id "$work\prior-high"}
    if($user -ne $future){$reg.SetValue('Path',$future,$kind)}
  }catch{
    if($changed){
      if($old){Put $active $old "$work\failed"}else{[IO.File]::Delete($active)}
    }
    throw
  }
}finally{
  $lock.Dispose()
  if(Test-Path -LiteralPath $work){Remove-Item -LiteralPath $work -Recurse -Force}
}
