# Kryzz release gate

Local source only. No workflow, publication, repository setting or paid service was invoked. No product binary is supplied. The currently corrected patch 1749c6352230331500a50897e3bc31c5403519f8efeb13ce912fdc6353647874 passed the 72-path preparation fixture including the existing staging hash. This is evidence for the packaging mechanics only. Wait for the approved final redesign before the actual release run.

## Boundaries

The public attestation trigger uses an exact one-file approval commit. It needs no Actions variable. The GitHub push sender and Actions actor must both be the repository owner's numeric ID 181084927 for kriddss3/kryzz-evolution, repository ID 1515047429. An untrusted commit subject alone cannot grant approval. A push made as a connector bot may not carry this identity. If it does not, use the owner’s authenticated session. Never spoof the actor, loosen the check or store a credential in git. The workflow accepts no pull requests for attestations, no force pushes, no multi-commit approval push, no extra files in either approval commit and no attesting manual dispatch. Restrict branch writes and workflow edits to trusted maintainers. An actor able to replace the workflow itself can replace file-level policy. Protect these files in review.

Ordinary Kryzz review commits still run the proof without public attestation. Use Kryzz attest only for consciously reviewed public provenance. This publishes an attestation via GitHub OIDC and does not publish a release. A later approval commit permits a separate draft workflow. Only its final job gets contents:write and actions:read. Neither draft job extracts or runs product binaries. The publisher rechecks the approval, job evidence and exact artifact. The workflow never publishes a release or changes admin settings. No personal token needs to be stored in Actions.

## Local preparation

Use a dedicated clean checkout on ci/kryzz-windows. Overlay the existing Windows proof, stable extension, then this kryzz-gate directory. Commands below start in that checkout. The install step modifies only local workflow files, so inspect the diff. Use either install.py or the supplied release-gate.diff against the stable-extended workflow before optional cache edits. Do not use both. If the stable workflow was already extended, skip extend.py. There is no need to change prepare.py or the staging hash for the checked patch.

    python3 kryzz-stable/extend.py
    python3 kryzz-gate/install.py
    python3 -B kryzz-gate/test_gate.py
    python3 kryzz-stable/generate.py
    actionlint .github/workflows/kryzz-proof.yml .github/workflows/kryzz-draft.yml

The optional native dependency cache remains independent. Run python3 kryzz-stable/cache.py edit only if desired. Leave KRYZZ_CACHE unset for ordinary cold builds. Use Python 3.11 or later. Stable packaging does not require KRYZZ_ATTEST anymore.

Place the finally reviewed patch at integration/combined.patch. Seal it with python3 kryzz-ci/prepare.py seal VERSION SERIAL using the approved numeric version and monotonically increasing serial. First commit the complete reviewed source on the dedicated branch with a neutral message, such as "Prepare reviewed Kryzz source". Inspect the files for credentials, unintended data, actual desired design, tests, origin and hashes. Only after authorization, push that neutral source commit on its own. Confirm GitHub's branch HEAD equals it. No default branch workflow installation is required. Keep this checked-in baseline unchanged until review.

## Root approval for attestation

From that reviewed HEAD run

    python3 kryzz-gate/gate.py request-attest

This writes only integration/attest.txt and prints the commit subject. Review the file and stage only it. The exact one-line commit message is the file contents without the newline, in the format Kryzz attest PARENT_SHA MANIFEST_SHA256. For example, in Bash after authorization

    git add -- integration/attest.txt
    git diff --cached --stat
    git commit -m "$(cat integration/attest.txt)"
    git push origin HEAD:refs/heads/ci/kryzz-windows

The same operation can use an authorized GitHub connector to commit just that file with the exact subject against the confirmed parent. The parent must already be the remote branch HEAD. The SHA of this new attestation commit is the source SHA that must ultimately be tagged. No later code change may be mixed into the release approval.

Verify the run at that exact SHA succeeded on the push event, including review, web, native, cli, verify, provenance and stable-test. Require one complete attempt. Never rerun only failed jobs for this protocol. Use a clean new complete attempt. Verify artifact identity, archive and asset hashes independently. Download the stable-pair-ATTEMPT artifact within its one-day retention. These commands only read prior evidence and files.

    gh run list --repo kriddss3/kryzz-evolution --commit SOURCE_SHA --json databaseId,headSha,status,conclusion,workflowName
    gh run view RUN_ID --repo kriddss3/kryzz-evolution --json attempt,headSha,conclusion,jobs
    gh api repos/kriddss3/kryzz-evolution/actions/runs/RUN_ID/artifacts --jq '.artifacts[] | [.id,.name,.digest,.expired]'
    gh api repos/kriddss3/kryzz-evolution/actions/artifacts/ARTIFACT_ID/zip > /tmp/kryzz-approved.zip
    sha256sum /tmp/kryzz-approved.zip

Use binary-safe redirection, e.g. Bash. Compare the archive SHA with GitHub's sha256 digest and check it contains exactly Kryzz-windows-x64.zip and Kryzz-windows-x64.zip.jsonl. Compute each member's SHA without running anything. Compare the ZIP hash against successful verification logs. Use the stable extension's provenance verification command. Inspect native GUI, project selection, mock provider chat and operating-system installation evidence before any release decision. A clean CI result alone is not a product acceptance decision.

