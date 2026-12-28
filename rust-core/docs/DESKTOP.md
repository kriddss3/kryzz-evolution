# Desktop integration for 0.4.0-rust.3

The core implements desktop launch and a real manual project workflow. The desktop itself is a separate build. This CLI does not authorize live coding or paid research on any platform. A successful Linux replay carries no information about Windows live coding.

## Install a reviewed pair

Use one private, administrator- or user-controlled directory outside the checkout. On Windows a suitable location is `%LOCALAPPDATA%\KryzzEvolution\bin`, with `kryzz.exe` and `kryzz-desktop.exe`. On Linux use `~/.local/share/KryzzEvolution/bin` with `kryzz` and `kryzz-desktop`. A different private directory also works if the executables are siblings. Install actual executable copies, without symlinks, hard links, shell shims or reparse points. On Unix, protect the files and their parent directories from other users writing to them. Trust the installer and verify distribution signatures or release hashes independently. A manifest alone proves consistency only.

The installer must supply `kryzz-desktop.pair.json` beside both binaries. Use the [pair schema](../schemas/desktop-pair.schema.json). Hash the final bytes after packaging and any code signing, with raw SHA-256 rendered as exactly 64 lowercase hex characters. Set `schema` to `kryzz.desktop-pair/v1`, `cli_version` to `0.4.0-rust.3`, `desktop_version` to the actual reviewed `0.4.N` or `0.4.N-rust.M` version, and set `cli_sha256` and `desktop_sha256`. Do not generate a manifest at first launch from whatever executables happen to be present. Keep the older Windows installation and state available.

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

Do not rely on inherited PATH, provider credentials, proxies, SSH agents, browser tokens or DBus settings. A graphical environment needing additional session state requires its own integration testing.

## Start the GUI

1. Run `--json capabilities` before opening a project. Validate the [capabilities schema](../schemas/capabilities.schema.json) and version. On an unknown response, disable affected operations. Show **Manual projects available. Live coding unavailable.** The flags describe compiled support. Docker readiness and companion installation require separate checks.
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
| Withdraw | `project cancel JOB_ID` | Invalidates a pending local job. Previously shared files remain external. |
| Verify answer structure | `app validate-reply PLAN ANSWER` | A valid reply is still ungraded. |
| Select grader | `app runtime --image TAG_OR_ID` | Show the chosen trusted local image and returned digest. No pulls or host evaluation. |
| Grade | `project check PLAN ANSWER --out REVIEW` | A single [report](../schemas/app-review.schema.json) with a pass or failure. No synthetic progress or success. |
| Stop | `stop` from another CLI process | Wait for the original process to exit. Inspect `app status` before `resume`. Never retry automatically. |
| Review | Read `REVIEW/candidate.diff` and `REVIEW/report.json` | Compare actual raw patch bytes with `diff`. Render untrusted text inertly and show every check. |
| Export | `project approve PLAN REVIEW --expect DIFF_SHA256 --out APPROVED` | Only after the operator explicitly approves that diff. Choose a fresh folder. |
| Restore | `project rollback PLAN RUN_ID --out RESTORED` | Restore the same frozen selection to another fresh folder. |

The new project handoff and check operations are separate from the `app cycle` event feed. A process in progress has no implied subagents. Do not poll an unrelated prior cycle or invent streaming model events. The [engine boundary](ENGINE_CONTRACT.md) describes the optional Linux helper and verified offline replay.
