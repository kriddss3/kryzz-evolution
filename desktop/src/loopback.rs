//! Test-only one-shot OpenAI-compatible endpoint. The listener never dials out.
//! It only accepts a small JSON POST on IPv4 loopback and never stores headers.
use rustls::{
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer},
    ServerConfig, ServerConnection, StreamOwned,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Copy, Clone, Debug)]
pub enum Case {
    Good,
    BadAnswer,
    Rejected,
    Stall,
    FailedCheck,
}

pub struct Endpoint {
    pub received: mpsc::Receiver<Value>,
    done: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

fn body(reader: &mut impl BufRead) -> Value {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.starts_with("POST ") && line.contains("/chat/completions "));
    let mut length = None;
    for _ in 0..48 {
        line.clear();
        let n = reader.read_line(&mut line).unwrap();
        assert!((2..=4096).contains(&n));
        if line == "\r\n" {
            break;
        }
        let (key, value) = line.trim_end().split_once(':').unwrap();
        if key.eq_ignore_ascii_case("content-length") {
            assert!(length.is_none());
            length = Some(value.trim().parse::<usize>().unwrap());
        }
    }
    let mut bytes = vec![0; length.filter(|v| *v < 1024 * 1024).unwrap()];
    reader.read_exact(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).expect("Expected a JSON transport")
}

fn response(request: &Value, case: Case) -> (&'static str, Value) {
    if matches!(case, Case::Rejected) {
        // A provider error body must never be rendered, written to the ledger or passed to another command.
        return (
            "401 Unauthorized",
            json!({"error":{"message":"UNTRUSTED_PROVIDER_ERROR"}}),
        );
    }
    let packet = request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|msg| {
            let text = msg["content"].as_str()?;
            let packet: Value = serde_json::from_str(text).ok()?;
            (packet["schema"] == "kryzz.exchange/v2").then_some(packet)
        })
        .expect("Expected the public exchange as a JSON message");
    let msg = if matches!(case, Case::BadAnswer) {
        json!({"ticket":packet["ticket"],"changes":[{"path":"notes.txt","content":"denied\n"}]})
    } else {
        let file = if matches!(case, Case::FailedCheck) {
            "export function cost(n) {\n  return Math.max(1, n);\n}\n"
        } else {
            "export function cost(n) {\n  return Math.max(0, n);\n}\n"
        };
        json!({"ticket":packet["ticket"],"changes":[{"path":"src/rate.js","content":file},
            {"path":"index.html","content":"<output>0</output> USD\n"}]})
    };
    (
        "200 OK",
        json!({"id":"test-only","object":"chat.completion","created":1,"model":request["model"],
        "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":msg.to_string()}}],
        "usage":{"prompt_tokens":123,"completion_tokens":67,"total_tokens":190}}),
    )
}
impl Endpoint {
    pub fn start(case: Case) -> Self {
        let dir = std::path::PathBuf::from(
            std::env::var_os("KRYZZ_TEST_TLS_DIR")
                .expect("Use the isolated loopback-only test build"),
        );
        let key = PrivateKeyDer::from_pem_file(dir.join("leaf.key")).unwrap();
        let cert = CertificateDer::from_pem_file(dir.join("leaf.pem")).unwrap();
        #[allow(deprecated)]
        let tls = Arc::new(
            ServerConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![cert], key)
                .unwrap(),
        );
        let tcp = TcpListener::bind(("127.0.0.1", 38174)).unwrap();
        tcp.set_nonblocking(true).unwrap();
        let (tx, received) = mpsc::channel();
        let done = Arc::<AtomicBool>::default();
        let stop = done.clone();
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(180);
            let mut hits = 0;
            while !stop.load(Ordering::Acquire) && Instant::now() < deadline {
                let Ok((socket, peer)) = tcp.accept() else {
                    thread::sleep(Duration::from_millis(12));
                    continue;
                };
                assert!(peer.ip().is_loopback());
                hits += 1;
                assert_eq!(hits, 1, "Unexpected provider retry");
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut input = BufReader::new(StreamOwned::new(
                    ServerConnection::new(tls.clone()).unwrap(),
                    socket,
                ));
                let data = body(&mut input);
                tx.send(data.clone()).unwrap();
                if matches!(case, Case::Stall) {
                    let socket = &input.get_ref().sock;
                    socket.set_nonblocking(true).unwrap();
                    while !stop.load(Ordering::Acquire) && Instant::now() < deadline {
                        if matches!(socket.peek(&mut [0]), Ok(0)) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(15));
                    }
                    continue;
                }
                let (status, answer) = response(&data, case);
                let json = answer.to_string();
                let socket = input.get_mut();
                write!(socket,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",json.len()).unwrap();
            }
        });
        Self {
            received,
            done,
            handle: Some(handle),
        }
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let result = handle.join();
            if !thread::panicking() {
                result.unwrap();
            }
        }
    }
}
