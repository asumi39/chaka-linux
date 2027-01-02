//! Linux XDG paths, desktop integration, URI handler registration, and single-instance IPC.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::Command;
use std::thread;

use crate::identity;
use crate::protocol::is_safe_https_url;

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
        .join("chaka")
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local").join("share"))
        .join("chaka")
}

pub fn runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        PathBuf::from(dir).join("chaka")
    } else {
        PathBuf::from(format!("/tmp/chaka-{}", identity::current_uid()))
    }
}

pub fn daemon_socket_path() -> String {
    if let Ok(explicit) = std::env::var("CHAKA_SOCKET") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    runtime_dir()
        .join("chaka.sock")
        .to_string_lossy()
        .to_string()
}

pub fn ui_socket_path() -> PathBuf {
    runtime_dir().join("ui.sock")
}

pub fn autostart_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    base.join("autostart")
        .join(format!("{}.desktop", identity::app_id()))
}

pub fn desktop_entry_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local").join("share"));
    base.join("applications")
        .join(format!("{}.desktop", identity::app_id()))
}

pub fn desktop_entry_content(exec_path: &str, silent: bool) -> String {
    let app_id = identity::app_id();
    let exec_line = if silent {
        format!("\"{}\" --silent", escape_desktop_value(exec_path))
    } else {
        format!("\"{}\" %u", escape_desktop_value(exec_path))
    };
    let mut lines = vec![
        "[Desktop Entry]".to_string(),
        "Type=Application".to_string(),
        "Name=Chaka".to_string(),
        "Comment=Minimal cross-platform proxy and Tailnet client".to_string(),
        format!("Exec={exec_line}"),
        format!("Icon={app_id}"),
        "Terminal=false".to_string(),
        "Categories=Network;".to_string(),
        format!("StartupWMClass={app_id}"),
    ];
    if !silent {
        lines.push("MimeType=x-scheme-handler/chaka;x-scheme-handler/asumi;".to_string());
    } else {
        lines.push("X-GNOME-Autostart-enabled=true".to_string());
    }
    lines.push(String::new());
    lines.join("\n")
}

fn escape_desktop_value(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn sync_autostart(enabled: bool) -> Result<(), String> {
    let path = autostart_path();
    if !enabled {
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir autostart: {e}"))?;
    }
    let body = desktop_entry_content(&exe.to_string_lossy(), true);
    fs::write(&path, body).map_err(|e| format!("write autostart: {e}"))
}

pub fn register_uri_schemes() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let path = desktop_entry_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = desktop_entry_content(&exe.to_string_lossy(), false);
    if fs::write(&path, body).is_ok() {
        let desktop_name = format!("{}.desktop", identity::app_id());
        let _ = Command::new("xdg-mime")
            .args(["default", &desktop_name, "x-scheme-handler/chaka"])
            .status();
        let _ = Command::new("xdg-mime")
            .args(["default", &desktop_name, "x-scheme-handler/asumi"])
            .status();
    }
}

pub fn open_external_https(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    if !is_safe_https_url(trimmed) {
        return false;
    }
    Command::new("xdg-open").arg(trimmed).spawn().is_ok()
}

/// Returns true if an existing primary instance accepted our forwarded args.
pub fn forward_args_to_primary(args: &[String]) -> bool {
    let sock = ui_socket_path();
    let Ok(mut stream) = UnixStream::connect(&sock) else {
        return false;
    };
    let payload = if args.is_empty() {
        "__raise__\n".to_string()
    } else {
        format!("{}\n", args.join("\n"))
    };
    stream.write_all(payload.as_bytes()).is_ok()
}

pub fn start_single_instance_listener<F>(on_lines: F)
where
    F: Fn(Vec<String>) + Send + 'static,
{
    let sock = ui_socket_path();
    if let Some(parent) = sock.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&sock);
    let Ok(listener) = UnixListener::bind(&sock) else {
        return;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&sock, fs::Permissions::from_mode(0o600));
    }

    thread::spawn(move || {
        for incoming in listener.incoming() {
            let Ok(stream) = incoming else { continue };
            let reader = BufReader::new(stream);
            let lines: Vec<String> = reader
                .lines()
                .map_while(Result::ok)
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !lines.is_empty() {
                on_lines(lines);
            }
        }
    });
}

pub fn cleanup_ui_socket() {
    let _ = fs::remove_file(ui_socket_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_sets_silent_and_mime_correctly() {
        let autostart = desktop_entry_content("/usr/local/bin/chaka", true);
        assert!(autostart.contains("--silent"));
        assert!(autostart.contains("X-GNOME-Autostart-enabled=true"));
        assert!(!autostart.contains("MimeType="));

        let app = desktop_entry_content("/usr/local/bin/chaka", false);
        assert!(app.contains("x-scheme-handler/chaka"));
        assert!(app.contains("x-scheme-handler/asumi"));
        assert!(app.contains("%u"));
    }
}
