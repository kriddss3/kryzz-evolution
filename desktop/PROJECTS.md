# Work on a browser app

**0.4.0-rust.5 is a private integration build.** Choose a folder, describe a change and review a proposal from an interactive Codex session, a manual operator or a single direct API request. The app can show a proposed diff without Docker. A verified local Docker runtime and passing owner checks are required for export. The app never writes back to the selected files.

Local HTTPS tests used scripted replies. External account access, live model compatibility and Windows operation are unverified. OpenCode handoff is manual. Live OpenCode tools and paid search are unavailable.

## Start with the right installation

The older v0.3 desktop opens a synthetic exercise and accepts local commands. A successful `kryzz demo` proves the older CLI can run that exercise. It cannot enable a project editor in that installation. In a new Windows CMD window, `where kryzz`, `kryzz --version` and `kryzz desktop --check` identify the installed program and its desktop marker. Running `kryzz demo` again is optional and writes demo state. Keep a working installation in place until a tested update is available.

This tree builds a separate Rust desktop and requires the sibling `skills-core/` source. The [maintainer staging guide](project-package/README.md) covers reviewed private pairs. No installer or update download is provided here. A direct launch from a matching pair verifies both executables, their sibling manifest and the reviewed CLI digest. Developers using the same supported CLI without the pair manifest must explicitly provide its reviewed absolute `--rust-cli` path and `--rust-sha256`. The desktop validates the CLI's version, capabilities and storage contract. A filename or marker alone cannot unlock project actions.

For a matched pair, run these in its own trusted directory using the appropriate absolute executable on your platform.

```sh
kryzz --json capabilities
kryzz --json storage
kryzz --json desktop --check
kryzz -p garage --json desktop
```

The last command starts the app with provider keys cleared. A PID only confirms process creation. For X11 use an authenticated graphical session and a supported authorization file. Keep display access controls enabled. With a direct start, `--project garage` selects the native ID and `--rust-home` accepts an absolute private state base. Keep those consistent with the CLI. `--folder` and `--owner` prefill inputs without opening or sending the files.

The default state base is `%USERPROFILE%\.kryzz-native` on Windows and `~/.kryzz-native` on Linux. A launcher-supplied base and project ID must agree with the verified pair. Legacy projects stay under `.kryzz-evolution`. **There is no SQLite migration.** A closed native project says nothing about the previous installation. Keep project state, private checks, installation files, output and the selected source folder separate.

## Open a real project

1. In **Project**, enter an absolute folder path or drop a local folder. Choose a trusted private owner JSON file outside it if you have one. Click **Open folder** or **Open folder and plan**. Select individual files, inspect their contents and explicitly allow edits to the subset that may change. Opening a supplied plan reads only its named source files. Reopen the project if files change.
2. In **Task**, describe the requested change. Use a short plain-language direction, up to 1,600 UTF-8 bytes. Whitespace is folded into a single line. Put exact examples and code details in the public constraints. When you supply a plan, its original goal remains part of the request. The direction adds a public step. Choose an unused native project ID for a new experiment.
3. In **Verification**, define private owner checks. The guided editor accepts an exported function, two JSON argument arrays and the expected results. One check protects existing behavior and the other tests the requested change. You can also edit the JSON for `call`, `contains` and `absent` checks. Use 2–24 checks including a function call and both protected and target behavior. The CLI adds the build check.
4. Under **Providers**, select one of the routes below. The critic and reviewer use rules. Choose an existing local Docker image for later verification.
5. Click **Review snapshot**. The app saves a private draft and opens this native project selection. Inspect the direction, goal, paths, file contents, source and owner hashes and CLI scope. Cancel leaves the local draft and selection. **Create snapshot** freezes that scope, saves the routes and issues one ticket. No API call has happened yet. The grading budget is 120 seconds and at most 192 KiB of replacements.
6. Inspect the public request. Selected read-only files are included alongside editable files. Keep owner checks, the plan, `operator.json`, session, local paths and ledger private. This desktop includes no skills automatically. The Skills page manages references and displays the selected project's locked lessons.
7. Obtain an answer through **Codex / ChatGPT**, **Direct API** or **Manual handoff** below. Use a new reviewed snapshot to change routes.

### Codex with ChatGPT

