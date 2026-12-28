# Integrating the native skill manager

This preview leaves the public v0.3.0 CLI and installer intact. The proposed CLI changes live in `docs/skill-hooks.patch`. They add the `library` command and an interactive startup hook. The small Python adapter launches the local Rust manager. Registry contents, review, update proposals and read-only access to learned skills belong to Rust. Use the original gated CLI workflows for learned skill changes.

## Merge in a clean checkout

Work from a separate copy of the public source that includes `skills-core/`, `kryzz/skill_registry.py`, `tests/test_skill_adapter.py` and both files in this guide. From the repository root run

```sh
git apply --check docs/skill-hooks.patch
git apply docs/skill-hooks.patch
git diff --check
python3 -B -m unittest discover -s tests -v
cargo test --locked --manifest-path skills-core/Cargo.toml
cargo build --release --locked --manifest-path skills-core/Cargo.toml
```

The patch targets these original file hashes.

| File | SHA-256 |
| --- | --- |
| `kryzz/cli.py` | `b696871aa126003986ddfbd3aaf9f2000d1fe24780bb814c9fff89c67f375b4e` |
| `kryzz/console.py` | `b6a928099957e559f57cc1e8080329ad860e948690ce981544afc5b3661cdd4d` |

If the OpenCode work has changed either file, rebase the patch on that reviewed revision. Keep its provider commands and safety checks. Reapply the library parser, dispatch before rendering, shell entry hook and palette line by hand if necessary. Check the new diff and repeat the tests. Do not replace either file wholesale. Changes under `kryzz/` can change the evaluator fingerprint. Keep prior versions and their projects together. Use a fresh private test home for these checks.

## Exercise the integration

For source development, select the exact local release binary. A build using a different Cargo target directory must be copied to this conventional location after verification. In Windows CMD use

```cmd
set "KRYZZ_SKILLS_BIN=%CD%\skills-core\target\release\kryzz-skills.exe"
py -3 -B -m kryzz -p studio --json library list --scope builtin
py -3 -B -m kryzz -p studio library show builtin/plan
py -3 -B -m kryzz -p studio shell
```

On Linux or macOS, use the corresponding POSIX commands.

```sh
export KRYZZ_SKILLS_BIN="$PWD/skills-core/target/release/kryzz-skills"
python3 -B -m kryzz -p studio --json library list --scope builtin
python3 -B -m kryzz -p studio library show builtin/plan
python3 -B -m kryzz -p studio shell
```

Check that bare `kryzz` and `kryzz -p studio shell` each offer a review once on interactive launch. Use `?` or `help` to find `library`. At the prompt, try `library --help`, `library list --scope installed` and `library list --scope learned`. The existing `skills` command still lists the project's versions and active pointers. The startup hook stays silent for redirected input or output, global `--json`, `desktop --check`, one-shot commands and panel refreshes. A missing manager leaves the shell usable. Explicit library commands return exit 2 if the executable is unavailable.

To install a package from the terminal, run `library stage "path with spaces/package.json"`, then `library review all`. Inspect the proposed changes. Use `library approve APPROVAL_DIGEST` with the manager's approval digest for that specific review. Run `library list --scope installed` to inspect the result.

Each action on the current version requires its document digest. Dismissal applies to a pending proposal and requires its approval digest from the review. Substitute the skill key, such as `installed/my-skill`, for `KEY` and the full version digest for `SHA256`. Review the current state again if the digest has changed.

```text
library enable KEY --expect SHA256
library disable KEY --expect SHA256
library pin KEY --expect SHA256
library unpin KEY --expect SHA256
library rollback KEY --expect SHA256
library dismiss KEY --expect APPROVAL_DIGEST
library remove KEY --expect SHA256
```

The adapter passes individual arguments directly to Rust with no shell expansion. The Rust manager checks digests. The adapter resolves relative filenames against the invoking directory and forwards the explicit home, or `KRYZZ_HOME` if set. Without either, the Rust manager uses its own default home. It receives neither PATH nor provider credentials.

## Ship a compatible edition

1. Integrate the reviewed patch, adapter and tests with the final public CLI revision. The existing setuptools package already includes Python modules under `kryzz/`. Build a new wheel with the release's trusted build environment. Check that the adapter, CLI edits, license and RECORD are present. Pin and independently verify the new wheel digest.
2. Build the manager for the target architecture, review dependencies and include the applicable third-party notices. In the next Windows bundle, stage `bin/kryzz-skills.exe` beside `bin/kryzz-desktop.exe`. Add the manager to the required file list, payload hash manifest and installer verification. Update the trusted wheel digest, version constants, dist-info paths and compatible desktop marker together. Keep the existing release and installer unchanged.
3. A managed or portable installation resolves the executable beside the desktop through the release layout. A separate wheel installation uses the default desktop binary directory. Development selection works only from a source tree with both manifests, at the exact release path. Symlinks and redirected ancestors are rejected.
4. On a clean Windows account, verify the final archive, install it, and run `kryzz --version`, `kryzz desktop --check`, `kryzz --json library list` and `kryzz`. Verify both approval and dismissal with synthetic packages, confirm that redirected sessions do not prompt, and test update and uninstall with project data preserved. Publish only after those checks and final release approval.
