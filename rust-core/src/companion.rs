//! Verified, zero-call operations of the separately distributed Rust helper.
//! No generic argv, environment forwarding or subprocess accepting project data.
use anyhow::{ensure, Result};
use clap::{Args, Subcommand, ValueEnum};
use serde_json::{json, Value};
use std::path::PathBuf;

const AVAILABLE: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
const ENGINE: &str = "3828f7fca0df840babdd94fdb1bf87a33202f660c1ecd8156ecff1c04625e9ba";
const WORKER: &str = "06fd677641797354ef724adadf256a4917c7cab38f7f102ae9d58800c40ce5b5";

pub fn capabilities() -> Value {
    json!({"protocol":"0.4.0","platform_supported":AVAILABLE,"installation":"unchecked",
        "catalog":AVAILABLE,"probe":AVAILABLE,"replay_events":AVAILABLE,
        "parallel_dry_run":AVAILABLE,"live":false,"worker_sha256":WORKER,
        "engine_sha256":AVAILABLE.then_some(ENGINE)})
}

#[derive(Args)]
pub struct Native {
    /// Approved absolute Linux helper path. Defaults to a sibling of this CLI.
    #[arg(long, global = true)]
    executable: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Check the helper identity, version and exact supported services, offline.
    Catalog,
    /// Reconcile an isolated, synthetic protocol replay. No project or Docker.
    Replay {
        /// Emit verified JSON Lines after reconciliation, then the summary.
        #[arg(long)]
        events: bool,
    },
    /// Check a trusted local Linux builder image. Never pull or dispatch a run.
    Probe {
        #[arg(long)]
        image: String,
        #[arg(long)]
        worker_sha256: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Web,
    Images,
}

#[derive(Args)]
pub struct Research {
    #[arg(value_enum)]
    kind: Kind,
    /// JSON file containing only a public search objective and parameters.
    #[arg(long)]
    request: PathBuf,
    /// Required. No paid search route is exposed by this CLI.
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    executable: Option<PathBuf>,
}

pub fn native(args: &Native, as_json: bool) -> Result<Value> {
    ensure!(
        as_json || !matches!(args.action, Action::Replay { events: true }),
        "Use --json for event output."
    );
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return linux::dispatch(args);
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    anyhow::bail!("The companion requires the reviewed Linux x86-64 build.");
}

pub fn research(args: &Research) -> Result<Value> {
    ensure!(args.dry_run, "Live research is unavailable.");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return linux::preview(args);
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    anyhow::bail!("The companion requires the reviewed Linux x86-64 build.");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux {
    use super::*;
    use crate::{container, desktop, digest, parse, read, sha, slug, snapshot};
    use anyhow::Context;
    use std::{
        io::Write,
        os::unix::fs::PermissionsExt,
        path::Path,
        process::Stdio,
        time::{Duration, Instant},
    };

    const INVALID: &str =
        "Unverified or unavailable native companion. No live operation was requested.";
    const CATALOG: &str = "864cbb21fe8002dccb3d64d3f85c2cd527c3f09148f90195e33fcd8139d48b4d";
    // The portable 0.4.0 replay is immutable. Only its cycle, UTC times and
    // elapsed duration vary. Pin the complete remainder, including usage and
    // all event fields, so new or extra data can never reach the event sink.
    const REPLAY: &str = "44bc17ab363b33d9609d9984dbfa648bfa6a9e52c35a1fdeffdd3731fb72d670";

    struct Helper {
        path: PathBuf,
        cwd: tempfile::TempDir,
    }

    impl Helper {
        fn new(path: Option<&Path>) -> Result<Self> {
            let path = match path {
                Some(p) => p.to_owned(),
                None => std::env::current_exe()?.with_file_name("kryzz-native-engine"),
            };
            let cwd = tempfile::Builder::new()
                .prefix("kryzz-native-")
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir_in("/tmp")?;
            let this = Self { path, cwd };
            ensure!(this.call(&["--version"], vec![], 4)? == b"0.4.0\n", INVALID);
            Ok(this)
        }

        fn call(&self, args: &[&str], input: Vec<u8>, seconds: u64) -> Result<Vec<u8>> {
            let (mut cmd, _held) = desktop::pinned_engine(&self.path, ENGINE, self.cwd.path())
                .map_err(|_| anyhow::anyhow!(INVALID))?;
            cmd.args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            // Null stderr cannot block. Concurrent bounded pipes, checked exit
            // status and a hard deadline are shared with Docker transport.
            let bytes = container::transport(
                None,
                cmd,
                input,
                128 * 1024,
                Instant::now() + Duration::from_secs(seconds),
            )
            .map_err(|_| anyhow::anyhow!(INVALID))?;
            ensure!(bytes.ends_with(b"\n") && !bytes.contains(&b'\r'), INVALID);
            Ok(bytes)
        }

        fn one(&self, args: &[&str], input: Vec<u8>, seconds: u64) -> Result<Value> {
            let bytes = self.call(args, input, seconds)?;
            ensure!(!bytes[..bytes.len() - 1].contains(&b'\n'), INVALID);
            parse(&bytes)
        }
    }

    fn hex(s: &str) -> bool {
        s.len() == 64
            && s.bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
    }

    pub(super) fn dispatch(args: &Native) -> Result<Value> {
        let helper = Helper::new(args.executable.as_deref())?;
        match &args.action {
            Action::Catalog => {
                let v = helper.one(&["catalog"], vec![], 5)?;
                ensure!(digest(&v) == CATALOG, INVALID);
                Ok(v)
            }
            Action::Probe {
                image,
                worker_sha256,
            } => {
                ensure!(
                    worker_sha256 == WORKER && image.strip_prefix("sha256:").is_some_and(hex),
                    "Supply a local image ID and the reviewed worker SHA-256."
                );
                let v = helper.one(
                    &["probe", "--image", image, "--worker-sha256", WORKER],
                    vec![],
                    45,
                )?;
                ensure!(
                    v["schema"] == "kryzz.native-probe/v1"
                        && v["worker"] == WORKER
                        && v["image"] == *image
                        && matches!(
                            v["cli"].as_str(),
                            Some("opencode v2.6.7" | "2.6.7" | "v2.6.7")
                        )
                        && v["cli_sha256"].as_str().is_some_and(hex)
                        && v["live_supported"].is_boolean()
                        && v.as_object().is_some_and(|o| o.len() == 6),
                    INVALID
                );
                Ok(v)
            }
            Action::Replay { events } => {
                let raw = helper.call(&["replay", "--events"], vec![], 10)?;
                let (frames, summary) = reconcile(&raw)?;
                if *events {
                    let mut out = std::io::stdout().lock();
                    for frame in frames {
                        writeln!(out, "{frame}")?;
                    }
                    out.flush()?;
                }
                Ok(summary)
            }
        }
    }

    fn reconcile(bytes: &[u8]) -> Result<(Vec<Value>, Value)> {
        let bytes = bytes.strip_suffix(b"\n").context(INVALID)?;
        ensure!(bytes.iter().filter(|&&b| b == b'\n').count() == 7, INVALID);
        let mut frames = bytes
            .split(|b| *b == b'\n')
            .map(parse)
            .collect::<Result<Vec<_>>>()?;
        let result = frames.pop().context(INVALID)?;
        ensure!(
            result["schema"] == "kryzz.native-result/v1"
                && result["approved"] == false
                && result["kind"] == "replay"
                && result["grade"].is_null()
                && result["proof"]["fixture"] == true
                && result["proof"]["calls"] == 0
                && result["diff_sha256"] == sha(result["diff"].as_str().context(INVALID)?),
            INVALID
        );
        let feed = &result["feed"];
        let cycle = feed["cycle"].as_str().context(INVALID)?;
        slug(cycle)?;
        ensure!(
            cycle
                .strip_prefix("cycle-")
                .is_some_and(|s| s.len() == 10 && s.bytes().all(|b| b.is_ascii_hexdigit())),
            INVALID
        );
        let mut fixed = result.clone();
        let elapsed = fixed["proof"]
            .as_object_mut()
            .context(INVALID)?
            .remove("elapsed_ms")
            .context(INVALID)?;
        ensure!(elapsed.as_u64().is_some_and(|n| n <= 10000), INVALID);
        fixed["feed"]
            .as_object_mut()
            .context(INVALID)?
            .remove("cycle");
        for (i, frame) in frames.iter().enumerate() {
            let event = &feed["events"][i];
            let mut expected = feed.clone();
            expected["cursor"] = json!(i + 1);
            expected["state"] = event["stage"].clone();
            expected["events"] = json!([event]);
            ensure!(*frame == expected && event["seq"] == i + 1, INVALID);
            let ts = event["at"].as_str().context(INVALID)?;
            let at =
                time::OffsetDateTime::parse(ts, &time::format_description::well_known::Rfc3339)
                    .context(INVALID)?;
            ensure!(at.offset().is_utc() && ts.len() <= 30, INVALID);
            fixed["feed"]["events"][i]
                .as_object_mut()
                .context(INVALID)?
                .remove("at");
        }
        ensure!(digest(&fixed) == REPLAY, INVALID);
        // Never turn a simulation into a project answer, evidence or proposal.
        let summary = json!({"schema":"kryzz.native-replay/v1","status":result["status"],
            "feed":feed,"fixture":true,"calls":0,"approved":false,
            "diff_sha256":result["diff_sha256"],"engine_sha256":ENGINE});
        Ok((frames, summary))
    }

    pub(super) fn preview(args: &Research) -> Result<Value> {
        let data = read(&snapshot::local(&args.request)?, 8192)?;
        let query = parse(&data)?;
        ensure!(query.is_object(), INVALID);
        let kind = match args.kind {
            Kind::Web => "web",
            Kind::Images => "images",
        };
        let endpoint = match args.kind {
            Kind::Web => "https://api.parallel.ai/v1/search",
            Kind::Images => "https://api.parallel.ai/v1/images/search",
        };
        let helper = Helper::new(args.executable.as_deref())?;
        let result = helper.one(&["research", kind, "--dry-run"], data, 10)?;
        ensure!(
            result["endpoint"] == endpoint
                && result["calls"] == 0
                && result["request"]["objective"] == query["objective"]
                && result["request"]["search_queries"] == query["search_queries"]
                && result.as_object().is_some_and(|m| m.len() == 3),
            INVALID
        );
        Ok(result)
    }

    #[test]
    #[ignore = "Requires the reviewed standalone 0.4.0 Linux engine"]
    fn rejects_mutated_frames_and_results() {
        let path = std::env::var_os("KRYZZ_TEST_NATIVE").unwrap();
        let helper = Helper::new(Some(Path::new(&path))).unwrap();
        let bytes = helper.call(&["replay", "--events"], vec![], 10).unwrap();
        reconcile(&bytes).unwrap();
        let raw = String::from_utf8(bytes).unwrap();
        for (old, new) in [
            ("\"parent_id\":null", "\"parent_id\":\"external\""),
            ("\"cursor\":2", "\"cursor\":1"),
            ("\"approved\":false", "\"approved\":true"),
            ("\"fixture\":true", "\"fixture\":false"),
            ("\"view.js\"", "\"other.js\""),
            ("\"tool\":\"write\"", "\"tool\":\"read\""),
            ("\"seq\":1", "\"seq\":1,\"seq\":1"),
        ] {
            let altered = raw.replace(old, new);
            assert_ne!(raw, altered);
            assert!(reconcile(altered.as_bytes()).is_err());
        }
        assert!(reconcile(raw.trim_end().as_bytes()).is_err());
    }
}