Use the official [OpenAI Codex CLI](https://developers.openai.com/codex/cli/) separately. The desktop is a local preparation and review tool. It never starts a model turn, reads login files, signs in, passes an API key to Codex, or substitutes a paid provider. ChatGPT eligibility, model access, rate limits and available credits are separate. [Check your usage and plan](https://developers.openai.com/codex/pricing/) before sharing files. Stop if you cannot rule out charges you do not accept.

1. **Check the route before signing in.** The model name alone does not select OpenAI. An existing Alibaba or other custom provider may remain active. If you use a custom default, choose a clean private `CODEX_HOME` with no inherited custom settings in a separate terminal, and use an unrelated empty working directory. Leave the original home and its credentials untouched. The [Windows owner guide](project-package/READ-ME-FIRST.txt) shows temporary, current-CMD-only steps. Avoid profiles layered onto unverified base settings. Check local and managed configuration, network policy, active integrations and environment. Stop on any remaining custom endpoint, provider lock, proxy, API-key authentication or uncertainty. Do not bypass managed controls.
2. **Verify ChatGPT sign-in in that terminal.** Run `codex login status`. When signed out, use `codex login` and choose ChatGPT yourself. Follow [official authentication guidance](https://developers.openai.com/codex/auth/). No account data belongs in Kryzz. Under **Providers → Codex / ChatGPT**, enter an exact available `gpt-` model. For a separate home, use **Confirm in Codex** and confirm only after checking the account and workspace.
3. **Optional native status check.** Use **Check native CLI** only for your normal, trusted default profile. Supply the absolute native executable path and an independently reviewed SHA-256. Use `codex.exe` on Windows, outside your checkout. Avoid scripts and shims. The matched Kryzz CLI checks version, help and sign-in method with no prompt. Only a recognized ChatGPT login enables checked preparation. The same client is checked again at preparation and local handoff. This probe checks neither provider routing nor quota. Switching modes explicitly clears confirmation. A custom `CODEX_HOME` in another terminal is invisible to this probe.
4. **Review the selected packet.** Create a snapshot, then open **Review Codex handoff**. Check full contents and hashes. In the empty working directory, use a fresh interactive session in your trusted official client. The desktop shows individual arguments including two per-invocation overrides. The raw `.5` core receipt omits the provider controls. Use the desktop guidance. Never paste JSON arrays into a shell.

   Example for a POSIX shell. Choose the exact reviewed model and ensure all options are supported. A Windows CMD example is in the [owner guide](project-package/READ-ME-FIRST.txt).

   ```sh
   codex -c 'model_provider="openai"' -c 'forced_login_method="chatgpt"' --sandbox read-only --ask-for-approval on-request --disable shell_tool --disable apps --disable hooks --disable multi_agent -c 'web_search="disabled"' --model gpt-5.4
   ```

5. **Confirm the effective route yourself.** Use `/status`, `/debug-config` and your trusted configuration to verify the built-in OpenAI provider, ChatGPT workspace, model, usage and read-only permissions. Check `openai_base_url`, `chatgpt_base_url` and environment overrides including `OPENAI_BASE_URL`. Per-session provider and authentication settings alone cannot prevent redirection. Stop unless you can establish the recipient. Disable MCP servers, plugins, hooks, other integrations and tools. Decline requests for tools, permissions, external services or files. Read-only access alone cannot confine all reads to a checkout.
6. **Authorize locally if appropriate.** Four independent unchecked controls cover official routing, sharing, quota and sandbox. **Authorize local handoff** prepares a packet, without submission. Review the deadline. Submit only `request.json` as one turn yourself within the approved session. Clipboard history can retain the request. The one-hour window starts at local handoff. Local withdrawal cannot stop an external turn, recall shared data or reverse credit usage.
7. **Return one untrusted answer.** In **02 Return answer** paste one unfenced JSON object or choose a regular UTF-8 file without a BOM. A `.json` answer may contain up to 256 KiB. An already authorized `.jsonl` result may contain a single complete tool-free turn up to 512 KiB and 64 events. Check the returned bytes and SHA-256 before **Import reviewed answer**. Changes to the file invalidate review. A valid import shows a proposed diff with unknown external costs. Only independent verification unlocks approval. Keep Kryzz open while awaiting a reply.

See the official [configuration precedence](https://developers.openai.com/codex/config-basic/), [CLI overrides](https://developers.openai.com/codex/config-advanced/), [provider and login settings](https://developers.openai.com/codex/config-reference/), and [session diagnostics](https://developers.openai.com/codex/cli/slash-commands/).

### Direct API

| Provider | Exact model field | Credential variable | HTTPS destination |
| --- | --- | --- | --- |
| OpenRouter | `vendor/model`, optional `:free` | `OPENROUTER_API_KEY` | `https://openrouter.ai/api/v1/chat/completions` |
| DeepSeek | JSON-capable chat model ID | `DEEPSEEK_API_KEY` | `https://api.deepseek.com/chat/completions` |
| OpenAI | Chat Completions model ID, preferably dated | `OPENAI_API_KEY` | `https://api.openai.com/v1/chat/completions` |

Use an exact ID supported by your provider. Selecting a model makes no network request and cannot confirm availability. API billing is separate from subscriptions. Set a spending limit on the account first. OpenRouter may select an upstream provider for the model. Consult its privacy terms. The desktop permits **one call**, 60 seconds, 50,000 reported tokens total and 4,096 output tokens. These limits do not cap dollar charges. The CLI checks its serialized input size plus 512 framing units and the reserved output against the token budget. A request larger than 65,536 bytes or beyond the preflight budget is blocked. Select fewer or smaller files if needed.

Use a trusted secret manager for a short-lived process. Never paste a key into Kryzz, a command, project, settings or prompt. The app reports presence only. Keep the session open through review.

- **Send inside the app.** Launch the verified sibling `kryzz-desktop.exe` on Windows or `kryzz-desktop` on Linux with just the selected provider variable supplied privately in its environment. Under **Session**, open **Review API charge**. Inspect the endpoint, model, limits, expandable files, public request, exact HTTPS body and approval SHA-256. Confirm sharing and payment for this request. Only **Approve and send once** passes the selected credential to the matched sending CLI child. Other CLI calls receive no provider keys.
- **Send from an authorized terminal.** The normal `kryzz desktop` launch clears keys. Use **Review terminal command**, inspect the same details and choose **Show approved command** only if you authorize this charge. This only displays the command. Independently verify the executable, native home, project, paths and approval digest. Run it once in a separately authorized terminal with the selected credential. The Windows preview uses PowerShell. Paths with unusual punctuation display individual JSON arguments for review. Never evaluate JSON or untrusted clipboard contents as a shell command. Return to the same **Session** and choose **Load terminal proposal**. This reads the exact session's proposal directory and sends nothing.

The CLI sends one tool-free, non-streaming JSON request. It can refuse unsupported parameters, a different model, missing usage, malformed replies or unauthorized changes. A request can incur charges even if no proposal is accepted. A successful response shows an **unverified** diff and reported token usage. Cost remains unknown. There is no retry, revision or provider substitution. **Stop** requests cancellation of the sending ticket. It cannot recall shared data or reverse billing. An external terminal send must be managed in its own terminal. Inspect the ticket before considering another request.

### Manual handoff

Choose **Manual handoff** or the interactive **Alibaba Token Plan**. Enter an external model or operator label. For a user-operated OpenCode session, choose the manual route and enable **OpenCode handoff**. Open a separate trusted empty directory and disable tools in that client. Sign-in, model selection, terms, limits and possible provider costs are your responsibility. Kryzz makes zero model calls for a manual ticket.

Share only `handoff/request.json`. **Copy request** uses the system clipboard, which may have history or sync. Paste the answer or load a local JSON reply. **Validate reply** checks the ticket, editable paths and complete UTF-8 replacements with final newlines. Do not return patches, checks, commands or extra fields.

### Verify and export

1. Choose a trusted **local** Linux Node 24 Docker image with `/usr/local/bin/node` and `/usr/bin/prlimit`. Prefer an independently verified image ID. The default tag is `node:24-bookworm`. Docker Desktop on Windows needs Linux containers and its standard Docker CLI installation. The Rust CLI checks the local image ID, worker and sandbox proof. It makes no image pull. **Run independent checks** asks for confirmation before running the candidate inside Docker. A runtime blocker gives no score. A completed grade consumes the ticket, including on a failing verdict.
2. Review every check and the whole diff. Green lines are additions, purple lines are removals. The desktop compares the candidate, report and raw patch digest. A failed check prevents export. On a pass, choose a new folder and confirm **Approve and export** for that exact digest. You can then save the verified `.diff` to a new file. **Review rollback** asks for another new folder and restores the selected originals there. The source and earlier copies remain untouched.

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
- Activity reflects actual desktop command boundaries and completed CLI results. The project commands emit a final report. They do not stream token text, file edits or a subagent tree. The three graph stages represent the builder, deterministic verifier and human export. Success and failure remain readable with motion disabled. The separate offline graph preview uses explicitly synthetic children.
- On Linux x64 only, a matched 0.4.0 helper under **Providers** after snapshot creation can return its real catalog and run a labeled offline event replay, or probe a local OpenCode image by immutable ID. No project data enters this diagnostic. A successful sandbox probe cannot enable a live route under this CLI. One-call approval applies only to the separate direct API routes.
- **Offline demo** is the earlier retry exercise, separate from project work. The skill proposal on launch performs no automatic update or grant of trust. Project answers never promote new lessons by themselves. The core's independent evaluation and approval gate remains authoritative.

