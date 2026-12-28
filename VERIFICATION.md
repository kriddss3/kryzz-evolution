# Verification and limits · 0.4.0

The public CLI is an independent package with synthetic examples. A clean Linux CPython 3.12.14 environment installed its wheel offline. Both installed entry points and the bare terminal were checked outside the source tree.

**175 tests passed, zero failures or skips** with two trusted local Linux images. Without Docker, 169 portable tests run and six integrations skip. The source includes all fixtures. See the [README](README.md) and [native engine guide](docs/NATIVE.md) for setup.

| Path | Evidence |
| --- | --- |
| OpenCode native | Real Linux OpenCode v2.6.7 in a disposable, network-disabled container. Six synthetic model turns produced five tool events and three changed files. Independent Docker grading passed 8/8. Approval and rollback preserved the original bytes. |
| Live isolation | The host did not enforce the requested cgroup v2 limits. Both stored-pin and in-session checks block live tool runs without proof. Only the hash-pinned, read-only-input workshop used the fixture allowance. No live account or API request was involved. |
| Model protocols | Mock HTTPS replay for DeepSeek, OpenAI and Groq native routes. Structured routes retain simulated coverage for the 31-service expansion, CLI doubles, role selection, no fallback and separate limits. No provider access, price, model availability, subscription or live tool quality was verified. |
| Parallel | Seven offline tests cover exact web and image requests, previews, filters, credentials, authorization, unsafe replies and receipts. No actual searches or image downloads. |
| Independent grading | The five-file web workshop's two handwritten patches scored 6/8 and 8/8. Isolation tests cover module access, protected checks, evidence validation and rejection. The rule-based advisory path produces a pending proposal, without automatic promotion. |
| Python learning fixture | Validation and final each went from 1/3 to 3/3 tasks passing. A harmful proposal was rejected and the approved rule reused by a separate process. These are synthetic outcomes. Model weights did not change. |
| Desktop | Side-by-side compatibility with the older paired core was checked using version metadata, the older Python source and benign launcher fixtures. No GUI, Windows installer or Rust code was changed or tested here. Keep desktop 0.3 on its matching core. |

Docker Engine 29.9.2 used locally assembled images with Node 24.22.3 and prlimit for grading and Python 3.13 plus OpenCode for native work. Real process, file, time, identity, seccomp, capability and network restrictions applied. The suggested stock tags, illustrative Dockerfile, Windows and macOS were not exercised. Supported app tasks use selected dependency-free ES modules, HTML, CSS and JSON. The verifier checks linking, pure functions and text. It does not render a browser or run arbitrary project scripts.

This is a bounded CLI integration with no performance claim. Threat assumptions include a trusted local operating system, runtime images, installed software and owner checks. Never include secrets or production access. Filters can miss unexpected material. Keep state, reviews and selected source private. See [portable contracts](docs/CONTRACTS.md), [provider matrix](docs/PROVIDER_MATRIX.md), [desktop compatibility](docs/DESKTOP.md) and [provenance](docs/SOURCES.md).

The [Apache-2.0 license](LICENSE) covers the project's original public software. The wheel includes the same license text. External runtimes, tools, services and third-party material retain their own terms.
