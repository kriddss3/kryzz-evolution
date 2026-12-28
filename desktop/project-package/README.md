# Private .5 project pair

Private x86-64 owner and integration testing only. The supplied Windows CLI is an unsigned
cross-build check. This workflow stages a fresh private test pair.
It also supports separate installer input for independent review. Keep the tests private. Do not replace an installation,
edit PATH, migrate SQLite or copy existing state. Use no credentials during these checks. Manual projects use no service calls.
Direct API requests require explicit authorization. Provider connections have
only been exercised against local scripted HTTPS. Live OpenCode automation,
automatic fallback and paid search remain unavailable.

## Create and compare the stage

Use a trusted copy of this source tree and the extracted matching CLI artifact.
Run the maintainer tool with Python 3.11+ from this directory. It uses only
the standard library. Neither Rust executable depends on Python.

Obtain the final desktop SHA-256 from an independently reviewed build record
after signing, if applicable. Confirm the source, target, dependencies and
version there. Never derive trust from a candidate folder. A matching digest
and version string alone cannot authenticate the publisher or establish
compatibility.

On Linux set `CORE_WINDOWS` to the extracted Windows build-check directory,
`GUI_WINDOWS` to the reviewed release `kryzz-desktop.exe`, and
`GUI_WINDOWS_SHA256` to the reviewed lowercase digest. Use a protected
parent outside the checkout. Use a fresh private subdirectory of a trusted
system temporary directory when the home path is mounted with unknown owners.
For example, in Bash

```bash
set -eu
private=$(mktemp -d /tmp/kryzz-pair-XXXXXXXX)
win=(windows --core "$CORE_WINDOWS" --desktop "$GUI_WINDOWS"
     --desktop-sha256 "$GUI_WINDOWS_SHA256" --out "$private/KryzzProjectTest-win02")
python3 -B stage.py "${win[@]}"
python3 -B stage.py "${win[@]}" --verify
```

The tool checks both input CLI pins (executable and original inventory),
the GUI digest and x64 format, and desktop Cargo version `0.4.0-rust.5`.
It writes real copies of both executables plus the exact five-field
`bin/kryzz-desktop.pair.json` for `kryzz.desktop-pair/v1`. The private portable pair has its own inventory.
Only the two programs and the pairing file belong in `bin`.
The core notices, Windows build warning, desktop notices and project licenses
are preserved separately. The existing desktop notices mention prior tooling.
They do not imply that a Python runtime, installer or separate skill executable
is bundled. Reconcile dependency notices before any distribution review.

Keep the printed SHA-256 of `MANIFEST.sha256` in the private review record.
Compare the pair, both hashes and inventory against that record. Verification
rebuilds the expected bytes from the reviewed inputs and rejects extra files,
changed bytes or linked staged files. A failed or incomplete stage is unusable.
Choose a fresh directory for every attempt.

## Windows owner smoke ZIP

This optional **private owner test** keeps the installed v0.3 binaries, user PATH and both normal state locations intact. Do not publish it as an update. See [READ-ME-FIRST.txt](READ-ME-FIRST.txt) for local diagnostics, profile isolation, interactive Codex use and removal. Use a second, independent channel for the verified digest and command. Do not trust commands inside downloads. No command is bundled in the ZIP.

Prepare the ZIP in a fresh private directory with the reviewed inputs above. The tool verifies executable pins, the complete core inventory, the GUI subsystem, license texts and exact sibling pair. It emits a separate single-line CMD instruction and the complete ZIP SHA-256. The ZIP has only two executables. The owner does not need Python or Rust.

```bash
python3 -B portable.py --core "$CORE_WINDOWS" --desktop "$GUI_WINDOWS" \
  --desktop-sha256 "$GUI_WINDOWS_SHA256" --out "$private/owner"
python3 -B test_portable.py --package "$private/owner" \
  --expected "$REVIEWED_ZIP_SHA256" --pwsh "$POWERSHELL_7_ON_LINUX"
```

The owner opens CMD in the directory containing `Kryzz-Codex-rust5-x64.zip` and pastes the verified line from `Owner-test-CMD.txt`. It opens the archive for reading, verifies the expected SHA-256, extracts from the same stream into a fresh `%LOCALAPPDATA%\KryzzOwnerTest-<guid>` folder and runs `desktop --check`. It starts the app only with the expected sibling pair and matching version. It uses a test-only `.kryzz-native` beneath that new folder. Record the printed directory for reopening. The command does not download, run an installer, disable policy, select a provider or call an account. Windows binary signing and native testing are outstanding.

`test_portable.py` validates the archive, parses both PowerShell payloads, tests a tampered ZIP and extracts twice in a disposable Linux profile. It executes no Windows binaries. Its POSIX substitute covers the profile location and stops before the CLI. Continue with real Windows checks below for an independent Windows acceptance record.

