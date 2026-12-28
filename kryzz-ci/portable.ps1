# This script only prepares a single pinned candidate, never a mutable channel.
$ErrorActionPreference='Stop'
function New-Portable([string]$Stage,[string]$Zip,[string]$Launcher,[string]$Version,[string]$Serial,[string]$Source,[string]$Out,[Security.Cryptography.RSA]$Key){
  if($Serial -cnotmatch '^[1-9][0-9]{0,11}$' -or $Version -cnotmatch '^\d+\.\d+\.\d+$' -or $Source -cnotmatch '^[0-9a-f]{40}$'){throw 'Invalid candidate identity'}
  $dir="$Out/releases/windows-x64/proof/$Serial"
  $chunks="$dir/parts/$Serial"
  New-Item -ItemType Directory -Path $chunks|Out-Null
  $files=@(foreach($f in Get-ChildItem -Recurse -File -Force -LiteralPath $Stage|Sort-Object FullName){
    $name=[IO.Path]::GetRelativePath($Stage,$f.FullName).Replace('\','/')
    if($name -cnotmatch '^[a-zA-Z0-9_./-]+$' -or $name.Contains('..') -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid path $name"}
    @{name=$name;sha=(Get-FileHash -LiteralPath $f.FullName).Hash.ToLowerInvariant()}
  })
  $stream=[IO.File]::OpenRead($Zip)
  try{
    $buf=New-Object byte[] 20971520
    $i=0
    $sums=@(while(($n=$stream.Read($buf,0,$buf.Length)) -gt 0){
      $o=[IO.File]::Create("$chunks/$i")
      try{$o.Write($buf,0,$n)}finally{$o.Dispose()}
      (Get-FileHash "$chunks/$i").Hash.ToLowerInvariant()
      $i++
    })
  }finally{$stream.Dispose()}
  if($sums.Count -notin (1..64)){throw 'Unexpected payload size'}
  $meta=@{version=$Version;serial=$Serial;commit=$Source;chunks=$sums;files=$files;sha=(Get-FileHash $Zip).Hash.ToLowerInvariant()}
  $bytes=[Text.Encoding]::ASCII.GetBytes(($meta|ConvertTo-Json -Depth 8 -Compress))
  $sig=$Key.SignData($bytes,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
  $envBytes=[Text.Encoding]::ASCII.GetBytes((@{payload=[Convert]::ToBase64String($bytes);signature=[Convert]::ToBase64String($sig)}|ConvertTo-Json -Compress))
  $template=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'setup.ps1.in'))
  $code=$template.Replace('@EXE@',[Convert]::ToBase64String([IO.File]::ReadAllBytes($Launcher))).Replace('@RSA@',[Convert]::ToBase64String($Key.ExportParameters($false).Modulus))
  # Sign the source revision and embed the signed manifest. Only the SHA-pinned
  # CMD launcher supplies the later immutable Git commit containing these parts.
  $code=$code.Replace('Fetch "$base/main/$prefix/stable.json" 1048576',("[Convert]::FromBase64String('"+[Convert]::ToBase64String($envBytes)+"')"))
  $code=$code.Replace('releases/windows-x64/v2',"releases/windows-x64/proof/$Serial").Replace('$base/$($p.commit)/$prefix/parts','$base/$Distribution/$prefix/parts').Replace('KryzzPair','KryzzPortable')
  $code=$code.Replace('Enter to check stable','Enter for this pinned build')
  $code=$code.Replace('$future="$bin;"+(($user -split '';''|Where-Object {$_ -and $_ -ne $bin}) -join '';'')','$future=(@($bin)+@($user -split '';''|Where-Object {$_ -ne $bin})) -join '';''')
  if($code.Contains('stable.json') -or !$code.Contains('$base/$Distribution/$prefix/parts') -or !$code.Contains('$rsa.VerifyData(') -or !$code.Contains('$future=(@(')){throw 'Template changed, review required'}
  $code="param([Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]"+'$Distribution)'+[Environment]::NewLine+$code
  $null=[scriptblock]::Create($code)
  [IO.File]::WriteAllText("$dir/setup.ps1",$code,[Text.Encoding]::ASCII)
  return "$dir/setup.ps1"
}
