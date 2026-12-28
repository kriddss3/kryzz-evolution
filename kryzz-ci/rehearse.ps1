param([string]$File)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Hosted runner only'}
function Read-Host([string]$Prompt){
  if($Prompt.StartsWith('Type R ')){return $env:PROOF_CHOICE}
  if($Prompt -eq 'Type YES to continue'){return 'YES'}
  throw "Unexpected question $Prompt"
}
$src=[IO.File]::ReadAllText($File)
$fixture=@'
function Fetch($url,$limit){
  $prefix="https://raw.githubusercontent.com/kriddss3/kryzz-evolution/$env:GITHUB_SHA/releases/windows-x64/proof/"
  if(!$url.StartsWith($prefix)){throw "Unexpected URL $url"}
  $rest=$url.Substring($prefix.Length)
  if($rest -notmatch '^([0-9]+)/parts/\1/([0-9]+)$'){throw "Invalid part $rest"}
  $part=[IO.File]::ReadAllBytes("$env:PROOF_PARTS\parts\$($Matches[1])\$($Matches[2])")
  if($part.Length -gt $limit){throw 'Oversize'}
  return ,$part
}
'@
$i=$src.IndexOf('function Fetch(')
$j=$src.IndexOf('function Decode(')
if($i -lt 1 -or $j -le $i){throw 'Unexpected transport'}
& ([scriptblock]::Create($src.Substring(0,$i)+$fixture+[Environment]::NewLine+$src.Substring($j))) $env:GITHUB_SHA
