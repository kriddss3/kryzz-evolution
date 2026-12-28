# Multi-file app workbench

Use this workflow for small, dependency-free browser apps with relative JavaScript modules and pure exports. The workshop is a five-file booking preview. It has an HTML page, stylesheet, event handler, quantity module and formatter. Every export goes to a **new directory**. The selected source stays untouched. Keep the software, state, plans, answers and exports outside the selected source tree and outside one another.

## Freeze the task before asking for a change

From the distribution root in PowerShell, run the commands below. Use `python3` on Linux. A private local project directory under `~/.kryzz-evolution` stores SQLite state. Set `KRYZZ_HOME` or pass global `--home PATH` to change it. Start with a fresh project id. Keep directories private and use the same Python patch version throughout.

```powershell
py -3 -m kryzz -p shop remember "Currency labels use two decimals."
py -3 -m kryzz -p shop app plan workshop/owner.json workshop/source --out plan
py -3 -m kryzz -p shop app request plan --out request.json
py -3 -m kryzz -p shop app status
```

For your own project, copy [the example manifest](../workshop/owner.json) into a private owner folder, edit its values and select your source root. The manifest is the allowlist. Do not give the agent access to that folder or your original checkout. Use a clean local tree with no other writers. No dependency resolution, repository scan, Git command or shell script is involved.

| Owner field | Required meaning |
|---|---|
| `schema`, `id`, `split` | `kryzz.app/v2`, fresh lowercase slug and one of `work`, `validation`, `holdout` |
| `goal`, `steps`, `tags` | Agent-visible requirements, 1–8 steps and 1–10 precise slug tags. The first tag names a lesson family. |
| `files`, `editable` | 1–32 chosen files, including a JavaScript module. Choose a writable subset of 1–12 **existing** files. Use forward slashes. |
| `build` | Only `esm-link`. Parse and resolve named imports of all selected JS modules. |
| `checks` | 2–24 checks. Include at least one call, one protected check and one ordinary check. Give each a unique lowercase `id`, a listed `file`, a Boolean `protected` and a `signal` from `bounds`, `input`, `integration`, `render`, `state`. |
| `kind: call` | Name a pure JS export in `name`. Set positional `args` and exact JSON `expect`. Use finite scalars or short arrays. Avoid floating point price comparisons. |
| `kind: contains` or `absent` | Set literal `text` in a selected file. Specify formatting constraints in the goal. This checks text only. |

Source formats are UTF-8 JS, MJS, HTML, CSS and JSON with a final newline. CRLF converts to LF. Limits are 48 KiB per file and 192 KiB overall. Use plain ASCII paths. Traversal, absolute paths, aliases, device names, links, junctions, extra files in a frozen tree and common credential patterns are rejected. Exclude all tests, secrets, permissions, build configuration, policies, lockfiles and package manifests. A conservative name filter backs up the owner's explicit selection. Review unfamiliar names yourself. The program cannot recognize every secret, policy or malicious behavior.

The plan folder holds canonical owner JSON and a source copy. The ledger pins normalized content, evaluator code and interpreter by SHA-256. A task id cannot be repurposed. Input vectors with the same export, identical sources and normalized goals cannot cross splits within a project. Near duplicates and semantic leakage require owner review. Never use an agent-facing goal, memory or skill to carry an answer key.

## Get a candidate

For the recommended OpenCode engine with separate critic and reviewer roles see [role routing](PROVIDERS.md). The stand-alone commands below are alternatives for independent exchanges. They do not use the saved cycle routes.

Inspect `request.json` before sharing it with one isolated agent. The packet contains instructions, a ticket, public requirements, selected source, project notes, relevant advice, a profile and a reply shape. Return only complete replacements for changed editable files. For example, the **shape only** of a response looks like this.

```json
{"ticket":"job-replace-this","changes":[{"path":"count.js","content":"export function seats() { return 0; }\n"}]}
```

Save the returned JSON as `reply.json`. The importer accepts no shell commands, supplied scores, raw patch syntax, deletes, new files, duplicated paths or extra fields. It computes its own unified diff. Each evaluated ticket is consumed. For a retry, create a new request. A changed context invalidates pending tickets.

**Optional live alternative.** Read [the CLI prerequisites](CODEX.md) first. Verify your own subscription, model, spending controls, data rights and installed sandbox. Run the following command only if you deliberately want to send the selected project context. It writes the structured **reply** directly. It makes at most one generation invocation, uses a 64 KiB prompt ceiling and allows up to 90 seconds. The reported token budget is enforced after completion. Provider retries, billing and data retention are external. A failed preflight has no paid fallback.

```powershell
$model = Read-Host "Model ID already covered by my allowance"
py -3 -m kryzz -p shop app request plan --allow-live --model $model --max-tokens 30000 --out reply.json
```

## Check and review

Install a trusted local Docker Engine with Linux containers. Use a trusted local Node 24 Linux image containing `/usr/bin/prlimit` and `/usr/local/bin/node`. For Docker Desktop on Windows use Linux mode. If you want to obtain the example image, use `docker pull node:24-bookworm` separately, inspect it and verify its origin. Kryzz never pulls. Choose `--image` for another approved local tag. The first passing runtime probe pins the actual image id and worker. Replacing the tag cannot change a frozen project.

