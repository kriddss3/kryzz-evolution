# Desktop integration for 0.4.0-rust.5

The CLI supports a manual handoff and an explicitly approved, tool-free direct API proposal. The desktop is a separate build. Check the matched pair before enabling project actions. A Linux helper replay cannot establish Windows live readiness. The direct API transport has been tested over private loopback HTTPS only.

## Install a reviewed pair

Use one private, administrator- or user-controlled directory outside the checkout. On Windows a suitable location is `%LOCALAPPDATA%\KryzzEvolution\bin`, with `kryzz.exe` and `kryzz-desktop.exe`. On Linux use `~/.local/share/KryzzEvolution/bin` with `kryzz` and `kryzz-desktop`. A different private directory also works if the executables are siblings. Install actual executable copies, without symlinks, hard links, shell shims or reparse points. On Unix, protect the files and their parent directories from other users writing to them. Trust the installer and verify distribution signatures or release hashes independently. A manifest alone proves consistency only.

The installer must supply `kryzz-desktop.pair.json` beside both binaries. Use the [pair schema](../schemas/desktop-pair.schema.json). Hash the final bytes after packaging and any code signing, with raw SHA-256 rendered as exactly 64 lowercase hex characters. Set `schema` to `kryzz.desktop-pair/v1`, `cli_version` to `0.4.0-rust.5`, `desktop_version` to the actual reviewed `0.4.N` or `0.4.N-rust.M` version, and set `cli_sha256` and `desktop_sha256`. Do not generate a manifest at first launch from whatever executables happen to be present. Keep the older Windows installation and state available.

```sh
kryzz --json desktop --check
kryzz -p garage --json desktop
```

The check makes no child process and writes no state. It reports `state=installed`, `location`, both versions and `launchable`. A missing installation, malformed manifest, stale binary or incompatible pair blocks with exit 2. An unpaired file with an absent or 0.3.x marker is inspectable only. `--executable` accepts an absolute path with the expected basename. A launch still requires the verified sibling. The launcher never searches the current directory, a project or PATH. Legacy user-directory discovery is inspection only.

Launching returns `state=launched` and `pid` after spawning. This confirms process creation only. It cannot verify successful GUI initialization. The child gets null standard streams, a new private working directory named `.desktop-runtime` under the chosen base, no arguments, and a cleared environment with the following selected entries.

| Name | Meaning |
|---|---|
| `KRYZZ_NATIVE_CLI` | Absolute path of the verified CLI. Run only that executable using argument arrays. |
| `KRYZZ_HOME` and `KRYZZ_DESKTOP_HOME` | Same absolute native state base from the CLI. |
| `KRYZZ_PROJECT` | Selected project ID. Defaults to `local`. |
| `SystemRoot` and `WINDIR` | Windows system directories when present. |
| `DISPLAY`, `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` | Restricted Unix display-session values when accepted. |
| `XAUTHORITY` | Validated local X11 authorization path only. No cookie text is passed in environment variables. |

Local X11 accepts a canonical `:N` or `:N.S` display and a validated absolute authorization path. An explicit `XAUTHORITY` or implicit `$HOME/.Xauthority` must be a current-user regular file, mode 0400 or 0600, up to 64 KiB, with a matching local or wildcard MIT-MAGIC-COOKIE-1 record. Accepted names include `.Xauthority`, `Xauthority`, `.mutter-Xwaylandauth.` plus 6–32 alphanumerics and `xauth_` plus 6–32 alphanumerics. Links and malformed records are refused. An invalid authorization source suppresses both X11 variables. If the implicit file is missing, the local display alone can be forwarded.

Do not rely on inherited PATH, provider credentials, proxies, SSH agents, browser tokens or DBus settings. A graphical environment needing additional session state requires its own integration testing.

## Start the GUI

1. Run `--json capabilities` before opening a project. Validate the [capabilities schema](../schemas/capabilities.schema.json) and version. On an unknown response, disable affected operations. The flags describe compiled support. For this build show **Manual, interactive Codex and direct API proposals available. Native OpenCode automation and paid search unavailable.** Also display **Provider connection untested** and the separate local grader status. `live_coding=true` means the direct API route exists. It conveys no account, model, connection, Docker or Windows test result. Check `features.direct_api`, `direct.services`, `direct.live_tested`, `features.native_live` and `features.parallel_live` independently.
2. Run `--home BASE --json storage`. The [storage response](../schemas/storage.schema.json) only checks the default legacy directory's metadata. The native default is `%USERPROFILE%\.kryzz-native` or `~/.kryzz-native`. If the earlier directory exists, display **Earlier projects remain in .kryzz-evolution. This version uses separate storage and does not migrate SQLite.** A missing default path says nothing about custom locations. Never infer that an older project was deleted, migrated or emptied.
3. Use `--home BASE -p NAME --json` before each project action. Do not run a shell. Use `project status` to display a closed, open or planned **native selection**. A closed selection means that no scope is selected here. The existence of a legacy project with the same name has no effect.
4. Expose a file chooser for a trusted owner manifest, a source folder and distinct output paths. The complete [project guide](PROJECTS.md) includes a two-file example, budgets, approval and rollback. Validate every exit and JSON shape, including stdout on exit 1. Never execute text from JSON, diffs or error messages.

