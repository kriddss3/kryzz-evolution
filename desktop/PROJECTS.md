# Work on a browser app

**0.4.0-rust.3 is an integration build. Manual projects are available. Live coding and Parallel are unavailable.** The CLI accepts an operator reply and grades it in Docker. Neither desktop nor CLI can generate that reply in this version. You can write the changes yourself or use a separate permitted client. An external client may charge you and can retain anything you share.

## Start with the right installation

The older v0.3 desktop opens a synthetic exercise and accepts local commands. A successful `kryzz demo` proves the older CLI can run that exercise. It cannot enable a project editor in that installation. In a new Windows CMD window, `where kryzz`, `kryzz --version` and `kryzz desktop --check` identify the installed program and its desktop marker. Running `kryzz demo` again is optional and writes demo state. Keep a working installation in place until a tested update is available.

This tree builds a separate Rust desktop and requires the sibling `skills-core/` source. The [maintainer staging guide](project-package/README.md) covers reviewed private pairs. No installer or update download is provided here. A direct launch from a matching pair verifies both executables, their sibling manifest and the reviewed CLI digest. Developers using a different private build must explicitly provide the reviewed absolute `--rust-cli` path and `--rust-sha256`. The desktop validates the CLI's version, capabilities and storage contract. A filename or marker alone cannot unlock project actions.

For a matched pair, run these in its own trusted directory using the appropriate absolute executable on your platform.

```sh
kryzz --json capabilities
kryzz --json storage
kryzz --json desktop --check
kryzz -p garage --json desktop
```

The last command starts the app. A PID only confirms process creation. On an X11 session requiring an authorization file, this core can omit the session pointer when it clears the child environment. Launch the verified sibling `kryzz-desktop` directly from the same authenticated graphical session instead. Leave display access controls on. With a direct start, `--project garage` selects the native ID and `--rust-home` accepts an absolute private state base. Keep those consistent with the CLI. `--folder` and `--owner` prefill inputs without opening or sending the files.

The default state base is `%USERPROFILE%\.kryzz-native` on Windows and `~/.kryzz-native` on Linux. A launcher-supplied base and project ID must agree with the verified pair. Legacy projects stay under `.kryzz-evolution`. **There is no SQLite migration.** A closed native project says nothing about the previous installation. Keep project state, private checks, installation files, output and the selected source folder separate.

## Open a real project

1. In **Project**, enter an absolute folder path or drop a local folder. Choose a trusted private owner JSON file outside it if you have one. Click **Open folder** or **Open folder and plan**. Select individual files, inspect their contents and explicitly allow edits to the subset that may change. Opening a supplied plan reads only its named source files. Reopen the project if files change.
2. In **Task**, describe the requested change. Use a short plain-language direction, up to 1,600 UTF-8 bytes. Whitespace is folded into a single line. Put exact examples and code details in the public constraints. When you supply a plan, its original goal remains part of the request. The direction adds a public step. Choose an unused native project ID for a new experiment.
3. In **Verification**, define private owner checks. The guided editor accepts an exported function, two JSON argument arrays and the expected results. One check protects existing behavior and the other tests the requested change. You can also edit the JSON for `call`, `contains` and `absent` checks. Use 2–24 checks including a function call and both protected and target behavior. The CLI adds the build check.
4. Under **Providers**, choose manual handoff or the interactive Alibaba Token Plan and enter the external operator or model label. The preset identifies how you intend to hand off the task. It provides no authentication, automatic API execution or entitlement check. The critic and reviewer are rules. The user remains responsible for the final decision.
5. Click **Review snapshot**. The app saves a private draft and opens the selection in this native project. Inspect the goal, direction, editable paths, source and owner hashes and CLI scope. Cancelling here leaves the local draft and selection in place. **Create snapshot** freezes exactly that scope, saves the chosen route and both rules presets, and issues one ticket with zero model calls, a 120-second grade budget and at most 192 KiB of complete replacements.
6. Inspect the outgoing JSON. Only `handoff/request.json` is intended for the operator. It contains the selected source, including read-only context. **Copy request** places it on the system clipboard, which may have a history or sync feature. Keep the owner file, plan, `operator.json`, session, local paths and ledger private. This release automatically includes no skills or learned text in a GUI request. The separate Skills page manages references and displays locked lessons for the current frozen project.
7. Paste the reply or load a local JSON file. **Validate reply** checks the ticket, editable paths and complete UTF-8 replacement files with final newlines. Use the exact ticket and reply format from the request. Do not return diffs, tests, printed output, extra fields or commands.
8. Choose a trusted **local** Linux Node 24 Docker image with `/usr/local/bin/node` and `/usr/bin/prlimit`. Prefer an independently verified image ID. The default tag is `node:24-bookworm`. Docker Desktop on Windows needs Linux containers and its standard Docker CLI installation. The Rust CLI checks the local image ID, worker and sandbox proof. It makes no image pull. **Run independent checks** asks for confirmation before running the candidate inside Docker. A runtime blocker gives no score. A completed grade consumes the ticket, including on a failing verdict.
9. Review every check and the whole diff. Green lines are additions, purple lines are removals. The desktop compares the candidate, report and raw patch digest. A failed check prevents export. On a pass, choose a new folder and confirm **Approve and export** for that exact digest. You can then save the verified `.diff` to a new file. **Review rollback** asks for another new folder and restores the selected originals there. The source and earlier copies remain untouched.