```powershell
py -3 -m kryzz -p shop app runtime --image node:24-bookworm
py -3 -m kryzz -p shop app check plan reply.json --out review
Get-Content review/candidate.diff -Encoding UTF8
$r = Get-Content review/report.json -Raw -Encoding UTF8 | ConvertFrom-Json
py -3 -m kryzz -p shop app inspect $r.id
py -3 -m kryzz -p shop app review $r.id
```

The result is a per-check receipt, the selected candidate tree and a unified diff. An ordinary failed check exits 1 and keeps the review available. A blocked input or incomplete runtime exits 2. Review every line and dependency before opening or using exported code. An untrusted HTML or JS file can act outside the evaluator if you open it yourself. Only after a passing review, choose whether to export.

```powershell
py -3 -m kryzz -p shop app approve plan review --out accepted
py -3 -m kryzz -p shop app rollback plan $r.id --out restored
```

Approval checks the frozen plan, runtime pin, receipt, candidate and diff against the ledger. Rollback records the reversal and exports the prior snapshot separately. Neither command overwrites or deletes anything. For another feature, write a new manifest with a new id and freeze the approved selection as the next source. For an end-to-end demonstration with known failure, repair and rollback, pin a runtime in a **fresh** project and run `app demo workshop --out trial`.

## Improve a lesson

A read-only rule maps a failed check category or a successful work run to one of five advice templates. You can instead write a short observation using `app review RUN --lesson "Observation"`. This creates a proposed text diff linked to the receipt. It never makes that advice active. Inspect or close it with `app inspect LESSON` or `app reject LESSON`.

1. Prepare two independent, unseen owner manifests and separate sources. Use the same task tags as the lesson and splits `validation` and `holdout`. Include protected behavior. Freeze each with `app plan` into folders `val` and `final`. Only `work` tasks accept normal requests.
2. Run `app pair LESSON val final --out packets`. It freezes four ticketed, answer-free JSON packets. The two arms share sources, tasks, notes and profile. Only advice and ticket differ. Cases are reserved when exported. Keep the mapping private.
3. Give one JSON to each of four fresh isolated sessions. Use the same pinned model, effort, no tools, one attempt, up to 6,000 response tokens and 300 seconds each. Track settings and usage separately. Save exactly four unedited reply files in `answers`, each named after its original packet including `.json`. Do not retry or correct a failed submission.
4. Choose the scoring mode **before** running it. `app score PAIR val final answers` only measures. Append `--attest-matched --model MODEL` solely for a real proposed lesson when you can verify fresh matched sessions and budgets. Manual settings cannot be independently authenticated here. Unknown generation time, token usage and cost remain null. Both splits are scored from sealed answers. An interruption after sealing consumes the experiment.
5. Inspect `app inspect PAIR`. Each split must move from failing to fully passing, gain a check, lose none and pass all protected checks. Ties cannot promote. An attested eligible result still requires `app promote LESSON`. A built-in sample pair always remains diagnostic. The gate measures two specific tasks. It offers no statistical guarantee or protection for unlisted behavior.
6. Reopen the same project. Try `app skills`, `app search quantity,browser`, `app inspect quantity` and a request on another plan. Matching versions appear in the request receipt. Use `app revert quantity` to step back. In a different project, use `app request PLAN --from-project shop --out other.json` to explicitly borrow matching active advice in a local manual handoff. Notes from the source project stay there.

Advice has a 1,800-byte serialized ceiling. A reviewed skill card may be selected explicitly with `--card ID` only on a relevant local manual request. This suppresses notes and other advice. Inspection-only entries never enter requests. Card runs cannot generate lessons. No retrieved text is installed or executed.

## Trust and stop controls

- The owner controls the software, trusted image, daemon, filesystem, manifests and SQLite ledger. Keep them private and outside candidate control. No administrative tamper resistance or encryption is promised. The ledger stores approved notes, advice, imported records, hashes and results. Private exports contain source code. Never paste credentials, user records or production secrets.
- Each runtime probe, module build and behavioral call starts a disposable Linux container on the local Docker endpoint with a fixed entry point. No host mount, socket, expectation, shell or command from the candidate is supplied. The root filesystem is read-only. Networking and shared IPC are disabled. The process runs as UID 65534 with dropped capabilities, no new privileges and seccomp. Node permissions disable child processes, workers and filesystem writes. Node's VM is an additional module boundary. Docker supplies OS isolation.
- Hard process limits are 4 CPU seconds, 768 MiB address space, 16 processes, 64 file descriptors, 0 file and core output bytes, with 48 MiB Node old space. Limits are verified inside the worker before input. These are process limits rather than aggregate cgroup quotas. The host caps a container at 10 wall seconds and 64 KiB stdout, an app check at 180 seconds and scoring at 300 seconds. Timeout triggers forced cleanup. No host fallback exists if Docker, image or proof fails.
- The host compares observations against owner answers. Only relative static ESM links and named pure exports are executed. HTML and CSS are inspected as literal text. There is no browser, visual, accessibility-tree, general bundler, package-manager or arbitrary test-script execution. Passing examples do not prove safety or complete UI correctness.
- Press Ctrl+C or run `py -3 -m kryzz -p shop stop` from a second terminal. Inspect `app status`, then use `resume` if appropriate. A project stop marker does not control external sessions. There is no scheduler, automatic merge, deployment, push or model training.
