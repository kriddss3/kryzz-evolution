# Kryzz Skills

A local reference library for Kryzz Evolution. The Rust crate and `kryzz-skills` executable share storage, validation, review and activation. The desktop links the crate directly. The provisional Python adapter is only needed for the existing Python shell.

This is a source integration preview against public commit `3b19a6d8cca4f3904af84e5fb1f3a8da364e2f29`. It carries no installer, wheel, executable, personal library or project data. Keep the released v0.3 package intact. Work on a clean copy with an isolated home. Check the separate archive digest, then extract the overlay into that copy. Run the following from its repository root.

```sh
sha256sum -c skills-core/CHANGESET.sha256
(cd desktop && sha256sum -c MANIFEST.sha256)
cargo test --locked --manifest-path skills-core/Cargo.toml
cargo build --release --locked --manifest-path skills-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
skills-core/target/release/kryzz-skills --help
desktop/target/release/kryzz-desktop --harness "$PWD" --skills
```

Rust 1.91 or later and native C build tools are required. On Windows the binaries have the `.exe` suffix. Use the first three commands before generating files in the source tree. Cargo may fetch build dependencies on the first build. Runtime skill checks default to offline.

## Using the library

Each normal desktop session offers **Review** or **Later** for updates. Choose **Review** to inspect the catalog, then **Check all**. The sidebar, `/skills`, `/library` and `--skills` also open the collection. The refresh icon reads local changes from another instance. The interactive CLI offers the same check on startup with a default of no. Redirected sessions and one-shot commands skip the prompt.

| Section | Keys | Behavior |
| --- | --- | --- |
| Built-in | `builtin/plan` | Eleven bundled checklists. The initial catalog enables explicit reference access. Later changes require review. |
| Installed by you | `installed/my-review` | Personal checklists, created in the app or imported as plain text. A new install needs individual approval and starts disabled. |
| Learned by Kryzz | `learned/retry-bounds` or `learned/app/ID` | The selected project's approved versions. Status follows its active pointer. Only the project's existing evidence and operator flow can promote or roll back a lesson. |

Use the section search for a name, source, license or phrase. **Details** shows the entire document SHA-256, provenance and any upstream notice. An enabled checklist can be read through `reference KEY`. Enabling grants no execution permission, model access or budget. This preview leaves automatic prompt selection and the harness's learned-skill routing unchanged. No skill text is inserted into prompts automatically.

To write a checklist, select **New skill** or use `make` to create a new draft, then edit it. State when to use it, its boundaries, required evidence, a success case, a failure case and a stopping rule. Select **Import** or `stage` to inspect the proposal before approving it. **Review all** covers existing updates only. New installs must be reviewed individually. Approving any version disables it until explicitly enabled again. **Pin** holds a version through checks. **Roll back** consumes the single saved predecessor and leaves it pinned and disabled. **Remove** removes a personal library copy and its history. The input file remains untouched.

```json
{
  "id": "release-review",
  "title": "Release review",
  "summary": "Review the build record before a release.",
  "version": "1.0.0",
  "license": "Private",
  "body": "- [ ] Record the source revision and build target.\n- [ ] Compare the published digest to the built artifact.\n- [ ] Stop on any mismatch."
}
```

Use UTF-8. All six fields are required in JSON. Extra keys are rejected. Plain Markdown also works with a single `---` header block containing one `key: value` per line, required `name` and `description`, optional `title`, `version` and `license`. The defaults are the name with hyphens replaced by spaces, `1.0.0` and `Unspecified`. No YAML features are evaluated. Body text is displayed literally. Keep IDs within 48 lowercase ASCII characters, beginning with a letter or digit and using only letters, digits, periods, hyphens and underscores. No doubled or trailing periods. Versions are three canonical unsigned integers. Limits in bytes are 12 KiB for the input file, 88 for title, 200 for summary, 60 for license and 4096 for body. Use LF in JSON strings. Keep all credentials and sensitive data out. A conservative string check catches only some common patterns.

## How checks work

- Initial records come from the embedded catalog. Each explicit check compares the saved versions with the current application's reviewed catalog. Updates must have larger numeric versions. A changed document at the same version is skipped.
- For a previously approved personal skill, put a new JSON document with the same ID in `<home>/skill-library/inbox/<id>.json`. Checks read one such file per known, unpinned import. They do not crawl directories, revisit external import paths or register new skills. Explicitly stage other files. Dismissing a proposal preserves the original file, so a later check can propose it again.
- **Offline only** opens update settings. Opting in permits two anonymous HTTPS requests on explicit check. The two fixed GitHub commit endpoints in `src/sources.rs` accept only a SHA-only response. No provider tokens, project data, scripts, redirected requests or repository archives are used. A different HEAD is advisory. It can reflect unrelated changes. A new adaptation requires a reviewed application/catalog revision with updated notices and file hashes. No raw upstream text is auto-installed.
- Responses share a five-second caller budget. The cache lasts six hours for both successes or fifteen minutes if either result is unavailable. A timed-out worker can finish outside the deadline and cannot apply late results. No network operation holds the registry lock. Disabling metadata prevents further requests. Existing cached results retain their original timestamps.
- The project ledger is read separately on refresh. No external source updates a learned record. See [provenance and licenses](../docs/SKILL_PROVENANCE.md) for the six originals and five adapted checklists.

## Stable interface for the Rust CLI

Add `kryzz-skills = { path = "../skills-core" }` to the sibling CLI crate. Regenerate its own lock file. Keep the desktop and CLI on the same source version and library home. The manager works independently of a specific provider or Python runtime.

