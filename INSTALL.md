# Install Kryzz Evolution

## Windows x64 preview (0.3.0-desktop.1)

This is the **unsigned cross-compiled preview** of the CLI and native Rust desktop app. It includes its own Python runtime for the v0.3 CLI; the fully Rust core and updated skills are source previews under development. Windows installation has not yet been tested on a real Windows device. No administrator access, global Python installation, or provider subscription is required to install. Actual model use may require a separate account and API key.

Open Windows **Command Prompt (CMD)** and paste this **single line**. It downloads six immutable GitHub-hosted chunks, assembles the ZIP, verifies the entire release SHA-256 before extraction and execution, and runs the per-user installer. It cleans up only its own newly created temporary folder. It will stop if the download or checksum fails.

```cmd
powershell.exe -NoLogo -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';$d=Join-Path $env:TEMP ('Kryzz-'+[guid]::NewGuid().ToString('N'));$null=New-Item -ItemType Directory -Path $d;try{$z=Join-Path $d 'payload.zip';$s=[IO.File]::Create($z);try{foreach($i in 1..6){$n=('part-{0:00}.bin' -f $i);$p=Join-Path $d $n;Write-Host ('Downloading '+$i+'/6');Invoke-WebRequest -UseBasicParsing -Uri ('https://raw.githubusercontent.com/kriddss3/kryzz-evolution/3f4c59c4640bf339adc96dc4eebda1cc8f8cecbd/downloads/v0.3.0-desktop.1/'+$n) -OutFile $p;$f=[IO.File]::OpenRead($p);try{$f.CopyTo($s)}finally{$f.Dispose()}}}finally{$s.Dispose()};if((Get-FileHash -Algorithm SHA256 -LiteralPath $z).Hash -ne '9ad51ac44990d8bea710fe60269284b0197b9659c4669f4f6d8debc9bd9da176'){throw 'Kryzz SHA256 mismatch'};Expand-Archive -LiteralPath $z -DestinationPath $d;& (Join-Path $d 'kryzz-setup.exe') install;if($LASTEXITCODE -ne 0){throw 'Kryzz setup failed'}}finally{Remove-Item -LiteralPath $d -Recurse -Force}"
```

Open a **new CMD window** when the installer finishes, then run:

```cmd
where kryzz
kryzz --version
kryzz desktop --check
kryzz
kryzz desktop
````

The installer adds `%LOCALAPPDATA%\KryzzEvolution\bin` to your user PATH. If a new terminal does not see it, sign out and back in. Close Kryzz before updating or uninstalling. See [Windows packaging and uninstall](desktop/windows/README.md). Do not bypass Windows security warnings; inspect the preview if you are unsure.

[Download manifest and exact hashes](https://github.com/kriddss3/kryzz-evolution/blob/3f4c59c4640bf339adc96dc4eebda1cc8f8cecbd/downloads/v0.3.0-desktop.1/manifest.json). The payload is hosted on a dedicated download branch, not a GitHub Release. The source in `main` is newer than this preview; see [the Rust core preview](rust-core/README.md) and [the desktop source](desktop/README.md).