## Root approval for a draft

Confirm the attested source commit is still HEAD both locally and remotely. Supply the exact reviewed IDs and lowercase 64-hex digests with no sha256 prefix. The script writes integration/release-approval.json and prints the unique commit subject.

    python3 kryzz-gate/gate.py request-draft RUN_ID ATTEMPT ARTIFACT_ID ARCHIVE_SHA256 ZIP_SHA256 BUNDLE_SHA256

After independent root approval, commit only that file as the next immediate child. Example for authorized Bash use

    git add -- integration/release-approval.json
    git diff --cached --stat
    git commit -m "Kryzz draft $(sha256sum integration/release-approval.json | cut -d' ' -f1)"
    git push origin HEAD:refs/heads/ci/kryzz-windows

The workflow verifies numeric repo and owner, exact workflow path and branch, successful prior run and attempt, seven successful jobs, artifact ID, expiration, name, digest, source, ZIP entries, inner asset hashes, expected source and version, GitHub-hosted certificate, full source digest, and signed run invocation URI including attempt number. It repeats the checks before creating only a draft. A draft approval cannot be reused to replace a tag or clobber an existing release. If creation or upload errors occur, inspect for a partial draft before any retry. The approved direct tag points to the earlier attested SHA, never to the later approval commit.

## Why publication is separate

GitHub documents GET /repos/{owner}/{repo}/immutable-releases as requiring Administration read. PUT requires Administration write and admin access. No ordinary workflow permission key grants Administration. A contents:write GITHUB_TOKEN cannot perform the required preflight. A 403 or 404 is not positive evidence of immutability. No admin bearer token or personal access token is handed to the runner. A repository administrator can use Settings, scroll to Releases, then select Enable release immutability once. It applies to future releases. If the setting is enforced already, nothing needs changing. Confirm before creating the draft when possible.

For a genuinely authorized stable release only, use a trusted local owner session with GitHub CLI logged in as kriddss3, repository Administration read and sufficient repository write rights to publish and create the lightweight tag. Run the preflight below before any mutation.

    gh api repos/kriddss3/kryzz-evolution/immutable-releases
    gh api repos/kriddss3/kryzz-evolution/releases/DRAFT_ID
    python3 kryzz-gate/gate.py publish DRAFT_ID APPROVAL_JSON_SHA256

The last command is a real publication operation. It is not a CI test command. It verifies the approval digest, owner, immutability, draft target and both asset digests, then checks the still-live run and artifact independently. It requires a typed confirmation binding version, source and approval digest. It checks the admin setting again, creates a lightweight tag only if absent, validates the ref, rechecks the setting and assets, then publishes and verifies immutable status and latest selection. This API sequence is not atomic. Do not concurrently edit the draft or repo settings. If verification fails after a mutation, stop distribution and inspect GitHub before retrying. The script does not undo a published release or delete a tag. GitHub authorization and tag rules remain authoritative. If the one-day Actions artifact has expired, proof must be re-established. No release can be honestly claimed before verifying the actual result.

## First release without admin access

If repository settings or Release creation are unavailable, use the verified proof's separate kryzz-windows-unsigned-ATTEMPT artifact. Verify its official Actions digest, exact source, reviewed bundle, receipt, paired archive, launcher and setup hash. Review and authorize the exact releases/windows-x64/proof/SERIAL folder before hosting it in one immutable Git commit in the official repository. Preserve all bytes with no newline conversions. Then, using the reviewed command.py from the proof source, run

    python3 kryzz-ci/command.py EXTRACTED_PROOF HOSTING_COMMIT REVIEWED_SETUP_SHA256

This command only reads back and verifies the bootstrap and every hosted chunk. It prints the one-line installer only after exact byte and digest checks. The bootstrap is anchored in an independently distributed SHA-256 and a full commit. Its per-build manifest signature, part and file checks, confirmation and rollback checks stay intact. This is a fixed-pin install, not a floating updater. Do not use it if hosting or review is unavailable. Do not substitute an unverified URL or an old prototype. For the permanent updateable command, wait for an immutable stable release and follow kryzz-stable/README.md.

## Validation

A disposable local Git fixture accepted ordinary review and adjacent owner attestation and draft commits. It rejected mixed changes, foreign actors, mismatched parents, refs, digests, artifacts, failed or skipped jobs, wrong attempts, unexpected ZIP entries, wrong run identities and disabled immutability. A synthetic release API tested the expected ref-create and publish sequence with no network writes. actionlint 1.7.12 passed the proof and draft workflows with and without the optional cache extension. Public GitHub CLI reference run 49898843460 attempt 3 confirmed the jobs endpoint exposes run_id, run_attempt and head_sha. No live Kryzz workflow, draft creation or release was executed. No login, secret or production binary is included.

## Official references

- https://docs.github.com/en/rest/repos/repos#check-if-immutable-releases-are-enabled-for-a-repository
- https://docs.github.com/en/rest/repos/repos#enable-immutable-releases
- https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/establish-provenance-and-integrity/prevent-release-changes
- https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions
- https://docs.github.com/en/rest/actions/workflow-jobs#list-jobs-for-a-workflow-run-attempt
- https://docs.github.com/en/rest/actions/artifacts
- https://docs.github.com/en/rest/releases/releases
- https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository
