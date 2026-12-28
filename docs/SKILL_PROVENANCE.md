# Built-in skill provenance

The catalog at `skills-core/data/catalog.json` contains 11 built-in checklists. Their 77 steps are plain text. The catalog contains no executable scripts, command registrations, network endpoints or access grants. Personal additions are outside this catalog.

## Kryzz originals

Six original checklists use the project’s existing Apache-2.0 terms and version `1.0.0`. They have the source `Kryzz`, the pin `bundled` and empty upstream paths and digests.

- `plan` — Plan a change
- `skill-maker` — Make and evaluate a skill
- `root-cause-debug` — Find the root cause
- `test-verification` — Verify a change
- `source-review` — Review source changes
- `visual-quality` — Review visual quality

## Edited MIT checklists

Each adaptation identifies the primary source file at a fixed commit. The version records the upstream plugin or package release. The installed checklist is an editorial adaptation. Its body differs from the upstream file.

The `upstream_sha256` value covers the raw bytes of the pinned source before editing, including the original line endings. Each retrieved file was checked against its Git blob ID before computing SHA-256. The source files were read as text. No upstream setup commands, scripts, tool permissions or automatic activation rules were imported.

### wshobson/agents

Commit [`6bd882757248cbe78282d8625b61fec169bf3045`](https://github.com/wshobson/agents/commit/6bd882757248cbe78282d8625b61fec169bf3045). The marketplace entry for the reverse-engineering plugin identifies version `1.0.2`.

The adaptation covers authorized, read-only inspection of a local build for compatibility, provenance and maintenance. It limits evidence to static metadata, public interfaces and supporting build records. It excludes execution of the artifact and handling of protected content.

| Use | Pinned file | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| `static-reverse-engineering` | [`plugins/reverse-engineering/skills/binary-analysis-patterns/SKILL.md`](https://github.com/wshobson/agents/blob/6bd882757248cbe78282d8625b61fec169bf3045/plugins/reverse-engineering/skills/binary-analysis-patterns/SKILL.md) | 7856 | `895c49228f3ed1213f4d72c906fef793cba7c0eb81c704b833df3c8c8438b4e7` |
| Plugin metadata | [`.claude-plugin/marketplace.json`](https://github.com/wshobson/agents/blob/6bd882757248cbe78282d8625b61fec169bf3045/.claude-plugin/marketplace.json) | 46662 | `aaa07c3b8709d70d689713e95dab88a27a5266602f224466dbd777b81dab3570` |
| MIT notice | [`LICENSE`](https://github.com/wshobson/agents/blob/6bd882757248cbe78282d8625b61fec169bf3045/LICENSE) | 1068 | `f89abb55d9f073f38f1703e4518f0613c788c6174be7f13b8dfe48a1c076c746` |

The complete MIT notice is embedded verbatim in `mit_licenses["wshobson/agents"]`. Keep the notice with distributed adaptations.

```text
MIT License

Copyright (c) 2024 Seth Hobson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### miqdadbadjuber/anti-slop

Commit [`52d3fb00f8a7b66d34e0fdafd381920914e59c41`](https://github.com/miqdadbadjuber/anti-slop/commit/52d3fb00f8a7b66d34e0fdafd381920914e59c41). The `antislop-ai` manifest identifies version `4.1.10`.

Four focused reviews cover responsive layout, keyboard access and readability, accurate code comments and interface wording, and comparison with an authorized reference. The UI and copywriting files are supplementary reading for the layout and code/copy reviews.

| Use | Pinned file | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| `anti-slop-layout` | [`skills/antislop-layoutmobile/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-layoutmobile/SKILL.md) | 18368 | `ffc4cd337c03fb674ffc1daedcdbe8b43398e26bb8bf028c23e801a9d7df60a6` |
| `anti-slop-accessibility` | [`skills/antislop-human/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-human/SKILL.md) | 18323 | `9295c61ba12ffeb2060428eabfbe610352c6f10dd7a2d8346e3fde0ee71c849b` |
| `anti-slop-code-copy` | [`skills/antislop-code/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-code/SKILL.md) | 10568 | `1ed496040c24dc9f2fda29d4f57a4e8088edb597604439ae1effb597964fd387` |
| `anti-slop-pixel` | [`skills/antislop-pixel/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-pixel/SKILL.md) | 17727 | `6feca4edbc5d68459b3a18d472bb91bde35d34e615c95afa1c9a8261a43d32f4` |
| Layout supplement | [`skills/antislop-ui/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-ui/SKILL.md) | 33553 | `81f527d1c8449e558157f9bb7e09209072095367d824868f798397de9250ebb5` |
| Copy supplement | [`skills/antislop-copywriting/SKILL.md`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/skills/antislop-copywriting/SKILL.md) | 47050 | `7c038c3e4cf5d563acb60b3386938f7bad67108a76bb7f2f924ec94bffdba076` |
| Release metadata | [`cli/package.json`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/cli/package.json) | 1318 | `4f0c77d2ef4c0a017ea8e7c1d1906b7784edf7f9b5c7cc624255f7b5197b32d8` |
| MIT notice | [`LICENSE`](https://github.com/miqdadbadjuber/anti-slop/blob/52d3fb00f8a7b66d34e0fdafd381920914e59c41/LICENSE) | 1083 | `9fd83fb1fda52ca0094b96e2ed5a3d6c42a81b95a6c6326553f5bbe570f443de` |

The complete MIT notice is embedded verbatim in `mit_licenses["miqdadbadjuber/anti-slop"]`. Keep the notice with distributed adaptations.

```text
MIT License

Copyright (c) 2026 Miqdad Badjuber (antislop)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
