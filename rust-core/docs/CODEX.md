# Use your ChatGPT subscription with the official Codex CLI

Kryzz can prepare one selected browser project for a user-operated Codex session, check an installed CLI’s sign-in method and review the returned answer. **You start the session and submit the request yourself.** No model runs during preparation, handoff, import or status. Kryzz never signs in, opens an account file, supplies an API key or starts an unattended Codex turn.

An eligible ChatGPT plan, enabled workspace and available allowance are separate requirements. [OpenAI’s pricing guide](https://developers.openai.com/codex/pricing/) explains that usage beyond included limits may automatically draw from available credits. Check the selected workspace and usage in Codex first. If you want included usage only and cannot confirm that further cost is excluded, stop. A successful login cannot establish your quota, model entitlement or billing settings.

## Why the handoff is interactive

The [official CLI](https://developers.openai.com/codex/cli/reference/) supports [non-interactive execution](https://developers.openai.com/codex/noninteractive/). The documented options do not establish a portable per-run guarantee of included-only usage with access limited to the exact selected files. The command sandbox controls local operations. Managed policies, enabled integrations, MCP servers and account configuration can affect execution independently. Read-only also permits reads beyond a checkout under some profiles. Granting workspace writes would widen this boundary. This release offers **no unattended subscription mode** on Windows or Linux.

A handoff supplies a reviewed snapshot as text. The model has no need to open your checkout. Only a private, separate, empty working directory is appropriate. Use a trusted installation and an account whose configuration you control. Confirm that the official OpenAI provider, ChatGPT session, model and workspace are correct and no proxy, custom endpoint, MCP server, plugin, connector, hook, automation, extra filesystem permission or other tool can access the request. Check policy before sharing. Stop on a mismatch, an unsupported option or a tool or permissions request. See [configuration](https://developers.openai.com/codex/config-reference/), [permissions](https://developers.openai.com/codex/permissions/) and [managed controls](https://developers.openai.com/codex/enterprise/managed-configuration/).

## Check the client

Install Codex separately using the [official setup](https://developers.openai.com/codex/cli/). Open your own terminal outside the checkout. Run `codex login status`. If necessary, use `codex login` and select the ChatGPT option yourself. Check the active account and workspace again. Follow [official authentication guidance](https://developers.openai.com/codex/auth/). Never paste a key, device code, token, login output, profile or session file into Kryzz.

On Linux and Windows, a native installation can be checked from Kryzz. Use an independently verified SHA-256 for the trusted executable. On Windows, identify the actual `codex.exe` behind any package manager shim. A digest of an untrusted download is insufficient. Project files, model output and registry presets cannot supply the path or hash. Do not give the application a shell script, a package-manager wrapper or a binary bundled in the checkout.

```sh
kryzz --json codex status --executable ABSOLUTE_NATIVE_PATH --sha256 REVIEWED_CLI_SHA256
```

This reports a [status receipt](../schemas/codex.schema.json) even when blocked. Require `state=chatgpt` **and** `chatgpt=true`. No other state authorizes a checked handoff.

| State | Meaning |
|---|---|
| `chatgpt` | Recognized ChatGPT login reported by the selected installation. Account and quota remain unverified. |
| `login_required` | Sign in separately and recheck. |
| `other_login` | A different sign-in method was reported. There is no automatic conversion. |
| `unavailable` / `untrusted` | Missing, cannot start, invalid native file, unsafe path or mismatched pin. Recheck the installation. |
| `unsupported` / `unknown` | Unsupported host or help, unexpected output, custom Codex home or ambiguous response. Stop and review. |
| `timeout` | The four subcommands share eight seconds after hashing. The outstanding child is stopped and reaped. |

**Observed CLI version** `0.172.0-alpha.2` on Linux x86-64. The probe checks a bounded `codex-cli VERSION` string, required help options and `login --help`, then runs `login status` once. Only exit 0 plus the single line `Logged in using ChatGPT` is accepted. Exit 1 plus `Not logged in` identifies a signed-out user. Output spelling is version-sensitive and the probe fails closed. A positive status proves neither support for every interactive option nor service access.

The four fixed commands receive no prompt, inherited PATH, API key variables, proxy variables or stdin. They run in disposable private directories. Version and help get temporary homes. Only login status gets the default user home so the trusted CLI can use its normal login. Custom `CODEX_HOME` locations are unsupported for checked mode. Some users with keychains or managed sessions may see an unknown result. Raw command output and executable paths stay out of receipts. The status operation needs no Kryzz project. Executable pins must be reviewed after a CLI upgrade.

## Prepare a project and authorize one submission

Start with the [project guide](PROJECTS.md) and a private owner manifest. Freeze an approved `plan`. Write a one-line `direction.txt` up to 1,600 UTF-8 bytes. The example model name must be replaced if a different exact model is available on your account. These are separate commands in the same private operator directory, outside the checkout.

```sh
kryzz -p garage --json app route build codex gpt-5.4
kryzz -p garage --json app route critic rules
kryzz -p garage --json app route reviewer rules
kryzz -p garage --json codex prepare plan --prompt-file direction.txt --seconds 120 --max-changed-bytes 65536 --expires-in 3600 --executable ABSOLUTE_NATIVE_PATH --sha256 REVIEWED_CLI_SHA256 --out job
```

`--seconds` sets the independent Docker grading budget, 1–180. `--max-changed-bytes` limits the combined UTF-8 bytes in full replacement files to at most 196,608. `--expires-in` sets the import window from handoff, 1–86,400 seconds, default 3,600. None of these options changes the external account’s billing limits. Optional repeated `--skill` selects only enabled references or matching active app lessons. Review that text too.

The private `job/operator.json` has both the request hash and the approval hash. Verify the request file against `request_sha256`. Read `job/request.json` in full, including the selected source, prompt, model and any explicit context. Exclude secrets and anything you cannot share. Automated filtering cannot catch every secret. Protect all request, response and review files.

After checking the account, cost, intended recipient and sandbox, use the exact `approval_sha256` from the prepared receipt. It binds the model and client, request, project, route, approval terms, return window and response schema.

```sh
kryzz -p garage --json codex handoff plan job --expect APPROVAL_SHA256 --allow-share --allow-quota --allow-sandbox --executable ABSOLUTE_NATIVE_PATH --sha256 REVIEWED_CLI_SHA256 --out packet
```

The checked client is re-probed. A method change, missing grant or changed project blocks release. `packet` contains only `request.json` and the response schema. `state=awaiting_reply` means that the local export succeeded. **No submission has been made.**

When you have personally verified the official CLI and its sign-in but no supported native path to probe, explicitly choose `--interactive` **instead of** the two client flags at preparation. Omit both client flags at handoff. This is a new `operator_check` job with no machine-verified status. The CLI never substitutes this mode after a failed probe. The same three grants, hash, deadline and independent checks apply. Do not proceed with an unknown login, an API-key login or unsupported permissions.

## Use the separate session and return one reply

The handoff receipt contains `interactive_argv` as display guidance. Resolve the first element to the trusted installation you reviewed. Never dispatch these arguments automatically from a GUI or concatenate them into a shell command. For an approved client, the intended command in a separate empty directory is shown below. Confirm that your shell passes `web_search="disabled"` as one config argument with the inner quotes preserved.

```sh
codex --sandbox read-only --ask-for-approval on-request --disable shell_tool --disable apps --disable hooks --disable multi_agent -c 'web_search="disabled"' --model gpt-5.4
```

Verify that the CLI accepted the options, the model matches your receipt and the session meets the restrictions above. Do not grant any requests for tools, extra permissions, network access or file access. Review the packet hash again. Paste **only** the contents of `packet/request.json` as one submission. Ask for no further turns with this grant. Save the single JSON object as `answer.json` in your private operator directory, UTF-8 without a byte order mark. Reject explanations, tool actions, partial answers and code fences. Do not run returned code or paste it into a terminal.

Review the answer as text and hash its raw bytes. Use `(Get-FileHash -Algorithm SHA256 -LiteralPath .\answer.json).Hash` in PowerShell or `sha256sum answer.json` on Linux.

```sh
kryzz -p garage --json codex import plan job answer.json --expect RAW_FILE_SHA256 --out proposal
```

Alternatively, if you already have an explicitly authorized tool-free `codex exec --json` result, use its raw file hash and add `--events`. This is an importer only. It accepts a strict JSON Lines subset with `thread.started`, `turn.started`, optional bounded reasoning summaries that are discarded, one completed `agent_message` containing just the JSON object and `turn.completed` with consistent counters. Unknown events, tools, errors, extra lines, duplicate fields, multiple answers, truncated turns and impossible counts are rejected. Limits are 512 KiB of events, 64 events, 256 KiB per answer, 100,000 reported total tokens and 8,192 reported output tokens. The interactive packet itself is capped at 256 KiB. CLI input sizes can be lower. Reduce the selection and reapprove if necessary.

Every reply is untrusted, even a well-formed event file. The [reply contract](../schemas/app-reply.schema.json) allows complete replacements only for changed editable paths. The importer validates the ticket, source, owner, role settings, selected references, byte limit and content. The resulting `proposal/receipt.json` records `provenance=operator_supplied`, `approved=false`, `verified=false` and unknown external usage and cost. Reported token counts are unverified. A zero `model_calls` value counts only Kryzz-initiated calls. It says nothing about what happened in a separate client.

## Check, approve and cancel

Read `proposal/candidate.diff`. An unverified proposal never authorizes a production edit. Follow the [grader setup](PROJECTS.md) with an independently reviewed local Docker image. Without a working pinned grader, keep the proposal unverified.

```sh
kryzz -p garage --json project check plan proposal/answer.json --out review
kryzz -p garage --json project approve plan review --expect REVIEWED_DIFF_SHA256 --out approved
kryzz -p garage --json project rollback plan RUN_ID --out restored
```

Stop after checking. Require a passing report and compare the actual `review/candidate.diff` hash to the proposal and report before deciding to approve. Approval exports a fresh copy. Rollback exports the original selected files to another fresh tree. Directed project work cannot promote a learned lesson. To withdraw a prepared, awaiting or imported job, use `kryzz -p garage --json project cancel JOB_ID`. Interrupt Codex yourself too. Neither local cancellation nor expiry can recall shared data, stop an external session or reverse account usage.

## Desktop integration

Expose **Codex · ChatGPT · interactive** only for `project_build=codex_interactive`, `features.codex_interactive=true` and the recognized `codex` capability object. `features.codex_automated=false` must disable any automatic run button. Show account status, unverified quota, the operator-check distinction, the return deadline and grader status separately. Send each subcommand as a fixed argument vector with `--json`. Validate each [receipt](../schemas/codex.schema.json), including the final model argument, against the reviewed job. Require each grant independently. Never preselect them. Provide a local file picker for the reply and a review screen for the raw bytes before import. A pending handoff, imported proposal and checked candidate are three distinct states. Never display an import as a completed model request or a passing grade.
