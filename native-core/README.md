# Kryzz native engine · 0.4.0

Run one isolated OpenCode session or one operator-authored Parallel search from a Rust host. The host owns the account and budget. OpenCode receives a disposable copy of selected application files. It can read, edit and inspect them using a narrow tool set. The parent must grade every real candidate independently before approval.

Start with **replay**. It requires no account, network, project or Docker. The separate **demo** uses the real OpenCode binary, scripted model responses and independent Docker checks. Neither mode demonstrates a live model's ability.

## Run offline on Linux

From the extracted source directory, install Rust 1.88 or newer with Cargo, a C/C++ build toolchain, CMake and standard build utilities. Fetch the locked dependencies once on a trusted build host. Omit the fetch if they are already cached.

```sh
cargo fetch --locked
cargo build --release --locked --offline
cargo test --locked --offline --all-targets
BIN=target/release
```

From the Linux binary archive, use `BIN=.` instead. Both archives include a file manifest. Check it against the separately supplied archive digest first. The compiled binaries require x86-64 GNU/Linux, glibc 2.39 or newer and libgcc. Run these commands from the archive's top-level folder.

```sh
sha256sum -c MANIFEST.sha256
N="$BIN/kryzz-native-engine"
"$N" --version
"$N" catalog
"$N" replay --events
"$N" research web --dry-run < examples/web.json
"$N" research images --dry-run < examples/images.json
```

In a source checkout without the archive manifest, skip the manifest command. The replay ends with `status=simulated_protocol`, one changed file and zero external calls. The two dry runs print the exact outgoing request bodies, each with zero calls. Run the host with `--help` to see all operations. Never launch the worker on a host.

## Run the real offline workshop

Use an isolated development machine with a trusted **local** Docker Engine running Linux containers. No account, project directory, socket, evaluator or host directory goes into the builder. This archive includes neither Docker images nor third-party executables.

1. Obtain the official Linux OpenCode **2.6.7** executable independently. Verify its publisher, checksum and architecture. Have a trusted, locally installed Linux base with compatible glibc and shared libraries, a POSIX shell at `/bin/sh` and `wc` on the system path. Use a minimal base with no volumes, health check, entrypoint, accounts, service hooks, extra environment variables or preloaded configuration.
2. Prepare a separate trusted Linux verifier image with Node **24** at `/usr/local/bin/node` and `/usr/bin/prlimit`. Use an image without volumes, startup hooks, credentials or project data. Verify both local images before use. An image ID guarantees byte identity only.
3. Set `BASE` and `GRADER_TAG` to those reviewed local image references and `OPENCODE` to the verified Linux executable path. This example uses the local Linux socket. Build in a new context with exactly three files. Never use the project root as build context.

```sh
: "${BASE:?set a reviewed local base}" "${GRADER_TAG:?set a local Node 24 image}"
: "${OPENCODE:?set the verified Linux executable path}"
CTX=$(mktemp -d)
cp Dockerfile "$BIN/kryzz-native-worker" "$CTX/"
cp "$OPENCODE" "$CTX/opencode"
docker --host=unix:///var/run/docker.sock build --network=none --pull=false \
  --build-arg BASE="$BASE" -t kryzz-native:rust "$CTX"
IMAGE=$(docker --host=unix:///var/run/docker.sock image inspect --format '{{.Id}}' kryzz-native:rust)
GRADER=$(docker --host=unix:///var/run/docker.sock image inspect --format '{{.Id}}' "$GRADER_TAG")
WORKER=$(sha256sum "$BIN/kryzz-native-worker" | cut -d' ' -f1)
"$N" probe --image "$IMAGE" --worker-sha256 "$WORKER"
"$N" demo --image "$IMAGE" --worker-sha256 "$WORKER" --grader "$GRADER" --events
```

Check the probe's CLI digest against the verified executable. Use the returned capability only for display. The engine repeats the checks before each run. With `live_supported=false`, only the fixed workshop and offline replay can produce a coding result. Never weaken a guard to get a live run.

The workshop performs six turns. OpenCode counts lines, reads one file, edits it and writes two other files. A separate verifier checks the result. Inspect the last line's `grade.checks`, `reply` and `diff_sha256`. The fixture never grants approval. To exercise the four Docker-specific tests from source, keep the three pins above and run

```sh
KRYZZ_NATIVE_ID="$IMAGE" KRYZZ_WORKER_SHA256="$WORKER" KRYZZ_GRADER_ID="$GRADER" \
  cargo test --locked --offline --release --all-targets -- --include-ignored --test-threads=1
```

## Using the helper from a parent

Read [INTEGRATION.md](INTEGRATION.md) for JSON, cancellation, limits, immutable image pins, provider scope, explicit spend consent and the independent grading handoff. The host provides no automatic approval, storage, search, background watch, installation, release or fallback. Other components retain responsibility for memory, reviewer roles, regression gates and human decisions.

[VERIFICATION.md](VERIFICATION.md) records the observed run and environment limitations. [Portable contracts](contracts/CONTRACTS.md) and the two golden vectors preserve the public v0.4 reference. The reference documents describe the original command line. Use this crate's own invocation examples for the Rust transport.

Kryzz Evolution is independent of OpenCode and the API providers. Original code is distributed under [Apache-2.0](LICENSE). See [dependency notices](THIRD-PARTY-NOTICES.txt) and, in the binary archive, the Rust runtime notices. Third-party materials keep their own terms. No project data or private skills are distributed.
