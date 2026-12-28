# Reviewed source for a permanent Kryzz Windows installer

This extension targets the previously delivered Kryzz-Windows-Actions-proof.zip, SHA-256 b100551cf270bee6d65377fd74967dd62fc58e6ed7cf2872695b31fd7893e858. The earlier signed updater and the per-build RSA proof stay intact. No GitHub changes, public attestations, tags, release uploads or installs have been made. Nothing here is a released package.

## Exact release steps

1. Start from the proof files in a separate checkout of kriddss3/kryzz-evolution on ci/kryzz-windows. Overlay this kryzz-stable folder. From the checkout root run the following. extend.py edits only the two local proof files whose hashes it validates. If the proof has already diverged, review stable.diff instead. Do not apply both methods.

       python kryzz-stable/extend.py
       python kryzz-stable/generate.py
       pwsh -NoProfile -File kryzz-stable/validate.ps1

2. Keep the integrated review input at integration/combined.patch. The 72-path patch with digest 70dc86071b54e999b65f8476dd84627ef7ebe1a9785b0e4d0b29357540e32c62 passed the affected-file Git apply check without any allowlist or native script change. Its package.ps1 still hashes to f0013ebf650fbd713253778e147a8dc1ceb4730fe736173f309b03bc2a126ace. Verify the actual approved bytes before use. From the proof, run python kryzz-ci/prepare.py seal 1.0.0 2 with the approved increasing numeric version and package serial. Protect the integration branch. Never accept unreviewed commits on it.

3. Only upon owner approval for public provenance generation, set the repository Actions variable KRYZZ_ATTEST to true before the proof run. This action makes an attestation public, even before a Release. When unset, only the original proof runs. Add the reviewed files including kryzz-stable, integration, kryzz-ci and .github/workflows/kryzz-proof.yml. Follow HANDOFF.md to push the dedicated branch with the exact printed review subject. GitHub Actions uses a fresh OIDC identity for the isolated provenance job. Only that job gets id-token and attestations write. It checks a digest, creates an attestation and packages the bundle without checking out project code or executing a project binary. No user-managed long-lived key or repo release write permission is required by the workflow.

4. Require all jobs to succeed, including stable-test. Check workflow, exact branch commit, all digests, source and artifacts. The standard Windows job uses real verifier downloads, the actual package, Windows PowerShell and actual signed provenance. Only metadata and asset transport are local, and prompts are answered automatically in the disposable VM. It repeats installation on the same version. The earlier proof checks a serial change and rollback. Run a separate native desktop smoke, login with a local mock, project selection, real version-to-version update and rollback before claiming full release validation. The CLI and native GUI must share the same CLI file and version.

5. Download stable-pair-ATTEMPT from the verified run within one day. Verify the Actions artifact digest before extracting. Check that the two exact assets are Kryzz-windows-x64.zip and Kryzz-windows-x64.zip.jsonl. The latter is the public provenance bundle. Independently verify it with a trusted GitHub CLI and the approved 40-character commit. Use the actual commit instead of SOURCE_SHA.

       gh attestation verify Kryzz-windows-x64.zip --repo kriddss3/kryzz-evolution --bundle Kryzz-windows-x64.zip.jsonl --custom-trusted-root kryzz-stable/trusted.jsonl --deny-self-hosted-runners --source-ref refs/heads/ci/kryzz-windows --source-digest SOURCE_SHA --signer-workflow kriddss3/kryzz-evolution/.github/workflows/kryzz-proof.yml

6. After separate release authorization, enable immutable releases on the official repo before publication. Make the lightweight tag kryzz-v1.0.0 point directly to the exact verified branch commit and use the actual version in place of 1.0.0. Draft a GitHub Release with those two unchanged assets. Verify their names and hashes, then publish as a stable latest release. No annotated tag, prerelease or mutable asset is accepted. Keep this repository's latest release reserved for this channel. No Actions job publishes, creates a tag or changes the repository settings.

7. Record the full initial commit containing kryzz-stable/bootstrap.ps1. Independently review its contents and compare its SHA-256 to the included checksums. Generate the permanent CMD line once with that original immutable commit and actual bootstrap digest. This reads back the pinned hosted script over HTTPS and refuses any mismatch. Run the resulting line from an ordinary 64-bit CMD on a disposable Windows account before distributing it.

       python kryzz-stable/generate.py BOOTSTRAP_COMMIT d9d2ed32a208a3d58ccbb7bcd7104d8dc43cf94a3092271fd4a0e4330c68d9d5

8. Reuse the exact same CMD line for later installs and updates. Publish subsequent higher numeric releases following steps 2–6 with the same branch, workflow and identity. The installer asks for YES. Enter selects latest when a previous version exists, and R re-verifies and reactivates the local previous pair. The upstream CLI update command remains upstream behavior. Use the documented CMD line for Kryzz. Never substitute an unpinned script URL.

## Verification and prerequisites

Windows x64 requires Windows PowerShell 5.1, the installed .NET Framework, normal per-user PATH access, and HTTPS to api.github.com, github.com, raw.githubusercontent.com and release-assets.githubusercontent.com. The first use downloads the official GitHub CLI 2.108.0 Windows x64 ZIP and checks independent pins for both archive and executable. Credentials are cleared for the isolated verifier process. It uses an embedded snapshot of verified Sigstore public trust roots. Neither the installer nor the package verification requires a GitHub account. A future verifier vulnerability, trust root rotation, repository relocation or identity change requires a reviewed bootstrap refresh and a new pin. Verification fails closed.

Only metadata is discovered via latest. The installer checks GitHub immutable status, exact public release origin, tag, asset names and SHA-256, then validates the bundle against the GitHub-hosted runner, workflow, branch, tag commit, numeric repository ID and owner ID. Files are streamed to disk with size caps, then matched against the attested ZIP before activation. The full ZIP stays cached for rollback. The first attested launcher remains fixed, so a future launcher interface change needs a separately reviewed migration. The per-user KryzzStable folder is independent from KryzzPair, KryzzPortable, legacy Kryzz and OpenCode folders. The user PATH is prepended after successful CLI and desktop version checks. The originating CMD receives the PATH immediately. Earlier shells may need a fresh sign-in. Machine-level shadowing and DOSKEY aliases block activation. The first-time launcher and inactive version files may remain after an aborted attempt. No old data is removed and there is no automatic cache pruning.

The client trusts the protected branch and release owner. An immutable release does not prevent a later authorized publisher from changing which release is latest. The installer retains a high-water version marker and rejects downgrades except explicit rollback. Signed provenance is not Windows Authenticode signing or a guarantee about what reviewed source code does.

## Tests completed in Linux cloud

- actionlint 1.7.12 on the extended exact workflow and PowerShell 7.7.1 parsing of bootstrap.ps1, stable-test.ps1 and modified verify.ps1 passed. Git apply against 72 affected paths passed, including the pinned plugin staging script.
- validate.ps1 tested numeric ordering, same-version recheck, replay after rollback, conflicting digests, draft and prerelease rejection, immutable status, duplicate assets, wrong URLs, unsafe ZIP traversal, changed local contents and activation replacement/restoration using inert data.
- Ran GitHub CLI 2.108.0 Linux amd64 SHA-256 09e70fd99387e52be0194131aafbac111d3404970ccc0a936f77654bba5f691e with no login. gh release verify-asset required authentication. Bundle verification worked without credentials. The real CLI public provenance matched its expected identity and rejected the Kryzz identity, other workflow, changed bytes and wrong source commit. To repeat the public example, obtain the original gh_2.108.0_linux_amd64.tar.gz and use the matching verified gh executable. The included public bundle was retrieved from GitHub's cli/cli attestations endpoint. No binary is shipped here.

       pwsh -NoProfile -File kryzz-stable/validate.ps1 -Gh /absolute/path/to/gh -Sample /absolute/path/to/gh_2.108.0_linux_amd64.tar.gz -Bundle /absolute/path/to/kryzz-stable/example.jsonl

- Downloaded and checked the GitHub CLI Windows ZIP SHA-256 fbf16c540c4c167fd0b55da15e52cd62ee47a36bdb54e3092583699eff301ef7 and bin/gh.exe SHA-256 0f91a3524706cd8dd4842ba269d972952683e5380dbf73c86330195e7a6e8cab. The Windows executable has not been run.
- GitHub Actions, actual Kryzz provenance, Windows 5.1 execution, native app startup and remote release/install/update have not been verified. The public example proves the verifier path, not the Kryzz build.

## Windows build constraints

The upstream release uses higher-capacity Blacksmith jobs. Standard public Windows and Ubuntu x64 runners advertise 4 CPUs, 16 GB memory and 14 GB disk. The proof instead separates native, web, CLI and verification jobs. The native job uses release-thin, two Cargo jobs, no PGO and upstream StageOnly. Measure remaining disk before and after cargo fetch, web compilation and MSVC linking. Windows can still run out of disk or memory during thin LTO, hit path-length limits or hit the 340-minute job limit. No successful MSVC build is claimed. If a failure is observed, use the error log to choose a shorter checkout and target directory, fewer build jobs, or an approved upstream profile. Do not switch to a larger paid runner, prebuilt unreviewed binaries or a headless fallback. A second archive is produced only when provenance is enabled. Monitor storage usage and stay within plan allowance.

## Official references

- https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases
- https://docs.github.com/en/rest/releases/releases
- https://cli.github.com/manual/gh_attestation_verify
- https://cli.github.com/manual/gh_release_verify-asset
- https://github.com/actions/attest/blob/1e69f48acb82d1966a394da916b4c1698aa569d6/action.yml
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
## Optional native dependency cache

Run python kryzz-stable/cache.py edit from the repository root after extend.py, before the reviewed commit. It changes only the native workflow job. Enable KRYZZ_CACHE=true as a repository variable if standard cache usage is within the included allowance. No paid capacity change is required. For source-only proof without provenance, leave KRYZZ_ATTEST unset. If a proof already exists and was run without this extension it has no reusable cache. To avoid publishing a superseded patch, use the latest approved integration commit for the first run and reuse the cache on later same-branch runs.

The cache is capped at 512 MiB of crates.io archives on one exact Windows key derived from Cargo.lock and rust-toolchain.toml. No target directory, Rust build outputs, Git checkouts, auth files, Bun cache, mutable plugins or executables are copied. Restores go to a separate staging directory. Only exact-key hits and checksum-matched archives enter Cargo's cache. Cargo fetch --locked still runs. GitHub may consult the default branch and caches can be readable by other workflows. This only reduces download time. The actual native compilation and link must run every time. The optional cache fixture passed pack, restore, unrelated file exclusion and tampered archive rejection. Actionlint passed both with and without the optional extension.

- https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching
- https://docs.github.com/en/billing/concepts/product-billing/github-actions