```rust
use kryzz_skills::{Action, Library, Snapshot};

fn open(home: std::path::PathBuf, project: String) -> Result<Snapshot, String> {
    let library = Library::new(home, project);
    library.execute(Action::List)
}
```

On interactive terminal startup, test both streams for a TTY. Call `Action::List`, display `updates().count()` and `online`, and offer a default-no check. Only after an affirmative choice call `Action::Check`. Render each proposal's `review_summary()`, key, current and proposed text, source, pin, license and hashes. Pass `Action::Approve(token)` only after a human decision. Use `Record::approval` for a single proposal or `Snapshot::batch` for all updates. Approval binds both documents, scope, activation and pin state. A stale review is rejected. The digest is a consistency check. It is neither authentication nor proof of human intent. Never expose approval or settings mutation as an automatic model tool. Only display untrusted text as data.

`Action::Stage(PathBuf)` and `Action::Compose(Draft)` create proposals. `Action::Network(bool)` changes consent. `Action::Set { key, change, expect }` supports `Enable`, `Disable`, `Pin`, `Unpin`, `Rollback`, `Remove` and `Dismiss`. Use the current `Record::sha256` for the first six and the pending `Record::approval` for `Dismiss`. `Snapshot::find` requires a complete namespace. `Snapshot::selected` accepts `all` or one scope and a case-insensitive text query. The library returns a complete snapshot or a user-facing error. Run disk and network requests off the UI thread. Refresh after conflicts.

A future Rust CLI may also delegate using the verified sibling executable and individual argv values with no shell. Use `kryzz-skills [--home ABS] [-p PROJECT] [--json] COMMAND`. The default standalone roots are `~/.kryzz-evolution` and project `local`. Supply an absolute home explicitly when overriding. The Python adapter resolves `KRYZZ_HOME` and relative filenames. Desktop normally shares the default reference library with the CLI and keeps its own offline ledger under `~/.kryzz-desktop`. In development `KRYZZ_DESKTOP_HOME` isolates both roots and takes precedence over `KRYZZ_HOME`. For the same learned project pass that root as CLI `--home` and the same `-p`. A Rust integrator can set `Library.project_home` independently.

### Process JSON v1

Each successful JSON data response has `"schema":"kryzz.library/v1"`. Exit 0 indicates success. Failure writes a sanitized explanation to stderr and exits 2 with no JSON. Help and version are plain text. The standard CLI envelope is a projection of the Rust snapshot. Consumers should accept extra fields, reject unknown schema versions and display all received text as untrusted data.

| Command | Returned fields in addition to schema |
| --- | --- |
| `list [--scope all\|builtin\|installed\|learned] [--search TEXT]`, `settings [online\|offline]`, `check`, `launch` in JSON mode and mutations except `make` | `items[]`, `count`, `online`, `sources`, `checked`, `last_scan`, `message`, `learned_note` |
| `show KEY`, `reference KEY` | `key`, `state`, `enabled`, `locked`, `sha256`, `document`, `previous`, `notice`, `trust`. Reference requires an enabled document. |
| `review [KEY\|all]` | `proposals[]` full records, parallel `summaries[]`, `updates_only` batch digest or null, `trust` |
| `make ABS.json` | `created`. The new file must not exist. |

A list item contains `key`, `scope`, `title`, `summary`, `version`, `source`, `license`, `pin`, `sha256`, `state`, `enabled`, `locked` and nullable `update` version. A record contains `key`, `scope`, `document`, `sha256`, `state`, `enabled`, `locked` and nullable `previous`, `pending` and `approval`. On a new proposal, `document` is the staged document and `state` is `Review install`. A document contains the six draft fields plus `source`, `pin`, `path` and `upstream_sha256`. The digests cover canonical serialized Rust values. Use the returned tokens verbatim. Local `pin` identifies the normalized draft. A built-in pin identifies a bundled source or upstream commit, and a lesson pin identifies the approving proposal. `locked` is the separate hold flag. `sources` maps the two permitted repositories to `{state, pin}` with state `checked` or `offline`. Timestamps are integer Unix seconds or zero. Missing cached entries mean unchecked.

## Storage and security

The private `skill-library/catalog-v1.json` holds at most 32 personal entries, with at most one current, proposed and prior document apiece. The complete file is capped at 2,000,000 bytes. Writes use a separate exclusive lock, a same-directory temporary file, sync and atomic replacement. Unix registry and inbox directories require owner-only access. Use an ACL-protected local directory on Windows. Static symlink and junction checks are enforced. Unix hard links to files are rejected. Use a trusted private location without hostile concurrent writers. Local checksums detect accidental corruption. A process with write access to the user's files can alter them. Restore a private backup if the file is damaged. No secrets manager or cryptographic signing is provided.

Learned records are projected from the existing schema-1 SQLite snapshot using a read-only connection. A maximum of 128 lessons is displayed. Mismatched proposal state, key, version or body blocks the projection. Restoring an inactive pointer to zero appears as a rolled-back lesson. These checks do not rerun the verifier or authenticate a ledger. Only the original verification and approval path may do that. A future ledger format requires a reviewed reader or explicit adapter.

See [shell and packaging hooks](../docs/SKILL_HOOKS.md), [dependency changes](../docs/SKILL_DEPENDENCIES.md) and [verification](../docs/SKILLS_TESTING.md). The project's original code uses [Apache-2.0](LICENSE). The adapted material retains its own MIT notices. No private project record or outside reference is covered by the project's grant.