### A two-file exercise

Use a disposable folder with `src/rate.js` and `index.html`. End each file with a newline. The example module contains `export function cost(n) { return n; }`. Put `<output>0</output>` in the HTML file. Allow both files to change. Ask the builder to keep ordinary costs, clamp negative charges to zero and add a USD label to the page. Select `src/rate.js` and `cost`. Use `[4]` with expected `4` and `[-4]` with expected `0`. Append the following object to the existing checks array.

```json
{"kind":"contains","id":"currency","file":"index.html","text":"USD","signal":"render","protected":false}
```

After confirming this disposable snapshot, a manually written answer can use the following shape. Replace `JOB_ID` with the actual ticket. The four checks cover only the behavior specified in this exercise.

```json
{
  "ticket": "JOB_ID",
  "changes": [
    {"path":"src/rate.js","content":"export function cost(n) {\n  return Math.max(0, n);\n}\n"},
    {"path":"index.html","content":"<output>0</output> USD\n"}
  ]
}
```

## Limits, recovery and trust

- Choose 1–32 UTF-8 files, up to 48 KiB each and 192 KiB in total, with at most 12 editable. Supported suffixes are `.js`, `.mjs`, `.html`, `.css` and `.json`. Include a JavaScript ES module. Use relative imports. CRLF normalizes to LF in the frozen copy. No package installs, host scripts, repository tools, dependency resolution or broad filesystem grants are available.
- Select a trusted, private checkout with ordinary local paths. Links, hard links, reparse points, unsafe paths and common credential patterns are rejected. Detection is heuristic. Inspect every selected file for sensitive content. Changes require a fresh review. Use a new owner task ID when changing the task definition.
- **Withdraw ticket** invalidates a pending request. It cannot revoke shared copies. **Stop** during grading requests the CLI stop flag and waits for the operation. There is no automatic retry, resume, approval or fallback. A stopped project may require explicit recovery using the same trusted CLI, native state base and project ID. Inspect `kryzz --home BASE -p ID --json app status` and `kryzz --home BASE -p ID --json project status`. Only after review, use `kryzz --home BASE -p ID --json resume`. Cancel any remaining unwanted ticket with `kryzz --home BASE -p ID --json project cancel JOB_ID`.
- **Verify with the Rust CLI** shows the two exact argument arrays for a machine where the same checkout, session and verified CLI have access to local Docker. Review these arguments before using them. Never evaluate clipboard text in a shell. **Reload CLI verdict** rechecks the recorded scope, status, receipt, files and diff. A completed undecided review can also reopen by selecting the original folder and its saved `session-…/owner.json` and choosing **Reopen completed review**. Keep the same source, active native selection, runtime and routes. Private sessions persist on disk. Pending sessions and arbitrary historic projects have no desktop resume browser.
- Activity reflects actual desktop command boundaries and completed CLI results. The project commands emit a final report. They do not stream token text, file edits or a subagent tree. The three graph stages represent the handoff, deterministic verifier and human export. Success and failure remain readable with motion disabled. The separate offline graph preview uses explicitly synthetic children.
- On Linux x64 only, a matched 0.4.0 helper under **Providers** after snapshot creation can return its real catalog and run a labeled offline event replay, or probe a local OpenCode image by immutable ID. No project data enters this diagnostic. A successful sandbox probe cannot enable a live route under this CLI. There is no live spend control because the core rejects every nonzero allowance.
- **Offline demo** is the earlier retry exercise, separate from project work. The skill proposal on launch performs no automatic update or grant of trust. Manual answers do not promote new lessons. The core's independent evaluation and approval gate remains authoritative.

