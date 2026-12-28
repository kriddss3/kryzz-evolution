# Private .3 project pair

Internal x86-64 integration tests only. The supplied Windows CLI is an unsigned
cross-build check. This workflow creates a fresh directory, never an installer
or public release. Keep the tests private. Do not replace an installation,
edit PATH, migrate SQLite or copy existing state. Manual projects have zero
service calls. There is no live engine, automatic fallback or paid research.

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
     --desktop-sha256 "$GUI_WINDOWS_SHA256" --out "$private/KryzzProjectTest-win01")
python3 -B stage.py "${win[@]}"
python3 -B stage.py "${win[@]}" --verify
```

The tool checks both input CLI pins (executable and original inventory),
the GUI digest and x64 format, and desktop Cargo version `0.4.0-rust.3`.
It writes real copies of both executables plus the exact five-field
`bin/kryzz-desktop.pair.json` for `kryzz.desktop-pair/v1`. This route ignores
the earlier `KRYZZ-RUST-RELEASE.json`. Only the new pair belongs in `bin`.
The core notices, Windows build warning, desktop notices and project licenses
are preserved separately. The existing desktop notices mention prior tooling.
They do not imply that a Python runtime, installer or separate skill executable
is bundled. Reconcile dependency notices before any distribution review.

Keep the printed SHA-256 of `MANIFEST.sha256` in the private review record.
Compare the pair, both hashes and inventory against that record. Verification
rebuilds the expected bytes from the reviewed inputs and rejects extra files,
changed bytes or linked staged files. A failed or incomplete stage is unusable.
Choose a fresh directory for every attempt.

## Windows x64

Use a clean non-admin Windows account with private local storage, no provider
credentials and a trusted PowerShell session. Keep the prior
`%LOCALAPPDATA%\KryzzEvolution\bin` and native or legacy data untouched.
Either copy the verified tree privately to a **new**
`%LOCALAPPDATA%\KryzzProjectTest-win01` directory without merging or stage
directly there from the reviewed inputs with the same arguments. The root
must contain `MANIFEST.sha256` and `bin` directly. Check ACLs to exclude other
writers. Use local files without links, junctions or hard links.

From this reviewed source directory, set `$reviewed` to the independently
retained **inventory** digest and use Windows PowerShell 5.1 or newer.

```powershell
.\smoke.ps1 -Tag win01 -ManifestSha256 $reviewed
# Only after the read-only checks pass and the tester chooses to open the UI
.\smoke.ps1 -Tag win01 -ManifestSha256 $reviewed -Launch
```

The script checks the inventory, CLI pin, manual-only capabilities, isolated
storage, closed selection and sibling launchability. The first command should
create no state. Explicit launch uses a fresh `KryzzProjectState-<guid>`
under Local AppData and prints its location. A PID confirms process creation
only. Record the actual window, selected `pair-smoke` project, disabled live
controls and usable keyboard navigation. Close the app before retesting.

## Linux x86-64

Use the corresponding Linux inputs, with `GUI_LINUX` pointing at the reviewed
`kryzz-desktop`. Select a separate fresh test root and home.

```bash
set -eu
private=$(mktemp -d /tmp/kryzz-pair-XXXXXXXX)
out="$private/KryzzProjectTest-linux01"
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

Expect `live_coding=false`, custom storage without migration, a closed project
and a launchable sibling pair with both versions matching. From a supported
display session, explicitly run `"${cli[@]}" desktop` to inspect the window.
Linux results cannot establish Windows readiness. For packaging regression
tests, run `python3 -B test_stage.py --windows "$CORE_WINDOWS" --linux "$CORE_LINUX"`.
These tests use inert GUI headers in temporary directories and execute no binaries.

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
