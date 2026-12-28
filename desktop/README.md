# Kryzz Evolution Desktop

This Rust desktop opens a selected browser app. Choose **Codex / ChatGPT** for a user-operated CLI turn, a **manual handoff**, or **one explicitly approved API request** to OpenRouter, DeepSeek or OpenAI. Review the exact HTTPS body and charge authorization, inspect the proposed diff and run independent Docker checks. Approval exports a new folder. Rollback restores the originals to a separate folder.

The reviewed CLI is `0.4.0-rust.5`. [Codex guidance](PROJECTS.md#codex-with-chatgpt) explains how to isolate a custom provider default and verify the official route. You start and operate Codex yourself. Kryzz cannot verify your allowance or prevent credit usage. External accounts, provider behavior and Windows execution are unverified. The CLI launcher clears credentials. The [project guide](PROJECTS.md) explains both ways to authorize a direct request, file limits and a small example. See the [verification record](CODEX_TESTING.md) and [private package procedure](project-package/README.md). Keep a working v0.3 installation in place. This preview uses `.kryzz-native` and leaves `.kryzz-evolution` separate. No installer update or SQLite migration is included.

## Build the project workspace

Place `desktop/` next to the matching `skills-core/`. In `desktop/`, use a Rust toolchain meeting the manifest requirement.

```sh
cargo build --locked --release
cargo test --locked
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
```

For development with the exact supported CLI, launch the binary with `--rust-cli ABSOLUTE_PATH --rust-sha256 VERIFIED_DIGEST`. A matched staged pair also supports direct launch. Direct builds require the compiled platform pin. Project work requires no Python. See [testing](PROJECT_TESTING.md) for integration-test prerequisites.

## Skills source preview

This branch also requires the adjacent [Rust skills crate](../skills-core/README.md) to build. The new sidebar section separates bundled references, personal imports and the selected project's approved lessons. On launch choose **Review** to inspect updates or **Later** to return to the session. The check is offline by default. No document can run a hook, enable itself or bypass project approval. Use `--skills` to open this view directly.

The existing release and installer instructions below refer to the v0.3 distribution. Do not package this preview with an old wheel or reuse its dependency notices. See the [integration contract](../docs/SKILL_HOOKS.md) and [new checks](../docs/SKILLS_TESTING.md) before coordinating a release.

## Earlier preview and offline exercise

Open **Offline demo** or launch with `--demo` for the synthetic retry-policy task. Start with **Run offline**. Review the paired evaluation before approving a proposal. For the earlier Rust preview, add `--demo` to commands in [the old bridge guide](NATIVE_BRIDGE.md). For a separate legacy source test, use `--demo --core legacy --harness TRUSTED_ROOT`.

The previous [test record](NATIVE_TESTING.md), [learned history](NATIVE_LESSONS.md), [event adapter](NATIVE_EVENTS.md) and [four-binary installer concept](rust-package/README.md) describe earlier or separately gated work. The remaining distribution and demo sections document v0.3. Keep that installation intact. Do not feed the new executable into the legacy packager.

## Existing v0.3 Windows x64 release

Use a verified joint ZIP. From its extracted folder in CMD, the single install command is

```cmd
install.cmd
```

For an unextracted ZIP, paste the matching SHA-256-pinned line from the local install text file into CMD in the same directory as the ZIP. That command checks the archive before extracting or executing it. Verify the command and the digest through a trusted channel. The supplied local command makes no network requests.

Open a **new CMD** and check that `where kryzz` lists `%LOCALAPPDATA%\KryzzEvolution\bin\kryzz.exe` first. Run `kryzz` for the terminal and type `exit` to return. Run `kryzz desktop --check` to check the version marker, then `kryzz desktop` to open the native app. The version marker does not authenticate an executable.

Close the app before an update. Use the installer from the next verified bundle to update. Use `kryzz-setup.exe uninstall` from the verified extracted package to remove the program and its installer-owned PATH entry. Project data stays in your profile. See [Windows distribution](windows/README.md) for portable use, rollback, release inputs and the required Windows checks. There is no automatic release download or background updater.

## Existing v0.3 Linux x64 release

Verify the archive digest and extract into a private directory. The packaged program uses the wheel contents under `core/` and `/usr/bin/python3` with SQLite, Python 3.11 or newer. This Linux build needs glibc 2.39 or newer, OpenGL, and X11 or Wayland. From the extracted `KryzzEvolution` directory run

```sh
sha256sum -c MANIFEST.sha256
./bin/kryzz --version
./bin/kryzz desktop --check --executable "$PWD/bin/kryzz-desktop"
./bin/kryzz desktop --executable "$PWD/bin/kryzz-desktop"
```

The launcher uses a minimal desktop session environment. For the default location, the CLI looks for `~/.local/share/KryzzEvolution/bin/kryzz-desktop`. The direct executable also accepts `--compact`, `--wide` and `--reduced-motion`.

## Using the offline exercise

- **Projects** opens or creates an isolated desktop project. Choose a new ID for a fresh experiment. A project uses one pinned suite and one lesson proposal. Switching the selected project never changes an import path.
- **Sessions** shows the fixture, CLI run ID, measured check counts, time and verified diff. Green rows are additions and purple rows are removals. Select a row header to collapse the file or expand the lesson.
- **Evaluations** shows before and after results for train, validation and holdout plus each training case. The CLI owns deterministic verification. A consumed holdout cannot be reopened. A proposed lesson can resume verification only while its holdout is sealed.
- **Knowledge** shows the candidate, approval state, provenance, reuse and rollback. **Roll back lesson** disables reuse after confirmation. Replay to measure the baseline again. Earlier evidence stays available.
- **Providers** reads the v0.3 directory with `--json providers`. Select Build, Critic or Reviewer, choose the supported route and enter an explicit model ID. OpenCode uses a separate service prefix for billing. The view distinguishes interactive handoff, fixed rules, CLI and API routes. Role-specific time and token limits are editable for automatic providers. **Save preset** persists the selected route through `app route`. It does not generate content or authorize spending. No provider can override verification. The v0.2 fallback uses its documented routes. A missing or incompatible v0.3 directory blocks changes, and model availability remains unknown without an independent check.
- **Agent control** shows three real stages. Click a hexagon to inspect its evidence. **Routes** switches the cards to saved app roles and their billing paths. The top branch control shows the trusted checkout's branch when available and opens the fixture pin. Packaged builds have no checkout. The model and budget controls open the route editor. Zero live calls is a constraint of this offline desktop workflow.
- **Pause** takes effect between commands. **Stop** requests the CLI stop flag. Inspect stored status before confirming **Resume**. Partial or mismatched receipts block unsafe retries. An interrupted evaluation with a spent holdout requires a fresh project.
- **Settings** provides reduced motion, count-bar visibility, sizing and zoom. Display settings apply to the current window. On narrow windows the sidebar collapses to icons and the agent rail can be opened as a page.

The command box accepts local actions only. Press **Ctrl+K** to focus it, **F1** for available actions, **Ctrl+R** to reload, or **Esc** to return to the session. Try `/diff`, `/checks`, `/knowledge`, `/inspect` and `/providers`. Decisions entered in the command box still open confirmation dialogs. Use Tab, Shift+Tab and Enter for keyboard navigation. Use Ctrl with plus, minus or zero to change or reset zoom.

## Graph behavior

The primary hexagons follow measured build, critique and verification events. Running stages pulse, and transitions send signals along the edges. Successful stages turn green with a check mark. A newly observed failure flashes red once and retains an exclamation mark and a diagnostic label. Reloading stored history does not replay a failure flash. An operator rejection is distinct from a failed verification gate.

The v0.2 and v0.3 CLI interfaces provide no live child-agent tree. The **Demo** button opens a labeled synthetic preview with 0, 1 or 5 children. Identifiers are stable across count changes. In the five-child preview A3 demonstrates an agent failure and A4 remains active. The graph returns to the live state with **Exit**. Starting a CLI operation closes the preview. The example never changes the project or starts agents. Reduced motion snaps the layout into place, suppresses flashes, travel, pulses and hover fades, and retains readable state indicators.

The graph reconciler in `src/graph.rs` accepts snapshots of stable child IDs, parent stages and typed states. Future engine adapters should use authoritative agent lifecycle events. There is no inference from provider counts, roles, budgets or check records.

## Legacy exercise storage

Desktop state lives under `~/.kryzz-desktop/project-<id>` by default. A direct launch can set an absolute private `KRYZZ_DESKTOP_HOME` outside the trusted checkout. The official CLI launcher strips customization and credential variables. Use separate private locations for experiments and never put project files under the installed program. Do not paste credentials into a model field or task.

The bridge passes explicit argument arrays, clears the child environment except for basic operating-system and temporary-directory variables, limits output and execution time, and validates CLI documents, suite pins and patch hashes. The backend remains a trusted dependency. The fixed Python fixture is evaluated by the CLI's bounded checker. The desktop provides no shell, repository editor, arbitrary task execution, production agent orchestration or paid generation. Use the separate CLI for workflows beyond the offline fixture. No account or provider status is inferred from a stored role.

## Reproducing the v0.3 build from its own tag

Check out the original release sources first. Place `desktop/` beside `kryzz/` in the reviewed public source tree. Preserve the repository's original LICENSE. From `desktop/`, use Rust 1.91.1 and a trusted Python 3.11+ interpreter with SQLite.

```sh
cargo build --release --locked
cargo run --release --locked -- --harness .. --wide
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --include-ignored
cargo test --locked --manifest-path windows/Cargo.toml
```

The integration tests use disposable state and a trusted sibling harness by default. Set `KRYZZ_TEST_HARNESS` to another absolute trusted CLI source or unpacked wheel root to repeat them elsewhere. The standalone development executable accepts `--harness TRUSTED_SOURCE_ROOT` and `--project NAME` to load a project explicitly. Never point the harness flag at an untrusted checkout. Packaged builds select their own paired CLI. To save a native window capture, start with `--capture NEW.png` and press F10 once. Existing files cannot be overwritten.

Build the Linux archive with the reviewed 0.3.0 wheel and notices for the actual build. Choose a new output name for changed bytes.

```sh
python3 -B package_linux.py --version 0.3.0-desktop.1 --executable target/release/kryzz-desktop --wheel /trusted/kryzz_evolution-0.3.0-py3-none-any.whl --notices notices/third-party-linux.txt --out dist
```

## Licensing

Original public Kryzz source is distributed under [Apache-2.0](LICENSE). The notice files cover the locked Linux and Windows GNU/LLVM builds, including Rust dependencies, fonts, standard library and relevant toolchains. Review them again for a changed target, dependency set or build toolchain. The Windows package retains the supplied CPython license and runtime notices. Third-party components retain their own terms. External artwork, personal projects, private records and audit data are outside this source distribution.