## Action map

| Operator action | CLI arguments after global options | Handling |
|---|---|---|
| Open | `project open OWNER SOURCE` | Show the goal, selected paths, editable subset, steps, check counts and hashes. Review privately. |
| Freeze | `project plan --expect SCOPE_SHA256 --out PLAN` | Require the operator's separate confirmation of the displayed scope. |
| Select skills | `library list` and `library show KEY` | Display built-in, installed and learned states separately. Select none by default. |
| Import | `library drop-in PATH` | Stage only the named SKILL.md. Show the proposed body and digest. Approval and enabling are separate user choices. |
| Prepare | `project prompt PLAN --prompt-file FILE --max-calls 0 --seconds 120 --max-changed-bytes 65536 --out JOB` | These are example limits. Show them before confirmation. Append `--skill KEY` per explicit selection. Set a private prompt file with no credentials. |
| Hand off | Read `JOB/request.json` locally | Recompute the raw file SHA-256 before sharing. Display the one-use ticket. Never send `operator.json`, the plan, the ledger or the owner checks. No automatic upload. |
| OpenCode handoff | Add `--opencode` to the manual, zero-call prompt | Show the returned interactive instructions. Opening a session, sign-in, disabling tools and sharing the packet are explicit human actions. |
| Codex status | `codex status --executable ABS --sha256 PIN` | Check `state` and `chatgpt`. Status does not certify allowance or a working model. |
| Codex preparation | `app route build codex MODEL` then `codex prepare PLAN --prompt-file FILE --seconds N --max-changed-bytes N --out JOB` with client selection | Follow [Codex client selection](CODEX.md). Require an explicit checked CLI or a separately confirmed operator check. |
| Codex release | `codex handoff PLAN JOB --expect APPROVAL_SHA256 --allow-share --allow-quota --allow-sandbox --out PACKET` plus the same checked client if used | Collect three fresh grants. Show `interactive_argv` for a separate session. Never start a turn, automate sign-in or send the packet. |
| Codex import | `codex import PLAN JOB FILE --expect RAW_FILE_SHA256 --out PROPOSAL` with optional `--events` | Review raw bytes. Validate [Codex receipts](../schemas/codex.schema.json). Always show external usage as unknown and the proposal as unverified. |
| Select direct API | `providers --role build`, then `app route build PROVIDER MODEL --seconds N --tokens N --output N` | Require an explicit model, `project_build=direct_api` and both other roles set to rules. Never guess an endpoint or model. |
| Prepare direct | Use the same prompt with `--max-calls 1` or `2` | Show the first exact request body and the prospective revision rule, share scope, destination, model, credential name, limits and potential charges. No API call occurs. |
| Send | `project send PLAN JOB --expect APPROVAL_SHA256 --allow-share --allow-live --allow-spend --out PROPOSAL` | Require explicit grants and `direct.approval_sha256`. Validate the [unverified proposal](../schemas/direct-proposal.schema.json) and recompute the raw diff hash before display. Never retry silently. |
| Withdraw | `project cancel JOB_ID` | Invalidates a prepared, sending or pending job. Previously sent data and charges may persist. |
| Verify answer structure | `app validate-reply PLAN ANSWER` | A valid reply is still ungraded. |
| Select grader | `app runtime --image TAG_OR_ID` | Show the chosen trusted local image and returned digest. No pulls or host evaluation. |
| Grade | `project check PLAN ANSWER --out REVIEW` | A single [report](../schemas/app-review.schema.json) with a pass or failure. No synthetic progress or success. |
| Stop | `stop` from another CLI process | Wait for the original process to exit. Inspect `app status` before `resume`. Never retry automatically. |
| Review | Read `REVIEW/candidate.diff` and `REVIEW/report.json` | Compare actual raw patch bytes with `diff`. Render untrusted text inertly and show every check. |
| Export | `project approve PLAN REVIEW --expect DIFF_SHA256 --out APPROVED` | Only after the operator explicitly approves that diff. Choose a fresh folder. |
| Restore | `project rollback PLAN RUN_ID --out RESTORED` | Restore the same frozen selection to another fresh folder. |

Use `PROPOSAL/answer.json` as ANSWER after a direct request or a Codex import. Treat the result as unverified until independent grading succeeds. Without a verified Docker runtime, show the unverified diff and disable export. Display the verdict and compare the raw reviewed diff against the independent report and proposal. Require a new explicit approval for export.

For Codex show **Interactive only**. Hide automated submission and require an independent action for each reviewed import. A user must check the external session and allowance. No status, authorization or cancellation event confirms that an external turn started or stopped.

The launcher clears all provider credentials. A matched desktop that can securely resolve the user-selected credential at send time may supply only that one named variable to the sending CLI child after consent. Never use argv, private sidecar files or logs for keys. Otherwise show the reviewed command for the user to run in a separately authorized terminal, including the same native home and project, and let the user select the returned answer for grading. No implicit environment recovery or subscription automation is supported. See [direct request limits](PROVIDERS.md).

The new project handoff and check operations are separate from the `app cycle` event feed. A process in progress has no implied subagents. Do not poll an unrelated prior cycle or invent streaming model events. The [engine boundary](ENGINE_CONTRACT.md) describes the optional Linux helper and verified offline replay.
