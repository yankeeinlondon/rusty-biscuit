//! Shared fixtures for the CLI integration tests.

use std::net::TcpListener;
use std::sync::OnceLock;

/// An `HTTPS_PROXY` value that makes every outbound HTTPS request fail at
/// once with a transport error, so a command under test reads "unavailable"
/// without touching the network.
///
/// A closed port is not enough: under WSL2's mirrored networking with the
/// Hyper-V firewall on, a SYN to a closed IPv4 loopback port is dropped
/// rather than refused, and the request waits out its whole timeout (10 s for
/// the authority reader). A live listener that accepts and closes each
/// connection ends the proxy tunnel immediately on every OS.
pub fn offline_proxy() -> &'static str {
    static PROXY: OnceLock<String> = OnceLock::new();
    PROXY.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the offline proxy");
        let address = listener.local_addr().expect("offline proxy address");
        std::thread::spawn(move || {
            for connection in listener.incoming() {
                drop(connection);
            }
        });
        format!("http://{address}")
    })
}