## Windows x64

Use a clean non-admin Windows account with private local storage, no provider
credentials and a trusted PowerShell session. Keep the prior
`%LOCALAPPDATA%\KryzzEvolution\bin` and native or legacy data untouched.
Either copy the verified tree privately to a **new**
`%LOCALAPPDATA%\KryzzProjectTest-win02` directory without merging or stage
directly there from the reviewed inputs with the same arguments. The root
must contain `MANIFEST.sha256` and `bin` directly. Check ACLs to exclude other
writers. Use local files without links, junctions or hard links.

From this reviewed source directory, set `$reviewed` to the independently
retained **inventory** digest and use Windows PowerShell 5.1 or newer.

```powershell
.\smoke.ps1 -Tag win02 -ManifestSha256 $reviewed
# Only after the read-only checks pass and the tester chooses to open the UI
.\smoke.ps1 -Tag win02 -ManifestSha256 $reviewed -Launch
```

The script checks the inventory, CLI pin, Codex build route, interactive-only flags, direct and manual capabilities, isolated
storage, closed selection and sibling launchability. The first command should
create no state. Explicit launch uses a fresh `KryzzProjectState-<guid>`
under Local AppData and prints its location. A PID confirms process creation
only. Record the actual window, selected `pair-smoke` project, missing key
guidance, manual controls, provider disclosure and keyboard navigation. Close the app before retesting.

## Linux x86-64

Use the corresponding Linux inputs, with `GUI_LINUX` pointing at the reviewed
`kryzz-desktop`. Select a separate fresh test root and home.

```bash
set -eu
private=$(mktemp -d /tmp/kryzz-pair-XXXXXXXX)
out="$private/KryzzProjectTest-linux02"
lin=(linux --core "$CORE_LINUX" --desktop "$GUI_LINUX"
     --desktop-sha256 "$GUI_LINUX_SHA256" --out "$out")
python3 -B stage.py "${lin[@]}"
python3 -B stage.py "${lin[@]}" --verify
base=$(mktemp -d "$private/KryzzProjectState-XXXXXXXX")
cli=("$out/bin/kryzz" --home "$base" -p pair-smoke --json)
"${cli[@]}" capabilities
"${cli[@]}" storage
"${cli[@]}" project status
"${cli[@]}" desktop --check
```

Expect `live_coding=true`, `direct.live_tested=false`, `features.native_live=false`,
custom storage without migration, a closed project
and a launchable sibling pair with both versions matching. From a supported
display session, explicitly run `"${cli[@]}" desktop` to inspect the window.
Linux results cannot establish Windows readiness. For packaging regression
tests, run `python3 -B test_stage.py --windows "$CORE_WINDOWS" --linux "$CORE_LINUX"`.
These tests use inert GUI headers in temporary directories and execute no binaries.

## Native installer input

Keep the portable QA directory separate from the installer input. For the
latter, stage the same reviewed Windows inputs with `--installer-input` and
a new output path. Run `--verify` with the same flag. This creates five files.
Follow the [v2 setup process](../rust-package/README.md) for inventory, review
and Windows testing. The setup compatibility probe enforces the exact pairing
and direct API requirements. Do not approve a build by copying a digest from
its own inventory. No release is approved in this tree. Existing v0.3 tools
and the legacy install location remain separate.

## Manual acceptance

1. In a disposable second copy change a byte of the pair file. The smoke script
   must block before invoking the CLI. Keep the approved copy immutable.
2. Open a small trusted browser source folder with separate owner rules. Review
   selected files, protected checks and scope hash. Freeze only after explicit
   confirmation. Request a manual ticket with zero calls and no selected skills.
   Check the raw request digest. Keep the owner, plan and operator data private.
3. Check cancellation on one ticket. With a fresh ticket validate a local answer.
   Validation alone must not grade or export. A missing runtime must block.
   For grading use only an already installed, trusted local Docker Linux image
   with Node 24 at `/usr/local/bin/node` and `/usr/bin/prlimit`. Check the image
   digest and resource proof. No pulls, host evaluation or automatic retries.
4. Exercise failing and passing replies on distinct tickets. Compare every
   verdict and raw `candidate.diff` SHA-256 against `report.json`. Require
   separate human approval before exporting a pass to a fresh folder. Roll
   back to another fresh folder. Verify original source and earlier installs
   remain intact. Record per-platform results, versions, hashes and blockers
   without secrets, private source or task contents.
5. With no provider key, select each direct service and specify a model ID.
   Review its destination, one-call ceiling, body and approval digest. Leave
   sharing and payment unapproved. Withdraw the ticket. No real account
   access is needed. The [separate local transport test](../PROJECT_TESTING.md)
   exercises accepted and rejected responses without reaching a service.
