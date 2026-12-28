# Work on a local project

Choose the source, write the private acceptance rules and review a change. The default manual handoff makes zero calls. An optional direct model API route sends only a reviewed packet after explicit approval. Only a verified local Docker grader can produce a verdict.

## Choose the files and owner checks

Keep the original checkout, private state, plan, manual request, review and exported trees separate. The browser workflow works with real local files and does not depend on the workshop. It covers JavaScript ES modules plus HTML, CSS and JSON. Other languages, dependency installation, development servers, browser automation and unrestricted repository edits are outside this workflow.

Write a trusted [owner manifest](../schemas/app-owner.schema.json) outside the checkout. Include only shareable application files. The file names are relative to the selected directory. Use a unique task ID for each revision, including a revision with different tests. Each task needs at least one exported function call, at least one protected check and at least one ordinary check. Expected answers stay private. A manual reply can never provide checks or set a score.

For example, a parking calculator might have `src/rate.mjs` exporting `charge(minutes)` and an `index.html` containing `<output>Total</output>`. Adapt the scope, goal and checks to the actual application before opening it.

```json
{
  "schema": "kryzz.app/v2",
  "id": "parking",
  "split": "work",
  "goal": "Correct negative charges and show the currency.",
  "steps": ["Keep ordinary hourly billing.", "Preserve the output and add USD."],
  "tags": ["billing"],
  "files": ["src/rate.mjs", "index.html"],
  "editable": ["src/rate.mjs", "index.html"],
  "build": "esm-link",
  "checks": [
    {"kind":"call","file":"src/rate.mjs","name":"charge","args":[65],"expect":8,"id":"retained-rate","signal":"bounds","protected":true},
    {"kind":"call","file":"src/rate.mjs","name":"charge","args":[-120],"expect":0,"id":"nonnegative","signal":"bounds","protected":false},
    {"kind":"contains","file":"index.html","text":"<output>Total</output>","id":"markup","signal":"render","protected":true},
    {"kind":"contains","file":"index.html","text":"USD","id":"currency","signal":"render","protected":false}
  ]
}
```

List 1–32 files, at most 48 KiB each and 192 KiB together. Select up to 12 editable files. Supply UTF-8 text with final newlines. Frozen content uses LF. Do not select tests, credentials, configuration, package manifests or dependencies. The CLI rejects unsafe paths, links, ambiguous names and common credential patterns. Review the selection yourself because detection is heuristic.

## Confirm the scope

Run from a separate working directory. Use the same private home and project ID throughout. On Windows, use the matched executable by absolute path or `.\kryzz.exe` from its trusted installation. Replace the uppercase placeholders with the corresponding local values. Every output must be new and have an existing parent.

```sh
kryzz --json capabilities
kryzz --json storage
kryzz -p garage --json project open owner.json "PATH_TO_CHECKOUT"
kryzz -p garage --json project status
kryzz -p garage --json project plan --expect SCOPE_SHA256 --out plan
```

Inspect the owner file, the selected source and the returned [scope](../schemas/project.schema.json). Copy `scope_sha256` only after review. The digest binds the canonical owner checks, normalized source, source location, split and evaluator. The CLI records paths and hashes privately. The plan contains the selected working files and private owner checks. Do not share the plan. A changed source or owner blocks reuse. For a new revision, give the owner a new task ID and repeat selection.

## Prepare an API proposal

No Docker installation is needed to request a candidate and inspect a text diff. **Independent grading and approved export still require the pinned Docker runtime.** The [provider contract](PROVIDERS.md) lists the three fixed destinations, key references, supported parameters and rejection cases. API billing is separate from an OpenCode subscription.

Write one line of plain prose to `direction.txt`. Select a provider and exact model for this project. Replace `VENDOR/MODEL` with an available OpenRouter model you independently trust. To use DeepSeek or OpenAI, substitute `deepseek MODEL_ID` or `openai MODEL_ID`. The following commands have no network side effects.

```sh
kryzz --json providers --role build
kryzz -p garage --json app route build openrouter VENDOR/MODEL --seconds 60 --tokens 32000 --output 4096
kryzz -p garage --json app route critic rules
kryzz -p garage --json app route reviewer rules
kryzz -p garage --json project prompt plan --prompt-file direction.txt --max-calls 1 --seconds 120 --max-changed-bytes 65536 --out job
```

The route sets a 60-second total model deadline, a total token budget of 32,000 and an output limit of 4,096 per call in this example. The prompt sets a separate 120-second grading deadline and 65,536 replacement bytes. Choose `--max-calls 1` for a single proposal. Choose `2` only to authorize a proposal followed by a second call to the same model for a full revision. The second call resends the selected packet, the first validated answer and a fixed review instruction. The CLI never retries automatically.

1. Read `job/request.json` and `job/transport.json` locally. The latter is the exact first JSON request body, including the system message, all selected files, task, prompt and any individually selected skill material. Owner checks, saved notes and unselected files are excluded. Check the text for confidential data yourself. Secret detection is heuristic.
2. Check the provider, exact model, HTTPS destination, credential variable name and limits in `job/operator.json` against `direct` in the receipt. Verify `request_sha256` and `direct.first_request_sha256` against the two raw files. On Windows use `Get-FileHash -Algorithm SHA256 job/transport.json`. Do not edit the files. Changing the request requires a new job.
3. Supply the selected key only to the sending CLI process, for example through your secret manager. Confirm permission to share the data and accept any charges. Only then substitute the reviewed `direct.approval_sha256` below. The three switches separately consent to sharing, live requests and possible spending. Do not run this command for a dry run.

```sh
kryzz -p garage --json project send plan job --expect APPROVAL_SHA256 --allow-share --allow-live --allow-spend --out proposal
```

