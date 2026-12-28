# Design provenance

Kryzz Evolution uses original Python code, synthetic tasks and original prose. It does not bundle Hermes, GEPA, DSPy, Codex binaries, or external benchmark datasets. The links below identify influences and interfaces. No source repository was cloned for this project.

| Source | Decision in Kryzz |
|---|---|
| [Hermes persistent memory](https://hermesagent.com/docs/user-guide/features/memory) | Bounded curated notes and a stable snapshot for each job. Kryzz scopes its own SQLite state to a chosen project. |
| [Hermes skills system](https://hermesagent.com/docs/user-guide/features/skills) | Retrieve compact procedural guidance on demand. Kryzz restricts learned edits to non-executable text and enumerated local transformations. |
| [Nous Research self-evolution toolkit](https://github.com/NousResearch/hermes-agent-self-evolution) | Keep training, validation and final tasks separate. Compare fixed arms and expose per-requirement losses, including protected regressions. The upstream research toolkit uses additional statistical methods. Kryzz uses a smaller deterministic gate and human approval. |
| [OpenAI, Testing Agent Skills Systematically with Evals](https://developers.openai.com/blog/eval-skills) | Define desired outcomes first, verify skill retrieval and artifacts independently, and distinguish quality from token and time costs. |
| [OpenAI non-interactive CLI](https://developers.openai.com/codex/noninteractive/) and [configuration reference](https://developers.openai.com/codex/config-reference/) | Structured output, ephemeral tasks, JSON event parsing, explicit read-only permissions, restricted authentication and disabled shell tools. |
| [CLI installation](https://developers.openai.com/codex/cli/), [authentication](https://developers.openai.com/codex/auth/) and [app-server account information](https://developers.openai.com/codex/app-server/) | Verify the installed client separately from the user's plan or a completed live model call. |

The [self-evolution toolkit license](https://github.com/NousResearch/hermes-agent-self-evolution/blob/main/LICENSE) is MIT, copyright 2026 Nous Research. It applies to their software. No upstream software or substantial excerpts are redistributed here. Codex is an optional external application subject to its own terms. No license for the user's project or proprietary data is implied. Each future seed record must carry its own independently reviewed provenance, licensing evidence and use restrictions.
