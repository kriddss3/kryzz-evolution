# Python function workflow

Use the commands from the package root. See [app tasks](APPS.md) for multi-file work.

## What the first run proves

1. The deterministic fixture adds trimming to a label function. The worker passes a normal label but catches a repeated separator.
2. A read-only reviewer identifies the whitespace pattern from the failing checks. An intentionally harmful alternative drops separators and loses a protected task. The gate rejects it without opening the final split.
3. The useful proposal learns to split words before joining. The gate replays both versions on identical tasks and requires strict gains plus no lost checks on validation and on one final holdout. A passing proposal becomes eligible.
4. The demonstration promotes version 1, starts a separate Python process, verifies the corrected patch and reuses the skill on a different kiosk task. Inspect the generated `first.diff`, `retry.diff` and `kiosk.diff` in the printed local folder.

This measures the effect of adding an instruction and a bounded rewrite to a deterministic program. It does not establish an improvement in Codex performance. Model parameters are unchanged.

## Try a second problem with no model

Use a fresh project. In PowerShell, keep the project option **before** the command. The first `run` intentionally exits with code 1 because the exact threshold fails. The JSON result still contains a verified run id. The next commands use that id and the proposal id automatically.

```powershell
py -3 -m kryzz -p scoring task examples/limits.json
py -3 -m kryzz -p scoring remember "Scores allow an exact match at the threshold."
$r = py -3 -m kryzz -p scoring --json run examples/limits.json eligible | ConvertFrom-Json
$p = py -3 -m kryzz -p scoring --json review $r.id | ConvertFrom-Json
$p.diff
py -3 -m kryzz -p scoring evolve examples/limits.json $p.id
py -3 -m kryzz -p scoring inspect $p.id
```

Inspect the diff and the paired evidence. If you agree with the proposed rule, approve it and get a patch against the example module.

```powershell
py -3 -m kryzz -p scoring approve $p.id
py -3 -m kryzz -p scoring run examples/limits.json eligible --against examples/limits.py --out corrected.diff
Get-Content corrected.diff
py -3 -m kryzz -p scoring search thresholds
py -3 -m kryzz -p scoring status
```

Close the terminal and reopen it in the same folder. `py -3 -m kryzz -p scoring run examples/limits.json eligible` should show `thresholds@1`. Try `py -3 -m kryzz -p scoring rollback thresholds` to deactivate it. The next run again catches the equality bug. The approved history remains available via `inspect thresholds`. Use a fresh evaluation suite for a later revision.

### How to use this on real work

Read [Project tasks and manual exchange](PROJECTS.md). Extract a function from your module, write a trusted suite with independent cases, register it, and choose the execution backend. The default local backend can apply approved edits to common equality and string-normalization errors. For a new problem, use an explicit manual handoff or the optional signed-in Codex CLI. Every candidate passes through the same bounded checker. The program exports a unified diff only when asked. Review the proposed lines in your editor before applying them.

This workflow works on **one pure Python function per task**. Its interpreter supports the documented subset. Whole repository builds, arbitrary local test commands, shell access and remote deployment are outside its scope.

| Backend | What generates the candidate | Use |
|---|---|---|
| `repair` (default) | Local AST transformations selected by relevant approved skills | Offline replay and small project repairs |
| `fixture` | Deliberately imperfect label normalizer and the same bounded transformations | Synthetic demonstration only |
| `manual` | A human or an agent you choose returns the exact ticket and function | Native Codex, another agent, or a handwritten solution |
| `codex` | Official CLI with existing ChatGPT sign-in and explicit live permission | Optional real model generation and paired comparison |

Manual answers can provide real verified training data. Manual arms cannot certify equal generation settings, so the promotion gate only runs with a controlled backend. Free-form advice and generic reference candidates require the text-aware Codex backend for promotion. Reviewed GameKit records have no promotion path. The program never installs external scripts.

## Controls and evidence

- Use `--project` or `-p` consistently. Choose a unique lowercase id for each project. State is under `~/.kryzz-evolution/project-NAME`. Override it with `KRYZZ_HOME` or the global `--home PATH`. Keep this private, outside shared or synced repositories.
- `status` lists recent events. `skills` shows active skills and counts of prior versions. `search text` retrieves matching active references. `inspect ID` shows the evidence, diff or history. Add `--json` before a command for structured results.
- `review RUN --lesson "Short operator observation"` or `review RUN --tactic inclusive` can propose an alternative. Use `--key NAME` to revise a specific skill. `reject PROPOSAL` closes a pending or interrupted proposal. `rollback NAME --to 0` disables a skill.
- `remember "Short convention"` adds a project note. `forget 1` removes the first one. Notes are included in future prompts. An edited context invalidates pending comparisons.
- Press **Ctrl+C** or issue `py -3 -m kryzz -p scoring stop` in another terminal for that project. Inspect `status` and use `resume` to clear the stop marker. A stopped comparison cannot promote. Interruptions after opening the final holdout consume it.
- Exit 0 means the command completed, 1 means a verified failure or rejected gate, 2 means blocked or invalid input, and 130 means interrupted. Errors suppress raw inputs. For syntax use `COMMAND --help`.
- The defaults are local. No pushes, installs of external skills, autonomous jobs, or credential handling are performed. Keep secrets out of all inputs, even on your own machine.

## Further reading

- [Real projects, source extraction, checks and manual result format](PROJECTS.md)
- [Signed-in Codex and an optional four-pair pilot](CODEX.md)
- [Evidence, resource limits and trust boundaries](SAFETY.md)
- [Generic JSONL import contract](GENERIC.md) and [record schema](reference.schema.json)
- [Sources and design choices](SOURCES.md)
