//! Single-use HTTPS channel. A withdrawal cannot refund an already sent request.
//! Disallow delayed writes (including a late DNS result or TLS handshake).
use super::Service;
use crate::Project;
use anyhow::{ensure, Context, Result};
use std::{
    io::{ErrorKind, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
use ureq::unversioned::{
    resolver::DefaultResolver,
    transport::{
        Buffers, ConnectionDetails, Connector, NextTimeout, RustlsConnector, TcpConnector,
        Transport as Wire,
    },
};

const FAILURE:&str="Direct HTTPS request failed, timed out or returned an invalid response. A call may have been billed.";
const LIMIT: usize = 524288;

#[derive(Clone)]
pub(super) struct Credential(String);

impl Credential {
    pub(super) fn in_bytes(&self, b: &[u8]) -> bool {
        std::str::from_utf8(b).is_ok_and(|s| s.contains(self.0.as_str()))
    }
}

#[derive(Clone, Default)]
pub(super) struct Transport {
    // No test URL override, credential or custom CA exists in a release binary.
    #[cfg(test)]
    pub(super) local: Option<(u16, Vec<u8>)>,
}

#[cfg(test)]
pub(super) const TEST_CREDENTIAL: &str = "synthetic-bearer-for-loopback-only";

#[derive(Clone, Debug)]
struct Cutoff {
    withdrawn: Arc<AtomicBool>,
    end: Instant,
}
impl Cutoff {
    fn check(&self) -> Result<(), ureq::Error> {
        if self.withdrawn.load(Ordering::SeqCst) || Instant::now() >= self.end {
            return Err(ureq::Error::Io(ErrorKind::ConnectionAborted.into()));
        }
        Ok(())
    }
}
struct WithdrawOnExit(Arc<AtomicBool>);
impl Drop for WithdrawOnExit {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug)]
struct Guard<T> {
    io: T,
    cutoff: Cutoff,
}
impl<T: Wire> Connector<T> for Cutoff {
    type Out = Guard<T>;
    fn connect(
        &self,
        _: &ConnectionDetails<'_>,
        chained: Option<T>,
    ) -> Result<Option<Guard<T>>, ureq::Error> {
        self.check()?;
        Ok(chained.map(|io| Guard {
            io,
            cutoff: self.clone(),
        }))
    }
}
impl<T: Wire> Wire for Guard<T> {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.io.buffers()
    }
    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        self.cutoff.check()?;
        self.io.transmit_output(amount, timeout)
    }
    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        self.cutoff.check()?;
        self.io.await_input(timeout)
    }
    fn is_open(&mut self) -> bool {
        self.cutoff.check().is_ok() && self.io.is_open()
    }
}

impl Transport {
    pub(super) fn credential(&self, service: Service) -> Result<Credential> {
        #[cfg(not(test))]
        let value = std::env::var(service.credential_env).ok();
        #[cfg(test)]
        let value = self.local.as_ref().map(|_| TEST_CREDENTIAL.to_owned());
        let value = value
            .filter(|s| {
                (16..=512).contains(&s.len())
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            })
            // Only static, reviewed diagnostics can cross the CLI's redaction boundary.
            .context(match service.provider {
                "openrouter" => "Set a valid OPENROUTER_API_KEY in the sending process.",
                "deepseek" => "Set a valid DEEPSEEK_API_KEY in the sending process.",
                "openai" => "Set a valid OPENAI_API_KEY in the sending process.",
                _ => "Unsupported direct provider.",
            })?;
        Ok(Credential(value))
    }

