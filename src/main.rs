mod ipc;
mod protocol;

use ipc::DaemonClient;
use protocol::{StateSnapshot, PROTOCOL_VERSION};

pub const DEFAULT_APP_ID: &str = "xyz.asumi.chaka";

pub fn app_id() -> &'static str {
    match option_env!("CHAKA_BUNDLE_ID") {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                DEFAULT_APP_ID
            } else {
                trimmed
            }
        }
        None => DEFAULT_APP_ID,
    }
}

fn main() {
    let sock = std::env::var("CHAKA_SOCKET").unwrap_or_else(|_| "/run/chaka/chaka.sock".into());
    println!(
        "Chaka Linux client (app_id={}, protocol v{PROTOCOL_VERSION}, socket={sock})",
        app_id()
    );

    let client = DaemonClient::new(&sock);
    match client.call::<(), StateSnapshot>("state.get", None) {
        Ok(state) => println!("connected={} tray={:?}", state.connected, state.tray_state),
        Err(err) => eprintln!("daemon unreachable (expected before service starts): {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::app_id;

    #[test]
    fn app_id_is_non_empty_reverse_dns() {
        let id = app_id();
        assert!(!id.is_empty());
        assert!(id.contains('.'));
        assert!(!id.contains(char::is_whitespace));
    }
}
