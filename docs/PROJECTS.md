# Work on one function at a time

Choose a private project id and a scratch folder. Keep your actual module in place. Use an explicitly chosen file with a plain basename such as `limits.py`. No project scan occurs.

## 1. Extract and register

```powershell
py -3 -m kryzz extract examples/limits.py eligible
```

This prints one JSON field named `source`. Review it for sensitivity. Insert it into a task such as the example below. Save UTF-8 JSON to `mine.json`. The file is your trusted test plan, maintained by you. A single training task is enough for checking, manual exchange and review. Promotion requires a larger plan. See [limits.json](../examples/limits.json) for a full example.

```json
{
  "schema": "kryzz.tasks/v1",
  "id": "my-scores-01",
  "tasks": [{
    "id": "eligible",
    "group": "admission-boundary",
    "split": "train",
    "protected": false,
    "tags": ["thresholds", "scores"],
    "goal": "Accept an exact threshold or any higher score.",
    "source": "def eligible(points, threshold):\n    return points > threshold\n",
    "checks": [
      {"args": [7, 7], "expect": true},
      {"args": [2, 6], "expect": false}
    ]
  }]
}
```

Use distinct task ids. A group represents the same bug family or a single originating incident. Keep related variants in one split. The first tag is the suggested skill key. Tags use lowercase letters, digits, periods, underscores or hyphens. A protected task is behavior that must pass after any proposed revision. Use a training example plus at least one protected and one ordinary task on **each** of validation and final holdout. Choose distinct inputs across splits. Keep task descriptions free of copied test cases and expected outputs. Set success conditions before trying a revision.

```powershell
py -3 -m kryzz -p my-scores task mine.json
py -3 -m kryzz -p my-scores run mine.json eligible
```

The registration pins file bytes, including line endings, and installed checker code and Python version. Keep the original file unchanged. For a new experiment give the suite a fresh id and new independent final inputs. Copy forward protected validation task objects from the suites behind all active versions. You may add more protected cases as separate tasks. Changing a frozen file or interpreter causes a refusal. No code or test vectors from the suite are copied to persistent memory.

## 2. Manual exchange with native Codex or another agent

```powershell
py -3 -m kryzz -p my-scores run mine.json eligible --backend manual --out request.json
Get-Content request.json
```

The request contains the task prompt, selected source and notes, retrieved skills, a one-use ticket and the required response shape. Inspect it before sharing. Use a fresh session with no access to the suite, project state or credentials. Give it just the prompt and response format. Use your chosen provider's own interface under its terms. There is no native Alibaba Token Plan integration or paid API fallback. A manually written answer works too.

Save exactly two fields as UTF-8 JSON in `answer.json`. Replace the sample ticket with the one issued by the command. The code is the whole corrected function. Omit fences, test reports and instructions.

```json
{
  "ticket": "m-yourticket",
  "code": "def eligible(points, threshold):\n    return points >= threshold\n"
}
```

```powershell
py -3 -m kryzz -p my-scores import result mine.json answer.json --against examples/limits.py --out candidate.diff
```

A mismatched suite, ticket, project, context or signature aborts. Success and ordinary check failures both consume a verified ticket. No score supplied by the external agent is accepted. Manual usage and generation time are recorded as unknown. The review command uses the verified run id. For example, use `review r-0123456789` in the project shell. If the reviewer has no specific rule, it asks for a human lesson.

## 3. Evaluate an improvement

Use `evolve FILE PROPOSAL` on a fully populated suite. By default, `repair` supports five bounded edits. Each selected skill is applied in retrieval order to the function syntax tree.

| Tactic | Operation |
|---|---|
| `inclusive` | Include equality in simple less-than and greater-than comparisons |
| `exclusive` | Remove equality from simple inclusive comparisons |
| `whitespace` | Convert a literal space replacement into a split and join with the original separator |
| `casefold` | Change a lowercase method call to case folding |
| `compact` | Remove whitespace between words. This is the deliberate bad proposal in the demo |

The non-executable `advice` type supports free-form model guidance. A custom observation cannot claim a local tactic's score. With no applicable rewrite the local backend effectively checks the original function. Formatting and comments can change under Python's AST printer. Review every diff. A useful finite set of examples cannot prove correctness or prevent a broadly tagged skill affecting another task. Narrow the tags and add protected cases.

## Supported Python subset

One top-level, undecorated, unannotated function with 1 to 6 plain parameters. Use short strings, finite numbers, booleans, null or small lists for checks. JSON comparisons are type-sensitive. The interpreter supports simple local assignments, return, if/else, conditional expressions, comparisons, boolean operators, arithmetic without exponentiation, list literals and indexing or slicing. Allowed calls are positional only.

- Built-ins include `min max abs round len sorted sum all any int float str bool`.
- String methods include `strip lstrip rstrip lower upper casefold split join replace startswith endswith removeprefix removesuffix find count isdigit isalpha title`.
- No imports, decorators, loops, nested functions, comprehensions, reflection, arbitrary attributes, bytecode execution, files or network. Remove function docstrings and standalone expressions from the selected source. Unsupported output aborts comparison.
- A `.diff` is a review artifact. With `--against`, unchanged source is checked and the diff uses the original module's line numbers. It contains zero context lines to exclude unrelated source. Without `--against`, it targets a standalone file named after the function. Apply the reviewed edit manually in your editor and run your own broader tests.
