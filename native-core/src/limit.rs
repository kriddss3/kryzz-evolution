use crate::wire::{R, ensure};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
static STOP: AtomicBool = AtomicBool::new(false);
pub fn install() -> R<()> {
    ctrlc::set_handler(|| STOP.store(true, Ordering::SeqCst)).map_err(|_| "signal_unavailable")
}
#[derive(Clone, Copy)]
pub struct Limit(Instant);
impl Limit {
    pub fn seconds(n: u64) -> Self {
        Self(Instant::now() + Duration::from_secs(n))
    }
    pub fn left(self) -> R<Duration> {
        ensure(!STOP.load(Ordering::SeqCst), "cancelled")?;
        self.0
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or("timeout")
    }
    pub fn shorter(self, n: u64) -> Self {
        Self(self.0.min(Self::seconds(n).0))
    }
    pub fn receive<T>(self, rx: &Receiver<T>) -> R<T> {
        loop {
            let poll = self.left()?.min(Duration::from_millis(40));
            match rx.recv_timeout(poll) {
                Ok(x) => return Ok(x),
                Err(RecvTimeoutError::Disconnected) => return Err("transport_closed"),
                _ => {}
            }
        }
    }
}
