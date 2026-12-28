//! Opt-in public HEAD checks. No code downloads, cache writes or skill activation.
//! GitHub's SHA-only representation omits commit messages, file lists and patches.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Read,
    sync::{mpsc, Mutex},
    thread,
    time::{Duration, Instant},
};
use ureq::{
    config::Config,
    http::{Request, Response, StatusCode},
};

pub const PINS: [(&str, &str); 2] = [
    (
        "wshobson/agents",
        "6bd882757248cbe78282d8625b61fec169bf3045",
    ),
    (
        "miqdadbadjuber/anti-slop",
        "52d3fb00f8a7b66d34e0fdafd381920914e59c41",
    ),
];

const WALL_LIMIT: Duration = Duration::from_secs(5);
const MAX_BODY: usize = 42; // Exactly 40 hex digits plus an optional LF or CRLF.

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceStatus {
    pub state: String,
    pub pin: String,
}

fn request(index: usize) -> Option<Request<()>> {
    let repo = PINS.get(index)?.0;
    Request::get(format!("https://api.github.com/repos/{repo}/commits/HEAD"))
        .header("User-Agent", "Kryzz-Evolution-Skill-Check")
        .header("Accept", "application/vnd.github.sha")
        .header("Accept-Encoding", "identity")
        .header("Connection", "close")
        .body(())
        .ok()
}

fn config(remaining: Duration) -> Config {
    Config::builder()
        .https_only(true)
        .proxy(None) // Override ureq's default environment proxy discovery.
        .max_redirects(0)
        .max_response_header_size(16 * 1024)
        .timeout_global(Some(remaining))
        .build()
}

fn response_pin(response: Response<impl Read>) -> Option<String> {
    let headers = response.headers();
    if response.status() != StatusCode::OK
        || headers
            .get_all("content-encoding")
            .iter()
            .any(|v| v != "identity")
        || headers
            .get_all("transfer-encoding")
            .iter()
            .any(|v| v != "chunked")
        || headers.get_all("transfer-encoding").iter().count() > 1
        || headers.get_all("content-length").iter().count() > 1
    {
        return None;
    }
    let length = match headers.get("content-length") {
        None => None,
        Some(h) if !headers.contains_key("transfer-encoding") => match h.as_bytes() {
            b"40" => Some(40),
            b"41" => Some(41),
            b"42" => Some(42),
            _ => return None,
        },
        _ => return None,
    };
    // Read one byte beyond the maximum to reject a valid prefix plus extra data.
    let mut data = Vec::with_capacity(MAX_BODY + 1);
    response
        .into_body()
        .take((MAX_BODY + 1) as u64)
        .read_to_end(&mut data)
        .ok()?;
    if length.is_some_and(|n| n != data.len()) {
        return None;
    }
    let oid = data
        .strip_suffix(b"\r\n")
        .or_else(|| data.strip_suffix(b"\n"))
        .unwrap_or(&data);
    if oid.len() == 40
        && oid != [b'0'; 40]
        && oid.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        String::from_utf8(oid.to_vec()).ok()
    } else {
        None
    }
}

fn fetch(index: usize, deadline: Instant) -> Option<String> {
    // Avoid overlapping checks for the same repository in a long-lived process.
    static BUSY: [Mutex<()>; PINS.len()] = [const { Mutex::new(()) }; PINS.len()];
    let _guard = BUSY.get(index)?.try_lock().ok()?;
    let req = request(index)?;
    let remaining = deadline.checked_duration_since(Instant::now())?;
    let response = config(remaining).new_agent().run(req).ok()?;
    response_pin(response.map(|body| body.into_reader()))
}

/// Return one status per pinned repository within a single shared budget.
/// Zero means no network. Timeouts and malformed replies carry no remote text.
pub fn check_sources(timeout: Duration) -> BTreeMap<String, SourceStatus> {
    check_with(timeout, fetch)
}