    pub(super) fn post(
        &self,
        p: &Project,
        id: &str,
        service: Service,
        credential: &Credential,
        body: Vec<u8>,
        end: Instant,
    ) -> Result<Vec<u8>> {
        let active = || -> Result<()> {
            p.check()?;
            let fresh = Project::open_read(p.root.parent().context("No private home.")?, &p.name)?
                .context("Direct project is no longer available.")?;
            ensure!(
                fresh.data["apps"]["tickets"][id]["state"] == "sending",
                "Direct job cancelled. Prior calls may have been billed."
            );
            Ok(())
        };
        active()?;
        let withdrawn = Arc::<AtomicBool>::default();
        let _guard = WithdrawOnExit(withdrawn.clone());
        let cutoff = Cutoff { withdrawn, end };
        let (sender, receiver) = mpsc::sync_channel(1);
        let service_client = self.clone();
        let key = credential.clone();
        std::thread::Builder::new()
            .spawn(move || {
                // Do not surface remote text, error bodies, header values or URLs.
                let response = service_client.send(service, key, body, cutoff).ok();
                let _ = sender.send(response);
            })
            .map_err(|_| anyhow::anyhow!(FAILURE))?;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            ensure!(!left.is_zero(), FAILURE);
            match receiver.recv_timeout(left.min(Duration::from_millis(60))) {
                Ok(bytes) => {
                    active()?;
                    return bytes.context(FAILURE);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => active()?,
                Err(mpsc::RecvTimeoutError::Disconnected) => anyhow::bail!(FAILURE),
            }
        }
    }

    fn send(
        &self,
        service: Service,
        key: Credential,
        body: Vec<u8>,
        cutoff: Cutoff,
    ) -> Result<Vec<u8>> {
        cutoff.check()?;
        let remaining = cutoff.end.saturating_duration_since(Instant::now());
        let connect = remaining.min(Duration::from_secs(10));
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .proxy(None)
            .max_redirects(0)
            .max_idle_connections(0)
            .max_response_header_size(16384)
            .timeout_global(Some(remaining))
            .timeout_connect(Some(connect))
            .timeout_resolve(Some(connect))
            .timeout_send_request(Some(remaining))
            .timeout_send_body(Some(remaining))
            .timeout_recv_response(Some(remaining))
            .timeout_recv_body(Some(remaining));
        #[cfg(not(test))]
        let url = service.endpoint;
        #[cfg(test)]
        let (config, url) = {
            let (port, root) = self
                .local
                .as_ref()
                .context("Test transport requires loopback.")?;
            let cert = ureq::tls::Certificate::from_pem(root)?;
            let tls = ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::new_with_certs(&[cert]))
                .build();
            let path = service.endpoint.parse::<ureq::http::Uri>()?;
            (
                config.tls_config(tls),
                format!("https://127.0.0.1:{port}{}", path.path()),
            )
        };
        let chain =
            ().chain(TcpConnector::default())
                .chain(cutoff)
                .chain(RustlsConnector::default());
        let agent = ureq::Agent::with_parts(config.build(), chain, DefaultResolver::default());
        let mut auth = ureq::http::HeaderValue::from_str(&format!("Bearer {}", key.0))?;
        auth.set_sensitive(true);
        let mut response = agent
            .post(url)
            .header("Authorization", auth)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .header("Accept-Encoding", "identity")
            .header("Connection", "close")
            .send(body)?;
        ensure!(response.status() == 200, FAILURE);
        let h = response.headers();
        let mime = h
            .get("content-type")
            .context(FAILURE)?
            .to_str()?
            .to_ascii_lowercase()
            .replace(' ', "");
        ensure!(
            h.get_all("content-type").iter().count() == 1
                && matches!(
                    mime.as_str(),
                    "application/json" | "application/json;charset=utf-8"
                )
                && !h.contains_key("content-encoding")
                && h.get_all("content-length").iter().count() <= 1
                && h.get_all("transfer-encoding").iter().count() <= 1,
            FAILURE
        );
        if let Some(enc) = h.get("transfer-encoding") {
            ensure!(
                !h.contains_key("content-length") && enc.to_str()?.eq_ignore_ascii_case("chunked"),
                FAILURE
            );
        }
        let len = h
            .get("content-length")
            .map(|v| v.to_str()?.parse::<usize>().map_err(anyhow::Error::from))
            .transpose()?;
        ensure!(len.is_none_or(|n| n <= LIMIT), FAILURE);
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= LIMIT && len.is_none_or(|n| n == bytes.len()),
            FAILURE
        );
        Ok(bytes)
    }
}