A successful send creates `proposal/answer.json`, `proposal/candidate.diff` and `proposal/receipt.json`. Inspect the [unverified receipt](../schemas/direct-proposal.schema.json) and read the patch as untrusted text. Do not run the answer or open it as an application. Without Docker, stop here. The grade and approval commands below use `proposal/answer.json` in place of `answer.json`. Check that the reviewed diff matches both the proposal and the independent report.

Use `project cancel JOB_ID` to withdraw a prepared, sending or pending ticket. Use `stop` to interrupt work from another process. A submitted call may have disclosed the packet and incurred charges. A reservation is recorded before dispatch. An interrupted, timed-out or rejected dispatch cannot be resent with that ticket. Inspect `app inspect JOB_ID` and the provider's usage statement before deciding whether to prepare a new job. Keep requests, transport files and answers in private storage.

## ChatGPT subscription through Codex

After `project plan`, select the [official Codex CLI handoff](CODEX.md). Review and approve the snapshot, quota and read-only restrictions for one submission. You operate your own authenticated CLI. After import, use `proposal/answer.json` as the answer in the grading step. This route requires no API credential.

## Interactive OpenCode subscription handoff

For a human-operated session choose `app route build manual` and the two rules roles. Add `--opencode` to the zero-call prompt below. The receipt displays `opencode` as a command for **you** to start in a separate, empty, trusted directory. Choose your authorized account and model interactively, check subscription limits and disable tools. After reviewing the packet, paste only `job/request.json`. Save the plain JSON answer locally as `answer.json`. Kryzz does not start OpenCode, inspect sign-in state, forward credentials or run its instructions. This handoff has no Kryzz API charges. Your external session may have costs.

## Issue one manual request

The default builder is manual. Both advisory roles use rules. Check `app routes` first if the project already has settings. Use `app route build manual`, `app route critic rules` and `app route reviewer rules` to explicitly select this combination. An interactive Alibaba preset is also accepted. Automatic roles block the manual route. There is no fallback.

Put one line of plain prose in `direction.txt`, up to 1,600 UTF-8 bytes. The CLI accepts `--message` instead, which exposes text in the process arguments. The direction becomes one extra public task step. It cannot change the private checks, source scope, approved budget or grader. No saved project notes are included.

```sh
kryzz -p garage --json project prompt plan --prompt-file direction.txt --max-calls 0 --seconds 120 --max-changed-bytes 65536 --out job
```

The time limit applies to grading, between 1 and 180 seconds. The byte limit counts complete normalized replacement files, between 1 and 196608 bytes. The manual workflow requires zero model calls. The one manual reply is represented by `profile.max_invocations` in the exchange. Kryzz cannot meter or revoke a copy submitted to an external service.

The default prompt contains no skill text. Repeat `--skill builtin/plan`, `--skill installed/ID` or `--skill learned/app/KEY` only for relevant selections. Installed and built-in entries must be enabled, and an app lesson must be active, evidence-verified and tag-matched. A reference is inert text. This workflow never executes its instructions or admits the assisted result to learning. Independent learning continues to use `app handoff`, `app check` or `app cycle` and the sealed validation and holdout gate.

Inspect `job/request.json` and compare its raw file hash to `request_sha256`. Only that file is intended for the operator who prepares the change. Keep `job/operator.json` local. The packet uses `kryzz.exchange/v2`. Its `reply_format` shows the actual one-use ticket. Return a [reply](../schemas/app-reply.schema.json) in `answer.json` containing the ticket and complete file replacements. Omit unchanged files. For the example above, a reply would look like this after replacing `JOB_ID` with the ticket.

```json
{
  "ticket": "JOB_ID",
  "changes": [
    {"path":"src/rate.mjs","content":"export function charge(minutes) {\n  return Math.max(0, Math.ceil(minutes / 60)) * 4;\n}\n"},
    {"path":"index.html","content":"<output>Total</output> USD\n"}
  ]
}
```

## Check, review and export

Use a trusted, already installed local Linux Node 24 image with `/usr/bin/prlimit` and `/usr/local/bin/node`. Inspect the image before binding. The CLI makes no pull. Missing Docker, an unexpected image or a failed resource proof blocks grading.

```sh
kryzz -p garage --json app validate-reply plan answer.json
kryzz -p garage --json app runtime --image TRUSTED_LOCAL_TAG
kryzz -p garage --json project check plan answer.json --out review
```

Validation alone gives no verdict and leaves the ticket pending. A complete grade consumes the ticket. A failed grade returns exit 1 and a review for diagnosis. Inspect `review/report.json`, `review/candidate.diff` and all files under `review/candidate/`. Confirm the expected check outcomes, the original task and the exact bytes in the diff. The report's `diff` is the lowercase SHA-256 of the raw patch. A pass only covers the selected checks. Give a separate approval only if the patch is appropriate.

```sh
kryzz -p garage --json project approve plan review --expect DIFF_SHA256 --out approved
kryzz -p garage --json project rollback plan RUN_ID --out restored
```

Approval revalidates the original scope, ticket, review, patch, candidate and verdict before writing a separate copy. Rollback exports the prior selected files to another fresh directory and updates the decision. Neither operation changes the original checkout or deletes previously exported copies. `RUN_ID` is the checked report's `id`.

A pending handoff can be withdrawn with `project cancel JOB_ID`. Use `kryzz -p garage stop` to interrupt active grading and block new work. Inspect `app status` before `resume`. A stop cannot revoke an external copy. A pending job survives an interrupted check until it is cancelled or consumed. A completed grade or sealed trial cannot be replayed. Never automatically retry an interrupted operation.
