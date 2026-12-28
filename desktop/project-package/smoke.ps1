#requires -Version 5.1
# Run from reviewed source. A digest from the staged directory itself is insufficient.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9_-]+$')][string]$Tag,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{64}$')][string]$ManifestSha256,
    [switch]$Launch
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitOperatingSystem) {
    throw 'Use a private Windows x64 test account.'
}
$local = [Environment]::GetFolderPath('LocalApplicationData')
if ($local -notmatch '^[A-Za-z]:\\') { throw 'Choose a local profile.' }
$root = Join-Path $local "KryzzProjectTest-$Tag"
$state = Join-Path $local ("KryzzProjectState-" + [Guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $state) { throw 'Expected an unused test home.' }
$version = '0.4.0-rust.5'
$pin = '456f046337ad9d36df04048049025fd58acd254bea00c135f1ca56eaec350cb9'

function Assert-PlainPath([string]$Path) {
    if ([IO.File]::GetAttributes($Path) -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Refusing links and reparse points.'
    }
}
for ($dir = [IO.DirectoryInfo]::new($root); $null -ne $dir; $dir = $dir.Parent) {
    Assert-PlainPath $dir.FullName
}
$inventory = Join-Path $root 'MANIFEST.sha256'
Assert-PlainPath $inventory
if ((Get-FileHash -LiteralPath $inventory -Algorithm SHA256).Hash -ne $ManifestSha256) {
    throw 'Inventory differs from the independent staging record.'
}
$expected = @{}
foreach ($line in [IO.File]::ReadAllLines($inventory)) {
    if (-not ($line -cmatch '^([a-f0-9]{64})  ([A-Za-z0-9._/-]+)$')) { throw 'Invalid inventory.' }
    $expected[$Matches[2]] = $Matches[1]
}
function Test-PairTree([string]$Folder, [string]$Prefix) {
    foreach ($item in Get-ChildItem -Force -LiteralPath $Folder) {
        Assert-PlainPath $item.FullName
        $name = $Prefix + $item.Name
        if ($item.PSIsContainer) {
            if ($name -cnotin 'bin','desktop','skills','core','core/notices') { throw 'Unexpected directory.' }
            Test-PairTree $item.FullName ($name + '/')
        } elseif ($name -cne 'MANIFEST.sha256') {
            if (-not $expected.ContainsKey($name) -or
                (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash -ne $expected[$name]) {
                throw "Unreviewed file or changed bytes in $name"
            }
            $expected.Remove($name)
        }
    }
}
if ($expected['bin/kryzz.exe'] -cne $pin -or
    -not $expected.ContainsKey('bin/kryzz-desktop.exe') -or
    -not $expected.ContainsKey('bin/kryzz-desktop.pair.json')) { throw 'Missing .5 Windows pair.' }
Test-PairTree $root ''
if ($expected.Count -ne 0) { throw 'One or more staged files are missing.' }

$cli = Join-Path $root 'bin\kryzz.exe'
function Invoke-PairCheck([string[]]$Parts) {
    $response = & $cli --home $state -p pair-smoke --json @Parts
    if ($LASTEXITCODE -ne 0) { throw "CLI blocked the test (exit $LASTEXITCODE)." }
    return ($response -join "`n" | ConvertFrom-Json)
}
$c = Invoke-PairCheck @('capabilities')
if ($c.schema -cne 'kryzz.capabilities/v1' -or $c.cli_version -cne $version -or
    $c.platform.os -cne 'windows' -or $c.platform.arch -cne 'x86_64' -or
    $c.contracts.desktop_pair -cne 'kryzz.desktop-pair/v1' -or
    !$c.features.manual_handoff -or !$c.features.desktop_launch -or $c.limits.calls -ne 2 -or
    !$c.features.codex_interactive -or $c.features.codex_automated -ne $false -or
    $c.codex.schema -cne 'kryzz.codex/v1' -or $c.codex.api_key_fallback -ne $false -or
    !$c.codex.approval_required -or $c.codex.quota_verified -ne $false -or
    !$c.features.direct_api -or !$c.live_coding -or !$c.features.opencode_handoff -or
    $c.direct.schema -cne 'kryzz.direct/v1' -or $c.direct.live_tested -or
    ($c.direct.services.provider -join ',') -cne 'openrouter,deepseek,openai' -or
    !$c.direct.approval_required -or $c.direct.tools -or $c.automatic_fallback -or $c.companion.platform_supported -or
    $c.companion.live -or $c.features.native_live -or $c.features.parallel_live) {
    throw 'Unexpected capabilities.'
}
$catalog = Invoke-PairCheck @('providers', '--role', 'build')
$route = @($catalog.providers | Where-Object { $_.id -ceq 'codex' })
if ($route.Count -ne 1 -or $route[0].project_build -cne 'codex_interactive' -or
    $null -ne $route[0].variable -or $null -ne $route[0].base_url) { throw 'Unexpected Codex route.' }
$s = Invoke-PairCheck @('storage')
if ($s.schema -cne 'kryzz.storage/v1' -or $s.native_home -cne 'custom' -or
    !$s.manual_projects -or $s.sqlite_migration -or !$s.live_coding) { throw 'Unexpected storage.' }
$p = Invoke-PairCheck @('project', 'status')
if ($p.schema -cne 'kryzz.project/v1' -or $p.project -cne 'pair-smoke' -or
    $p.state -cne 'closed') { throw 'Expected a fresh selection.' }
$d = Invoke-PairCheck @('desktop', '--check')
if ($d.state -cne 'installed' -or $d.location -cne 'sibling' -or !$d.launchable -or
    $d.cli_version -cne $version -or $d.desktop_version -cne $version -or
    (Test-Path -LiteralPath $state)) { throw 'Unexpected desktop check or test state write.' }
Write-Output 'Verified .5 sibling pair and provider metadata. No account, GUI initialization or grading tested.'
if ($Launch) {
    $started = Invoke-PairCheck @('desktop')
    if ($started.state -cne 'launched' -or $started.pid -le 0) { throw 'Launch failed.' }
    Write-Output "CLI spawned PID $($started.pid). Check the GUI manually. Private test home $state"
}
