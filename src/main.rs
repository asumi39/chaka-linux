mod ipc;
mod protocol;

use ipc::DaemonClient;
use protocol::{StateSnapshot, PROTOCOL_VERSION};

fn main() {
    let sock = std::env::var("CHAKA_SOCKET").unwrap_or_else(|_| "/run/chaka/chaka.sock".into());
    println!("Chaka Linux client (protocol v{PROTOCOL_VERSION}, socket={sock})");

    let client = DaemonClient::new(&sock);
    match client.call::<(), StateSnapshot>("state.get", None) {
        Ok(state) => println!("connected={} tray={:?}", state.connected, state.tray_state),
        Err(err) => eprintln!("daemon unreachable (expected before service starts): {err}"),
    }
}
