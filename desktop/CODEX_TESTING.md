# Desktop verification for 0.4.0-rust.5

**Private owner test.** The tested route prepares a selected browser project for one user-operated Codex CLI turn. It imports a reviewed reply and runs independent checks. Kryzz does not sign in or submit to Codex. No live account, subscription turn, API call to an external provider or native Windows session was tested. Eligibility, quota, charges and model availability remain unknown.

This source update applies to the reviewed .4 desktop with `desktop/MANIFEST.sha256` digest `996eed8eecc9d577044dabdc656eb5558d5c1fc0a8e268a84b8563a428c34162`. Keep the separate sibling skills crate. The matching CLI source ZIP has SHA-256 `45818ea99cf35342aa260edf2e11c21eff8932b6bf40b8c58492a874a726dd15`. No CLI, skills, native engine, installer or user profile change is included in the desktop overlay. [Previous verification](PROJECT_TESTING.md) covers .4 only.

## What ran

| Scope | Observed result |
| --- | --- |
| Desktop | 84 Linux x86-64 release tests passed with no failures, including five Codex tests. One separate loopback test was filtered out. Project tests used the stock .5 CLI. Older harness tests used their own matching versions. |
| Subscription handoff | A disposable Rust status stub exercised signed-out, unsupported or incorrect login and simulated ChatGPT access. Real egui controls, workers and the CLI prepared a ticket, rechecked status, authorized a local packet in the isolated test, reviewed an answer and imported it. No external model was invoked. |
| Independent verification | Three selected files with two editable, one excluded sentinel, a plain-language cost calculation and a USD label. The reply produced an unverified two-file diff. Docker passed all four checks for build, protected behavior, negative values and currency. Approved export and rollback created separate copies. |
| Negative cases | Login drift, missing approvals, damaged or expired receipts, file changes after review, tool events, repeated use and cancellation were tested. A syntactically valid wrong calculation failed independent checks and could not be exported. |
| Direct API regression | A separate test run passed six scripted local HTTPS cases covering OpenRouter, DeepSeek and OpenAI responses, rejection, delay, malformed content and verification failure. Only the temporary test builds used a loopback transport, test certificate, synthetic token and corresponding test pin. They are absent from the pairs. |
| Desktop launch | The stock Linux launcher accepted its sibling pair and the GUI stayed up on a private X11 display through the three-second smoke check. Real Linux windows were inspected at 1320 × 826 and 980 × 700. The shared-screen exercise prepared and withdrew a synthetic ticket without releasing it. |
| State | All eleven captured hashes matched before and after the smoke test, including six legacy files with SQLite state, the private plan and four project files. No migration occurred. |
| Build | Rust 1.91.1, eframe 0.32.3, release builds, formatting and Clippy with warnings denied on Linux and the Windows x64 GNU/LLVM target. Four staging tests passed. Executable types, notice inventories, both pairs and file digests were checked. |
| Windows packaging | Linux PowerShell 7.4.19 parsed the payload and smoke script. A modified ZIP was rejected before extraction. Two fresh paths with spaces received the same 25 files and retained seeded legacy binaries and data. The test substituted the profile path and stopped before process launch. Windows CMD, Windows PowerShell 5.1, NTFS protections, graphics, Docker Desktop and actual Windows binaries remain untested. |

## Provider selection

The raw .5 CLI handoff arguments set a model and sandbox. A custom default provider can still apply. The desktop validates this receipt and **shows** two additional session settings, `-c 'model_provider="openai"'` and `-c 'forced_login_method="chatgpt"'`. It never executes that command. A test compared all 21 generated arguments against a mock configuration with an Alibaba default and API login. The raw arguments retained the mock defaults. The augmented arguments selected OpenAI and ChatGPT in the simulation and preserved the original file. The simulator flagged both OpenAI and ChatGPT URL overrides as unsafe. This test does not inspect or certify a real configuration.

The user must check the route before authorizing. With a custom default, use a fresh private `CODEX_HOME` and an empty working directory in a separate terminal. Leave the default profile alone. Confirm the provider, endpoints, account, workspace, exact model, allowance and restrictions in the official CLI and effective configuration. Stop on custom redirects, API-key login, forced routing, active integrations or uncertainty. Four unchecked controls cover official routing, data sharing, quota and the sandbox. A login probe alone cannot establish any of these. See the [project guide](PROJECTS.md#codex-with-chatgpt) and the official [configuration reference](https://developers.openai.com/codex/config-reference/), [precedence](https://developers.openai.com/codex/config-basic/), [overrides](https://developers.openai.com/codex/config-advanced/), [session diagnostics](https://developers.openai.com/codex/cli/slash-commands/) and [authentication](https://developers.openai.com/codex/auth/).

## Reproduce the isolated handoff tests on Linux

Use the reviewed CLI digest below, a trusted local Docker engine with the resource controls described in [Projects](PROJECTS.md), a preloaded Node 24 verifier image, an offline Rust dependency cache and a private temporary directory. Set `PROJECT_CLI` to the reviewed absolute path, `CORE_SOURCE` to the corresponding extracted `rust-core` directory and `LOCAL_NODE_IMAGE` to the verified local tag. From `desktop/` run

```bash
set -eu
unset CODEX_HOME OPENROUTER_API_KEY DEEPSEEK_API_KEY OPENAI_API_KEY
work=$(mktemp -d)
rustc --edition=2021 "$CORE_SOURCE/tests/codex_probe.rs" -o "$work/codex"
export KRYZZ_TEST_CODEX_PROBE="$work/codex"
export KRYZZ_TEST_CODEX_PROBE_SHA256="$(sha256sum "$work/codex" | cut -d' ' -f1)"
export KRYZZ_TEST_PROJECT_CLI="$PROJECT_CLI"
export KRYZZ_TEST_DOCKER_IMAGE="$LOCAL_NODE_IMAGE"
cargo test --offline --locked --release codex_ -- --include-ignored
```

The compiled probe is a local test double. Never point these tests at a real account client. The test image used here had digest `sha256:2375986e744fec94ee06da8e6978245a26807ca5916f2c78ec4291f312e53184`. No image is bundled. See [staging and owner test instructions](project-package/README.md). The owner ZIP uses a fresh directory with its own `.kryzz-native`, leaving v0.3, PATH and normal storage separate. The binaries are unsigned and the portable test does not authorize a release.

## Reviewed private builds

| SHA-256 input | Linux x86-64 | Windows x64 |
| --- | --- | --- |
| CLI | `849f0597462f03462feb901ed4571d014f5b82ecccb894f3021023e0983f1cb7` | `456f046337ad9d36df04048049025fd58acd254bea00c135f1ca56eaec350cb9` |
| GUI | `35dc84ea1b30e204d296118ba553e19a110b44166abc381bb4b931792d4e185e` | `1c6a59004857bfc5821c4a3dd455a8ec3b2404c2598020e140fb7c3ee44e6c43` |
| Pair file | `14314e58d1581fd264ec8307ebe3b9f690d333fd8a4dad2f751901e1196c247f` | `09b81b8292aa6679f6a1450859d76fddb8b8466abc134c2769afec67202ca381` |
| Staged inventory | `50245c9fb51c8016c3ba56388b0358ae3d5e2c9d1804140e85c3b1a4d0cd4cf1` | `68a7e7a312e27d0b83c7d8f65648a292dc59fb7f266f057280330ce8de8fb989` |

The separate Windows ZIP digest is `5daaa1314811376e5bb22c3a933d2da362bbdc76ec39112a617391f55847de2c`. Check it against an independent trusted delivery record. No package is distributed by this source tree.