fn check_with(
    timeout: Duration,
    probe: impl Fn(usize, Instant) -> Option<String> + Send + Copy + 'static,
) -> BTreeMap<String, SourceStatus> {
    // Leave part of the caller's budget for waking a scheduled thread and
    // returning the map. Both network calls and the receiver share one cutoff.
    let budget = timeout.min(WALL_LIMIT);
    let reserve = (budget / 20).min(Duration::from_millis(100));
    let deadline = Instant::now() + (budget - reserve);
    let (tx, rx) = mpsc::channel();
    let mut result = BTreeMap::new();
    for (index, (repo, _)) in PINS.iter().copied().enumerate() {
        result.insert(
            repo.to_string(),
            SourceStatus {
                state: "offline".into(),
                pin: String::new(),
            },
        );
        if Instant::now() >= deadline {
            continue;
        }
        let tx = tx.clone();
        // Dropping the handle detaches the worker. Never join a blocked DNS or
        // socket operation. Late results cannot write to the caller's map.
        let _ = thread::Builder::new().spawn(move || {
            let pin = probe(index, deadline);
            if Instant::now() <= deadline {
                let _ = tx.send((repo, pin));
            }
        });
    }
    drop(tx);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok((repo, pin)) = rx.recv_timeout(left) else {
            break;
        };
        if let Some(pin) = pin {
            result.insert(
                repo.to_string(),
                SourceStatus {
                    state: "checked".into(),
                    pin,
                },
            );
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn body(data: &[u8]) -> Response<&[u8]> {
        Response::new(data)
    }

    #[test]
    fn fixed_anonymous_sha_requests() {
        assert_eq!(
            PINS,
            [
                (
                    "wshobson/agents",
                    "6bd882757248cbe78282d8625b61fec169bf3045"
                ),
                (
                    "miqdadbadjuber/anti-slop",
                    "52d3fb00f8a7b66d34e0fdafd381920914e59c41"
                ),
            ]
        );
        for (i, (repo, _)) in PINS.iter().enumerate() {
            let req = request(i).unwrap();
            assert_eq!(req.method(), "GET");
            assert_eq!(
                req.uri().to_string(),
                format!("https://api.github.com/repos/{repo}/commits/HEAD")
            );
            assert_eq!(req.headers().len(), 4);
            assert_eq!(req.headers()["accept"], "application/vnd.github.sha");
            assert_eq!(req.headers()["accept-encoding"], "identity");
            assert_eq!(req.headers()["user-agent"], "Kryzz-Evolution-Skill-Check");
            assert_eq!(req.headers()["connection"], "close");
        }
        assert!(request(PINS.len()).is_none());
        let timeout = Duration::from_millis(20);
        let cfg = config(timeout);
        assert!(cfg.https_only());
        assert!(!cfg.tls_config().disable_verification());
        assert!(cfg.proxy().is_none());
        assert_eq!(cfg.max_redirects(), 0);
        assert_eq!(cfg.max_response_header_size(), 16 * 1024);
        assert_eq!(cfg.timeouts().global, Some(timeout));
    }

    #[test]
    fn only_one_lowercase_sha_is_accepted() {
        let good = PINS[0].1;
        for suffix in ["", "\n", "\r\n"] {
            let text = format!("{good}{suffix}");
            assert_eq!(response_pin(body(text.as_bytes())).as_deref(), Some(good));
        }
        let invalid = [
            good.to_uppercase(),
            "g".repeat(40),
            "0".repeat(40),
            "a".repeat(39),
            "a".repeat(41),
            format!("{good}\n\n"),
            format!("{good} "),
            format!(r#"{{"sha":"{good}"}}"#),
        ];
        for value in invalid {
            assert!(response_pin(body(value.as_bytes())).is_none());
        }
        assert!(response_pin(body(&[0xff; 40])).is_none());
    }

    #[test]
    fn redirects_and_errors_cannot_supply_a_pin() {
        for code in [204, 301, 302, 307, 308, 401, 403, 404, 429, 500] {
            let mut reader = Cursor::new(PINS[0].1.as_bytes());
            let response = Response::builder()
                .status(code)
                .header("Location", "https://invalid.example")
                .body(&mut reader)
                .unwrap();
            assert!(response_pin(response).is_none());
            assert_eq!(reader.position(), 0);
        }
    }

    #[test]
    fn capped_reads_and_invalid_lengths() {
        let mut reader = Cursor::new(format!("{}\r\n{}", PINS[0].1, "x".repeat(50_000)));
        assert!(response_pin(Response::new(&mut reader)).is_none());
        assert_eq!(reader.position(), 43);
        for (key, value) in [
            ("Content-Length", "999999"),
            ("Content-Length", "40, 40"),
            ("Content-Length", "42"),
            ("Content-Encoding", "gzip"),
            ("Transfer-Encoding", "gzip"),
        ] {
            let reply = Response::builder()
                .header(key, value)
                .body(PINS[0].1.as_bytes())
                .unwrap();
            assert!(response_pin(reply).is_none());
        }
        let ambiguous = Response::builder()
            .header("Content-Length", "40")
            .header("Transfer-Encoding", "chunked")
            .body(PINS[0].1.as_bytes())
            .unwrap();
        assert!(response_pin(ambiguous).is_none());
    }

    #[test]
    fn zero_budget_skips_all_requests() {
        let results = check_with(Duration::ZERO, |_, _| panic!("unexpected request"));
        assert_eq!(results.len(), 2);
        for (repo, _) in PINS {
            assert_eq!(
                serde_json::to_value(&results[repo]).unwrap(),
                serde_json::json!({"state":"offline","pin":""})
            );
        }
    }

    #[test]
    fn deadline_includes_a_blocked_lookup_and_keeps_the_fast_peer() {
        let start = Instant::now();
        let results = check_with(Duration::from_millis(120), |i, _| {
            if i == 0 {
                thread::sleep(Duration::from_secs(2));
            }
            Some(PINS[i].1.to_string())
        });
        assert!(start.elapsed() < Duration::from_secs(1));
        assert_eq!(results[PINS[0].0].state, "offline");
        assert_eq!(results[PINS[0].0].pin, "");
        assert_eq!(results[PINS[1].0].state, "checked");
        assert_eq!(results[PINS[1].0].pin, PINS[1].1);
    }
}
