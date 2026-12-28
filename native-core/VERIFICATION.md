# Kryzz native engine · 0.4.0 verification

**41 tests passed, 0 failed, 0 ignored** on Linux x86-64 with all Docker cases enabled. The default Linux test selection has 37 local tests and four opt-in Docker cases. Formatting and locked offline Clippy for all targets passed with warnings denied. The engine and worker are separate Rust binaries. The builder image needed no Python or Node runtime.

| Exercise | Observed result |
| --- | --- |
| Pure Rust replay | Two synthetic turns, one write, exact portable reply, zero external calls |
| Real OpenCode 2.6.7 workshop | Six turns from handwritten replies. Five tools ran successfully. Three files changed. The stream delivered 21 incremental events and one final object. |
| Independent Docker verifier | The pinned broken candidate passed 6/8. Capacity and total failed. The scripted repair passed 8/8. Neither candidate received approval. |
| Stop during a real OpenCode turn | SIGTERM after the first request event returned 130 without a candidate. No session containers remained after verification. |
| Sandbox guards | Mismatched worker pin refused. Real input refused before dispatch with `live_requires_cgroup_v2`, zero attempts and no candidate. |
| Parallel web and images | Both dry-run request bodies matched the public vectors. Mocked response filtering and receipt revalidation passed. |
| DeepSeek, OpenAI and Groq | Offline checks of fixed endpoints, headers, model selection, protocol, budgets and refusal behavior. No live API validation. |

The host, worker and entry-point suites contain 29, 3 and 9 tests respectively. See [exact test names](evidence/tests.txt) and [machine-readable measurements](evidence/verification.json). These summaries omit raw traces and project state. The real CLI executed a line count, read and edit on `count.js`, then writes to `view.js` and `index.html`. SHA-256 of the exact UTF-8 diff was `f420c88f640fc5e8918d5368af9231db696556c5d2871dbc0bcb96c0c610f69f`.

## Tested configuration

- GNU/Linux x86-64, Rust 1.101.0, Docker Engine 29.9.2, separate Node 24.22.3 verifier, locally prepared minimal Linux worker base with glibc, libgcc, POSIX shell and wc. The official OpenCode executable used here had SHA-256 `e92f7128630d206bd32ae5a8e9adfed106b1c97082ffdc591e742ae6a396d34f`. Verify binaries independently. The example image IDs in the evidence apply only to that installation.
- This Docker environment could not prove all cgroup v2 limits. The fixed demonstration is the only OpenCode task allowed here. A real run requires a trusted local Docker daemon, Linux containers with effective memory at most 1 GiB, at most two CPUs and 150 PIDs, both runtime pins, all remaining probe checks, an approved snapshot, selected direct API account, explicit model and per-invocation authorization. A successful resource probe does not establish API access.
- No paid model or search requests, subscription reuse, remote publication, production edits, live-provider claims, Windows or macOS execution, installer verification or model-quality benchmark. The measured difference between the two fixed candidates validates the independent grader. Scripted replies supply the known repair. It is no evidence of model learning.
- Real project grading, persistent state, role selection, approval, learning and rollback stay with the owning core. The helper returns a candidate only. It supplies no alert, vote or other signal that can replace a trusted grade. Live model access and real GUI integration remain untested.

## Reproduce

Use the [quickstart](README.md) to build the separate Linux images and run the exact four opt-in tests with the rest of the release suite. The [integration guide](INTEGRATION.md) describes how to recognize each outcome and where the parent must verify results. All source changes belong under `native-core/`. The reference contracts, vectors, workshop files and Apache license are based on public commit `aa5305181afe6a7db8629891cf7e0b50f15a98b0`. The verifier is the corresponding project-owned script extracted from the reference runtime. OpenCode, Node, Docker, third-party images, personal data and private skills are excluded.
