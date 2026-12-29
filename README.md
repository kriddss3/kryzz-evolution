# Kryzz Evolution

**[One-command Windows CLI + desktop install (stable)](INSTALL.md)** · **[Latest verified release](https://github.com/kriddss3/kryzz-evolution/releases/latest)**

Current stable: **1.2.0**. Install the CLI and desktop together and update with `kryzz update`. The stable release source is maintained on the reviewed release branch; the source and examples below describe historical development prototypes, not the stable Windows installer.

A local coding workbench that remembers useful changes. Freeze the source you want to change, ask a coding agent for a patch and check the result against requirements you own. A lesson becomes active only after a paired comparison and approval. Later requests retrieve relevant approved guidance. Model weights stay unchanged.

## Historical 0.4 source prototype

**Version 0.4.0** supports small browser apps made of JavaScript modules, HTML, CSS and JSON, plus a bounded Python function workflow. The repository includes original synthetic examples. There are no runtime package dependencies, credentials, background jobs or automatic pushes.

## What changed in 0.4

- [Native OpenCode](docs/NATIVE.md) runs a bounded editing session in a disposable Linux container. Start with the real CLI and synthetic replies using `app native-demo`. Live tool use requires an explicit API route, spending consent and verified container quotas.
- [Parallel search](docs/PARALLEL.md) is operator-controlled. Preview a public web query or image-reference query offline. An image link carries no reuse license. No downloads or vision inference occur.
- [Portable contracts](docs/CONTRACTS.md) describe the event cursor, exact review artifacts and deterministic replay vectors for other clients.
- Install this CLI alongside the 0.3 desktop and keep that application's paired core intact. This archive contains no Rust crates, desktop binary or joint installer.

```powershell
py -3 -m kryzz demo
py -3 -m kryzz providers --via native
py -3 -m kryzz research images --objective "Find industrial panel references" --query "monochrome control panel" --dry-run
```

These commands need Python 3.11+ and SQLite. They use zero model and search calls. On Linux or macOS substitute `python3` for `py -3`.

## Structured OpenCode alternative

The recommended builder is the official **OpenCode v2** CLI. Kryzz Evolution is an independent project unaffiliated with OpenCode. Its job is to select context, constrain edits, check outcomes and remember proven lessons. [The provider guide](docs/PROVIDERS.md) covers local models, OrcaRouter, OpenRouter, Codex, Claude Code and manual exchange.

```powershell
py -3 -m kryzz -p studio app route build opencode local/qwen3-coder
py -3 -m kryzz -p studio app route critic rules
py -3 -m kryzz -p studio app route reviewer rules
py -3 -m kryzz -p studio app panel
```

These are configuration commands. Use your actual local model id. To launch the engine after preparing the plan and Docker runtime below, explicitly choose `py -3 -m kryzz -p studio app cycle plan --out round1 --allow-live --max-calls 1`. Review the resulting `round1/review/candidate.diff` and receipt. The critic and reviewer can each run on a different provider. The verifier stays independent.

## Historical prototype terminal and desktop

For the historical prototype, run `kryzz` for the terminal. With the compatible Rust companion installed, `kryzz desktop --check` verifies its location and reads the optional version marker. Use `kryzz desktop` to open it. See [desktop compatibility](docs/DESKTOP.md) before using the launcher. The native binary and installer are separate from this CLI release.

## Choose a provider

Version 0.4 retains **DeepSeek and 30 more API services** for build, critique and lesson review. Try `py -3 -m kryzz providers deepseek` or `py -3 -m kryzz providers --new`. In `setup`, type `?kimi` or `?deepseek` to search. The [provider matrix](docs/PROVIDER_MATRIX.md) lists the official contracts, account requirements and limits. All new routes were tested with simulated replies. Live model availability and billing remain unverified.

To configure a builder without making a request, use the following commands. Use an exact chat model ID your DeepSeek account exposes. A paid cycle requires separate authorization. [The role guide](docs/PROVIDERS.md) shows how to set budgets and mix OpenCode with other services.

```powershell
$model = Read-Host "Exact DeepSeek model ID"
py -3 -m kryzz -p studio app route build opencode "deepseek/$model"
py -3 -m kryzz -p studio app routes
```

## First run

Keep older pinned projects with their original version. Use fresh project IDs for new plans. From the source root with CPython 3.11 or newer and SQLite, run the Python fixture. It needs no account, network, Docker or package installation. On Linux and macOS use `python3` in place of `py -3`.

```powershell
py -3 -m kryzz demo
py -3 -m kryzz -p studio shell
```

The deterministic demo fails a label task, rejects a harmful proposal, compares a better technique on separate tasks, promotes it in the demo project and starts a new process to verify reuse. In the monochrome terminal, try `?` for the palette, `setup` to select a role, `routes` to inspect, `view` to refresh and `exit` to leave. Use `app panel --watch 60` for bounded status updates or `app panel --ascii` for plain output. The terminal respects `NO_COLOR`.

## Try the five-file web app

The ceramics workshop has a broken booking preview. You decide which files can be edited and keep the acceptance checks off the agent's machine. Use new output names and keep your output private.

```powershell
py -3 -m kryzz -p studio remember "Keep the preview accessible by keyboard."
py -3 -m kryzz -p studio app plan workshop/owner.json workshop/source --out plan
py -3 -m kryzz -p studio app request plan --out request.json
```

Inspect the packet before handing it to a separate session. Save the returned JSON as `reply.json`. See [the app guide](docs/APPS.md) for the exact response format and manual benchmark workflow.

Grading requires a trusted local Linux Docker runtime and compatible Node 24 image. On Windows use Docker Desktop with Linux containers. The example tag must already be present. Kryzz never pulls dependencies or falls back to running generated JavaScript on your host.

```powershell
py -3 -m kryzz -p studio app runtime --image node:24-bookworm
py -3 -m kryzz -p studio app check plan reply.json --out review
Get-Content review/candidate.diff -Encoding UTF8
```

For a self-contained rehearsal **without a model**, use a different fresh project. This command runs two handwritten patches through Docker, proposes advice, exports the passing copy, then exports the previous selection to demonstrate rollback. The input files remain untouched.

```powershell
py -3 -m kryzz -p rehearsal app runtime --image node:24-bookworm
py -3 -m kryzz -p rehearsal app demo workshop --out trial
py -3 -m kryzz -p rehearsal app status
```

## Build and test

To install from source offline, use a build environment with setuptools 77.0.3+ and wheel already present. The wheel installs the `kryzz` command. Keep the examples in this source folder for practice. Tests run directly from source.

```powershell
py -3 -m pip wheel --no-index --no-deps --no-build-isolation --wheel-dir dist .
py -3 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --no-index --no-deps dist/kryzz_evolution-0.4.0-py3-none-any.whl
py -3 -m unittest discover -s tests -v
```

To opt into five Docker integration tests, set `$env:KRYZZ_TEST_IMAGE = "node:24-bookworm"` first. To include the sixth test, also set `$env:KRYZZ_NATIVE_IMAGE = "kryzz-native:local"` with a trusted [native engine image](docs/NATIVE.md). Read [verification and limitations](VERIFICATION.md). Docker is the execution boundary. The bundled browser example is tested through module linking, pure functions and text checks. No browser session is implied.

## Learn and inspect

- [App tasks, blind comparisons, controls and explicit skill reuse](docs/APPS.md)
- [Python function demo](docs/FUNCTIONS.md), [manual exchange](docs/PROJECTS.md) and [evaluation safeguards](docs/SAFETY.md)
- [Optional signed-in Codex CLI](docs/CODEX.md). The default remains offline. No API-key fallback is provided.
- [Generic reference imports](docs/GENERIC.md) and [reference schema](docs/reference.schema.json)
- [Sources and attribution](docs/SOURCES.md)

For an additional pinned, synthetic card example, run `py -3 -m kryzz -p cards import gamekit examples/synthetic-cards.jsonl` followed by `py -3 -m kryzz -p cards search --gamekit quantity`. This demonstrates the [reviewed card format](docs/seed.schema.json). The invalid-domain URLs, zero revision and example provenance are placeholders for a self-contained format test. This importer only recognizes the exact bundled sample. Use the generic reference interface with an independently trusted pin for your own reviewed records. Importing data never activates a skill.

## License

Kryzz Evolution's original public software is licensed under the [Apache License, Version 2.0](LICENSE). The wheel carries the same license text and the SPDX expression `Apache-2.0`. External applications, dependencies, runtimes, input projects, personal state, imported records, external artwork and other third-party material retain their own terms. Preserve their licenses and notices in any combined distribution. See [sources and attribution](docs/SOURCES.md).
