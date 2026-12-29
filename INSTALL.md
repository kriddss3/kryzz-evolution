# Install Kryzz Evolution

## Stable Windows x64 (CLI + desktop)

Use [the latest stable release](https://github.com/kriddss3/kryzz-evolution/releases/latest), currently **1.2.0**. Both interfaces are installed together. No separate Python or Rust setup is required for the packaged binaries.

Save your work and close existing Kryzz sessions and desktop windows. Open ordinary Windows **Command Prompt (CMD)**, not PowerShell, and paste this entire single line:

```cmd
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NoLogo -Command "$ErrorActionPreference='Stop';$r=[Net.HttpWebRequest]::Create('https://raw.githubusercontent.com/kriddss3/kryzz-evolution/c29c2648a8e8f28cfb7294d671da9c9bd49a5819/kryzz-stable/bootstrap.ps1');$r.AllowAutoRedirect=$false;$s=$r.GetResponse();if([int]$s.StatusCode -ne 200 -or $s.ContentLength -gt 262144){throw 'Invalid response'};$m=New-Object IO.MemoryStream;$s.GetResponseStream().CopyTo($m);$s.Dispose();$b=$m.ToArray();if([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)).Replace('-','') -ne 'b800efd30717c4d5acb35fb84226783dcff75010a2c9d04a4fc2f8d338ceab2e'){throw 'Invalid installer digest'};& ([scriptblock]::Create([Text.Encoding]::ASCII.GetString($b)))" && for /f "delims=" %K in ('%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -Command "$bin=$env:LOCALAPPDATA+'\KryzzStable\bin';$old=$env:LOCALAPPDATA+'\KryzzPortable\bin';$drop=(Test-Path -LiteralPath ($old+'\kryzz.exe')) -and (Get-FileHash -LiteralPath ($old+'\kryzz.exe')).Hash -eq 'ea281ebcf0fd3948113080625d7078f9d4fc951ccfeafe83ac2e79b21d268f55' -and (Test-Path -LiteralPath ($old+'\..\active')) -and [IO.File]::ReadAllText($old+'\..\active') -ceq '2-a20c42f1796ebf3fc5e433a5c11060a676db2416e1f8499e5d99755bd6ccd7c4';$legacy=$env:LOCALAPPDATA+'\KryzzEvolution\bin';$retire=(Test-Path -LiteralPath ($legacy+'\kryzz.exe')) -and (Get-FileHash -LiteralPath ($legacy+'\kryzz.exe')).Hash -eq '768ebdf9b129517d27c07cf8bb73e6b6fb1f21fd2dd18faf620b200d842cf74e';$p=foreach($e in $env:Path.Split(';')){if($e.TrimEnd('\') -ne $bin -and (-not $drop -or $e.TrimEnd('\') -ne $old) -and (-not $retire -or $e.TrimEnd('\') -ne $legacy)){$e}};(@($bin)+@($p)) -join ';'"') do @set "PATH=%K"
```

Enter uppercase `YES` when asked. The pinned bootstrap checks the release's immutability, asset hashes and GitHub build provenance before installation. It preserves existing installations and offers shared-profile migration. The Windows binaries are not Authenticode-signed; do not bypass security warnings. The package is approximately 215 MB and the installer may appear idle while it downloads and verifies it.

When the installer finishes, open a fresh CMD and run:

```cmd
where kryzz
kryzz --version
kryzz desktop
```

The stable launcher should resolve to `%LOCALAPPDATA%\KryzzStable\bin\kryzz.exe`. If Windows still resolves a previous installation despite the user PATH showing KryzzStable, save your work, sign out and back in, or restart Windows to refresh the inherited PATH. No deletion of your existing project, settings or profile directories is needed.

For later stable releases, close Kryzz and run:

```cmd
kryzz update
```

You can reuse the same pinned one-line installer. It selects the latest verified stable release.

## Quick start for 1.2

- Run `kryzz` for the terminal and `kryzz desktop` for the desktop.
- In the CLI, select Build, Plan or Swarm via the mode menu (`Ctrl+X`, then `A`). Configure the roles and models and review the task before starting.
- In a project, use `/learning` to enable local test preferences and `/workflows` to enable workflow learning. In `/learning-tree`, press `A` once workflow learning is enabled to opt into automatic approval of independently validated workflows.
- In 1.2, learned lessons are folder-local, and the desktop slash menu does not yet expose all Kryzz CLI commands. These limitations do not require reinstalling.
- Model use requires a supported provider/account; the package itself does not supply subscriptions or credentials.

The older 0.3 preview installer is no longer the recommended installation path. Its original instructions remain in this file's Git history for reference. Source development prototypes on the default branch are separate from the [verified stable release source](https://github.com/kriddss3/kryzz-evolution/tree/kryzz-v1.2.0).
