# Optional generic reference exchange | version 1

The importer consumes **audited UTF-8 JSONL only**. It does not read a repository, scrape URLs, install commands, fetch missing material or grant permissions. A record is a compact reference to independently reviewed evidence. Audit status and measured usefulness are separate.

## Senders

Use exactly one JSON object per line, at most 8,192 bytes per line, 1,000 records and 4,000,000 bytes per file. The full record shape is in [reference.schema.json](reference.schema.json). Use [synthetic.jsonl](../examples/synthetic.jsonl) as a formatting example. The example is original synthetic data.

- `id` is unique. Use 1–10 `tags` for relevant tasks. Identifiers, tags and reviewer ids are lowercase slugs of at most 48 bytes. Internal dots, underscores and hyphens are allowed. Avoid repeated dots and trailing periods.
- `title` is at most 100 UTF-8 bytes, `applicability` 240 and `content` 900. All are plain, single-line prose. Use an original paraphrase. No source snippets, instructions to operate software, code blocks, shell syntax, URLs in prose, sensitive material or prompt overrides.
- `content_hash` is the lowercase SHA-256 hex digest of the decoded `content` string encoded as UTF-8, without a trailing newline. No Unicode normalization or whitespace trimming is performed.
- For an original record, use `"source":{"license":"LicenseRef-Original","original":"Authorship and provenance statement"}`. For external work use an explicit licensed public reference such as `"source":{"license":"MIT","url":"https://example.org/owner/project/blob/revision/file.md"}`. Use an immutable revision link when possible. No query strings, fragments or credentials. The importer accepts MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, CC0-1.0 and CC-BY-4.0. The license name alone is insufficient. Keep any required notices in the independently audited materials.
- `validation` must have `state` equal to `reviewed`, a `reviewer` id, `license_verified` equal to true, and an `evidence` object with two short strings named `license` and `validation`. Each is 12–360 bytes of substantive prose. Identify where rights were checked and what behavior was independently verified. No placeholders.
- `reference_only` must be true. Extra fields, duplicates, unrecognized rights, vague or missing evidence, invalid hashes and unsafe content go to quarantine. Only digests, line numbers and reasons are retained for rejected records.

Compute the whole-file SHA-256 **after** finalizing encoding and line endings. Deliver the trusted hash separately through your audit process. The operator should confirm its origin and the actual audit findings before trusting it. The importer checks integrity and required attestations. It cannot authenticate a reviewer, independently determine legal rights or establish whether the audit was thorough.

## Operators

Use a dedicated project for inspection. An unpinned import puts entries in quarantine. Reimporting a fully reviewed file with an independently obtained matching pin can move individually valid entries into the candidate list.

```powershell
py -3 -m kryzz -p arcade import seed reviewed.jsonl
$pin = Read-Host "Independent reviewer SHA-256 for the exact JSONL file"
py -3 -m kryzz -p arcade import seed reviewed.jsonl --pin $pin
py -3 -m kryzz -p arcade skills
py -3 -m kryzz -p arcade search labels --candidates --skill-tokens 1500
```

Inspect a candidate with `inspect ID`. Reference candidates do not enter ordinary prompts. A human may explicitly attach one to a verified training result with `review RUN --seed ID` if tags match. This creates a separate proposal with the original source, evidence, entry digest and file pin. It can only be evaluated by a text-aware backend. The same protected checks, validation and final gains, and explicit approval are required. No imported text becomes a shell command, new evaluator or permission.

The included synthetic example can be tested offline in an isolated scratch project. Only for this self-contained fixture, use the locally computed file hash to exercise the interface.

```powershell
$testPin = (Get-FileHash examples/synthetic.jsonl -Algorithm SHA256).Hash.ToLowerInvariant()
py -3 -m kryzz -p seed-test import seed examples/synthetic.jsonl --pin $testPin
py -3 -m kryzz -p seed-test search labels --candidates
py -3 -m kryzz -p seed-test search labels
```

The candidate search returns one record. The active search stays empty.
