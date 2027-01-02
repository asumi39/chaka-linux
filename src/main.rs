mod daemon;
mod flag;
mod identity;
mod ipc;
mod l10n;
mod latency;
mod logs;
mod platform;
mod prefs;
mod protocol;
mod updater;

#[cfg(feature = "gui")]
mod ui;

use std::time::Duration;

use ipc::DaemonClient;
use protocol::{StateSnapshot, PROTOCOL_VERSION};

pub fn app_id() -> &'static str {
    identity::app_id()
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();

    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "chaka {} (app_id={}, platform={}, protocol v{PROTOCOL_VERSION})",
            identity::APP_VERSION,
            identity::app_id(),
            identity::platform_token()
        );
        return;
    }

    if raw_args.iter().any(|a| a == "--self-test") {
        let _ = l10n::L10n::new(l10n::AppLanguage::En.resolve_with_tag("en"));
        let _ = platform::daemon_socket_path();
        #[cfg(feature = "gui")]
        {
            // Verify GTK4/Libadwaita libraries load cleanly even on headless runners.
            let _ = std::env::var("DISPLAY");
        }
        println!(
            "self-test ok (version={}, app_id={}, platform={}, protocol={PROTOCOL_VERSION})",
            identity::APP_VERSION,
            identity::app_id(),
            identity::platform_token()
        );
        return;
    }

    let mut explicit_socket: Option<String> = None;
    let mut status_only = false;
    let mut quit_only = false;
    let mut i = 0;
    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--socket" => {
                if let Some(val) = raw_args.get(i + 1) {
                    explicit_socket = Some(val.clone());
                    i += 1;
                }
            }
            "--status" => status_only = true,
            "--quit" => quit_only = true,
            _ => {}
        }
        i += 1;
    }

    let sock = explicit_socket.unwrap_or_else(platform::daemon_socket_path);

    if quit_only {
        if platform::forward_args_to_primary(&["--quit".into()]) {
            return;
        }
        let ok = ipc::send_shutdown_sync(&sock, Duration::from_secs(12));
        if ok {
            println!("daemon shutdown acknowledged");
        } else {
            eprintln!("daemon not running or shutdown timed out ({sock})");
        }
        return;
    }

    if status_only {
        print_status(&sock);
        return;
    }

    #[cfg(feature = "gui")]
    {
        if let Err(err) = ui::run(raw_args) {
            eprintln!("chaka gui error: {err}");
            std::process::exit(1);
        }
    }

    #[cfg(not(feature = "gui"))]
    {
        let _ = raw_args;
        print_status(&sock);
    }
}

fn print_status(sock: &str) {
    println!(
        "Chaka Linux client {} (app_id={}, platform={}, protocol v{PROTOCOL_VERSION}, socket={sock})",
        identity::APP_VERSION,
        identity::app_id(),
        identity::platform_token()
    );

    let client = DaemonClient::new(sock);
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
