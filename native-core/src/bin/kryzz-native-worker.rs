//! Linux image entry point. Deliberately separate from the host, fixtures and authorized network client.
#[cfg(target_os = "linux")]
#[path = "../wire.rs"]
#[allow(dead_code)]
mod wire;
#[cfg(target_os = "linux")]
#[path = "../worker.rs"]
mod worker;
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    #[cfg(target_os = "linux")]
    if worker::run().is_ok() {
        return;
    }
    std::process::exit(78)
}
