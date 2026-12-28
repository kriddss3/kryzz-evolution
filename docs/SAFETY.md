# How learning is measured and bounded

## State transitions

```text
pin trusted suite -> generate function -> verify against private answers -> training summary
training summary -> draft skill and diff -> optional validation pilot
draft -> paired training + validation -> sealed final comparison -> eligible
eligible + human approval -> new version -> relevant retrieval on later runs
any loss, failed gate or human rejection -> closed proposal, active skill unchanged
rollback -> earlier approved pointer or inactive, history retained
```

1. The operator chooses a project and supplies the checks. Kryzz pins exact suite bytes, checker package sources and Python version. It rejects duplicate JSON keys, unknown fields, and reuse of a group, task id, source AST, normalized goal or identical input vector across splits within a project. These are mechanical checks. A human must screen semantic near-duplicates and biased examples. No private check or expected answer is sent in a generation prompt.
2. The isolated checker receives the candidate and positional inputs. The parent compares type-sensitive JSON outputs against trusted answers. A candidate cannot send a pass flag, patch a checker or register a command. Invalid syntax, unsupported operations, missing usage, timeouts or incomplete arms cannot earn a win.
3. A read-only function labels training results with coarse signals such as equality or whitespace runs. The reviewer sees only safe observations, provenance and a prior skill. A proposed tactic comes from a fixed table. A human can add reviewed advice. The reviewer never gets a tool handle, raw transcript or access to the validation and holdout checks.
4. Active skill retrieval needs a positive exact tag overlap. The separate reviewed GameKit search recognizes normalized tags and phrases. Higher overlap wins, followed by fewer extraneous tags and then key order. The entire serialized reference array must fit the context allowance. Kryzz budgets one byte per token of escaped JSON as a conservative proxy. This is independent of actual model token accounting.
5. A paired run freezes notes, active versions and configuration. It varies only the skill set. Both arms get the same public task and resource ceilings. Order alternates between tasks, each in a new directory. All protected tasks must pass with the candidate. A later suite must carry forward the exact protected validation tasks behind every active skill. Previously used final cases stay retired. Any lost individual check vetoes promotion, even when total passed tasks increase. The source training task must pass. Validation and final evaluation must **each** yield more fully passing tasks. A win without retrieving the candidate cannot qualify. The optional pilot is descriptive only.
6. The final set is marked spent in SQLite **before** running its first arm, including if interrupted. Reusing final input vectors in another final suite is blocked. Final labels in evidence are pseudonyms. No final outcome feeds back into skill generation. The operator can inspect outcomes, so testing a later claim requires genuinely new final tasks.
7. Approval rechecks state, version, configuration and evidence digests and changes a local pointer. No automatic production writes occur. A new note or skill version makes earlier proposals stale. Optimistic transactions fail on concurrent edits. If interrupted, inspect the proposal and reject the unfinished evaluation. A fresh proposal can use an unopened final split. Use a fresh experiment after a spent one.

The paired gate is a conservative engineering rule. It has no significance threshold and the included task sets are too small for statistical generalization. An identical prompt can still produce a different model answer. Use larger independent suites and preregistered criteria for substantive claims.

## Resource boundaries

| Control | Limit |
|---|---|
| Suite | 512,000 bytes, up to 24 tasks with 1–20 checks apiece |
| Candidate | 4,096 UTF-8 bytes, one plain function, at most 180 AST nodes |
| Worker | 256 evaluation visits per input, bounded scalars, strings, lists and JSON sizes |
| Worker process | Isolated Python with no site packages, 4 seconds per verification, 200,000 output bytes |
| Linux worker extras | 128 MiB address space, 2 CPU seconds, zero file output by resource limit |
| Generation | One invocation per arm, 90 seconds maximum per subprocess, 262,144 CLI output bytes |
| Job | 1–48 invocations and 1–1,800 wall seconds, default 180 seconds |
| Context | 16,384 prompt bytes, 512 reference bytes by default, at most 2,000 |
| Reported model tokens | Default 60,000 for the batch, maximum 500,000, checked after each completion |
| State | Six notes up to 240 UTF-8 bytes each and a 32 MB ledger cap per project |

Use `--max-calls`, `--seconds`, `--skill-tokens` and `--max-tokens` to lower budgets. The invocation cap counts CLI attempts, not internal provider retries. Manual generation time, tokens and price are external and unknown. The paired ledger records wall time for generation and checking separately, byte counts, reported input, output and cached input tokens, cost where known, hashes, skill versions, order, wins and regressions.

## Trust boundary

- Only operator-chosen tasks, source snippets and explicit reference imports enter the system. Review the goals, source and notes before any export or live request. The validator rejects common token patterns, private-key markers, credentials and unsafe prose. Pattern matching can miss unusual secrets. Do not provide confidential material. Your shell history, exported handoffs and external services are separate from the Kryzz ledger.
- Python syntax is interpreted through an explicit allowlist. The worker has no general Python evaluation primitive, arbitrary method dispatch, shell, import, I/O or network operations available to candidates. The trusted wrapper uses stdin/stdout and runs in a disposable directory with limited environment variables. Ordinary Windows and macOS runs rely on structural bounds and watchdogs. They do not receive Linux resource limits. A temporary directory alone is not an OS jail.
- The official CLI is optional and trusted. It runs separately from candidate checking. Use a dedicated environment with no production access if you enable it. The model receives only the selected task context. A reviewed GameKit pilot requires an additional explicit permission to send one reviewed skill and its limitations. Login and billing stay outside Kryzz. Unrecognized tools abort scoring, which cannot undo prior behavior of a compromised CLI.
- SQLite is local and unencrypted. Paths are selected by the operator. Use a private local directory with appropriate user permissions. The ledger contains project notes, concise skills, reviewed provenance, opaque digests and metrics. If imported, the complete approved card records are retained for inspection. It excludes raw code, test values, CLI logs and credentials. Demo files intentionally contain synthetic examples and diffs. Keep exported patches and manual exchange files private.
- The local owner controls the software, input files and database. Hashes detect accidental drift and bind runs to a checked configuration. They cannot protect against a malicious administrator, direct database edits, operator access to the original holdout file or copying the experiment into another project. Keep a private backup of the project folder with its matching original suite and interpreter version.
- No command updates the orchestrator, policies, evaluator, external services, repository, package installation or approved permissions. Only the explicitly requested new exports, project state and disposable files are written. There is no background scheduler.
