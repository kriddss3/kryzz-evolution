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
$src=Get-Content "$PSScriptRoot\bootstrap.ps1" -Raw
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
if(Test-Path "$env:LOCALAPPDATA\KryzzStable"){throw 'Clean runner expected'}
$code=[scriptblock]::Create($src)
& $code
& $code
& cmd.exe /d /c 'where kryzz && kryzz --version && kryzz desktop --version'
if($LASTEXITCODE){throw 'Stable smoke failed'}
