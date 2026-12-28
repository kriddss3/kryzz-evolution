# Desktop verification for 0.3.0-desktop.1

## Scope

The native Rust app and both portable archives were built. The Linux release was launched on a real Linux desktop. The Windows x64 EXEs were cross-compiled, inspected and packaged. **A native Windows run is still required** before describing this as a verified Windows install. The bundle is unsigned. No remote release or installation endpoint was published.

| Check | Observed result |
| --- | --- |
| GUI and bridge against the public 0.3.0 source | 24 passed, 0 ignored |
| Same suite against the unpacked 0.3.0 wheel | 24 passed, 0 ignored |
| Same suite against the 0.2.0 source | 24 passed, 0 ignored, documented legacy providers |
| Windows console launcher tests, Linux host | 5 passed |
| Windows setup tests, Linux host with simulated PATH storage | 5 passed |
| Python package tests with the pinned wheel supplied | 7 passed, 0 skipped |
| Rust format and Clippy | Clean for the GUI. Linux and Windows MSVC Clippy checks used warnings as errors |
| Linux package | 38 archive entries, verified manifest, CLI version, interactive shell exit, launcher check, native window |
| Windows package | ZIP CRC and readback passed. All 73 installed payload hashes checked by the Linux-compiled verifier and by an independent archive read |
| Wheel integrity | All 31 entries match in both packages, including the original metadata, RECORD and license |
| Public source preservation | All 58 files of v0.2 and all 67 files of v0.3 matched the supplied archives byte for byte. Only the new desktop directory was developed |

The CLI, GUI and packaging tests use temporary projects and controlled inputs. No live provider or account was queried and no model was billed. The provider directory is static metadata. The automated suite exercised route writes on all three roles, payment-route labels, 40 catalog entries, 33 valid OpenCode service prefixes and all 31 newly listed services. It rejected unsupported combinations. The API-only CLI filter reported 34 entries. Catalog counts do not establish service or model availability.

## Real backend run

The Linux launcher started the desktop under a disposable home with the CLI's minimal environment. Selecting **Run offline** registered the pinned synthetic retry suite and called the CLI's repair, review and evolution commands. The initial repair passed 7 of 10 checks. The UI retained the failed-check marker on stage 01 and displayed the paired evidence for the proposed inclusive comparison.

| Split | Baseline tasks passed | Candidate tasks passed | Lost checks | Protected failures |
| --- | --- | --- | --- | --- |
| Train | 0/1 | 1/1 | 0 | 0 |
| Validation | 1/2 | 2/2 | 0 | 0 |
| Holdout | 1/2 | 2/2 | 0 | 0 |

The engine marked the proposal eligible and spent the holdout. In that disposable project, an operator selected **Approve & replay**. The next repair used `retry-bounds@1`, changed two strict comparisons to inclusive comparisons, and passed 10 of 10. The desktop reconstructed the two added and two removed rows from the real CLI patch and checked the source and output hashes. The test suite also verified rejecting a proposal, stopping and resuming, interrupted verification, rollback and a subsequent failed baseline replay. It covered malformed or foreign evidence, linked state paths, credential-shaped input, unknown routes, missing harnesses and unauthorized command text.

The workbench executes the fixed fixture only. A real verifier result and a role configuration are separate. Live model generation, external repository mutation and free-form local execution are outside the desktop workflow.

## Visual and interaction checks

The PNGs are direct eframe captures from the Linux binary in the final archive. They show the same saved synthetic project with real CLI results. The wide capture is 1320 × 826. The compact capture is 980 × 700 with reduced motion. A paired-evaluation capture used a smaller zoom setting to show all ten cases. A provider capture shows role presets, access mode and billing. No mock image was used as the interface.

The CLI does not emit child-agent events. The one- and five-child captures show the explicitly labeled synthetic graph preview. The three stage outcomes remain backed by the project. The preview was expanded from zero, inspected with one and five children, and retracted back to zero. A3 illustrates an agent error in the five-child case.

Synthetic-clock tests checked stable identities, deterministic mid-transition positions, reordering, removals, a single monotonically fading red impulse, retained failure state, no renewed flash for the same failure, and no motion with reduced motion enabled. Stage tests distinguish a failed gate from operator rejection. The tests do not measure display refresh rate. AccessKit tree tests at widths 700, 980 and 1320 checked named controls and source text. Full screen-reader validation on the target OS remains open.

## Builds and inputs

Rust 1.91.1, eframe 0.32.3 with Glow and AccessKit, locked dependencies, Linux x86-64 and x86_64-pc-windows-gnullvm using LLVM-MinGW. The Linux GUI was exercised with system Python 3.13.5. Standalone development tests also used Python 3.12.14. The packaged Linux executable requires glibc 2.39 or newer. Its paired CLI uses /usr/bin/python3. The Windows package embeds CPython 3.14.9 x64 with SQLite and a restricted module search path.

The native Windows image check identified a PE32+ AMD64 GUI at entry RVA 0x1000 and two AMD64 console executables. PE structure and imports were inspected. No Windows runtime was available. Cross-target compilation and mocks cannot verify console behavior, the Windows registry, real PATH propagation, display drivers, DPI handling, nested interpreter startup or rollback on an actual Windows account.

| Input or artifact | SHA-256 |
| --- | --- |
| Public 0.3.0 source ZIP | `e844c77119c3f15e2cc62b1be5a4cb1d01b511ca85fe803ae2fbe72a8e0363a0` |
| Kryzz 0.3.0 wheel | `467e5f6ea973c1c51d4dbd34c6eabc5ceb7979114096f5ef98f5928b0ad8d8ab` |
| CPython 3.14.9 embeddable ZIP | `3c01d7cfc666f746a6f064f60fb2156ab0ec464d3d738ab796371a46a9bb24a2` |
| Windows GUI EXE | `0fc77648ca1cdf85dc1732047d006a5e1eefd226da73478305db9318f0ccbeee` |
| Windows CLI dispatcher EXE | `768ebdf9b129517d27c07cf8bb73e6b6fb1f21fd2dd18faf620b200d842cf74e` |
| Windows installer EXE | `50f442a90f56df100a12906b32bf93e01ceb31da4e0bc270ffbf6dd7c60d6ee1` |
| Windows x64 archive | `9ad51ac44990d8bea710fe60269284b0197b9659c4669f4f6d8debc9bd9da176` |
| Linux GUI ELF | `51fb5dc2c295f166439b6b7619386a3629f7153da54143784332692b15b00804` |
| Linux x64 archive | `4c939174d349883419c9cf4faa3d6fe26e237c812cae09be7b4264492b9e1613` |

Source, build instructions and target-specific dependency notices are provided separately from the runtime archives. The locked dependencies, font credits, runtime licenses and Apache-2.0 project license retain their respective terms.

## Windows acceptance still required

1. On a clean, non-administrator Windows x64 account, verify the exact ZIP digest and use the matching pinned local CMD command in the ZIP directory. Also test the extracted `install.cmd` route. Check paths containing spaces.
2. In a fresh CMD, inspect `where kryzz`, run `kryzz --version`, open `kryzz`, type `exit`, and run `kryzz desktop --check`. Confirm 0.3.0 for both components.
3. Run `kryzz desktop`, inspect the actual window and complete the local fixture with approval, replay and rollback. Confirm the desktop works with no external Python installation, provider credentials or PATH search for the GUI.
4. Test update, failed update and uninstall with existing user PATH entries and saved project data. Confirm user state survives and only the managed path entry is removed.
5. If signing or rebuilding changes any bytes, issue new package identifiers, manifests and pinned commands. Verify the published asset independently before distributing a network install command.
