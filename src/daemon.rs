//! User-space chaka-daemon lifecycle manager and PolicyKit systemd TUN helper installer.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::identity;
use crate::ipc::{self, DaemonClient, DEFAULT_KERNEL_HELPER_SOCKET};
use crate::platform;
use crate::protocol::VersionInfo;

pub const HELPER_UNIT_NAME: &str = "chaka-kernel-helper.service";
pub const HELPER_UNIT_PATH: &str = "/etc/systemd/system/chaka-kernel-helper.service";
pub const HELPER_BIN_PATH: &str = "/usr/local/lib/chaka/chaka-daemon";

pub struct DaemonManager {
    child: Mutex<Option<Child>>,
    data_dir: PathBuf,
    socket_path: String,
}

impl DaemonManager {
    pub fn new(data_dir: PathBuf, socket_path: String) -> Self {
        Self {
            child: Mutex::new(None),
            data_dir,
            socket_path,
        }
    }

    pub fn default_local() -> Self {
        let data_dir = std::env::var_os("CHAKA_DATA_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(platform::data_dir);
        let socket_path = platform::daemon_socket_path();
        Self::new(data_dir, socket_path)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn socket_path(&self) -> &str {
        &self.socket_path
    }

    pub fn ensure_running(&self, client: &DaemonClient) -> Result<VersionInfo, String> {
        let bundled = find_daemon_binary();
        let expected_sha = bundled.as_deref().and_then(|p| sha256_file_hex(p).ok());

        if let Ok(ver) = client.get_version() {
            let matches_sha = match (&expected_sha, &ver.binary_sha256) {
                (Some(exp), Some(cur)) if !cur.is_empty() => exp.eq_ignore_ascii_case(cur),
                _ => true,
            };
            if matches_sha {
                return Ok(ver);
            }
            // Silently refresh user-space daemon when bundled BinarySHA256 changed.
            let _ = ipc::send_shutdown_sync(&self.socket_path, Duration::from_secs(6));
            thread::sleep(Duration::from_millis(350));
        }

        let Some(bin) = bundled else {
            return Err("Could not locate chaka-daemon binary next to chaka or in PATH.".into());
        };
        if let Some(parent) = Path::new(&self.socket_path).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::create_dir_all(&self.data_dir);

        let mut cmd = Command::new(&bin);
        cmd.arg("--socket")
            .arg(&self.socket_path)
            .arg("--data-dir")
            .arg(&self.data_dir)
            .arg("--kernel-helper-socket")
            .arg(DEFAULT_KERNEL_HELPER_SOCKET)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let spawned = cmd
            .spawn()
            .map_err(|e| format!("failed to start {}: {e}", bin.display()))?;
        if let Ok(mut guard) = self.child.lock() {
            *guard = Some(spawned);
        }

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut last_err = String::from("timeout waiting for chaka-daemon");
        while Instant::now() < deadline {
            match client.get_version() {
                Ok(ver) => return Ok(ver),
                Err(e) => {
                    last_err = e;
                    thread::sleep(Duration::from_millis(120));
                }
            }
        }
        Err(format!("chaka-daemon did not become ready: {last_err}"))
    }

    pub fn shutdown_daemon_sync(&self) {
        let ok = ipc::send_shutdown_sync(&self.socket_path, Duration::from_secs(12));
        if !ok {
            let _ = ipc::send_kernel_stop_sync(DEFAULT_KERNEL_HELPER_SOCKET, Duration::from_secs(5));
        }
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let deadline = Instant::now() + Duration::from_secs(2);
                while Instant::now() < deadline {
                    if let Ok(Some(_)) = child.try_wait() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    pub fn install_or_upgrade_helper(&self) -> Result<(), String> {
        let Some(src) = find_daemon_binary() else {
            return Err("Could not locate chaka-daemon binary to install helper service.".into());
        };
        let uid = identity::current_uid();
        let unit = render_helper_unit(uid);
        let tmp_unit = platform::runtime_dir().join(HELPER_UNIT_NAME);
        if let Some(parent) = tmp_unit.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&tmp_unit, unit).map_err(|e| format!("write temp unit: {e}"))?;

        let script = format!(
            "set -eu; \
             mkdir -p /usr/local/lib/chaka /var/lib/chaka /var/run; \
             install -m 0755 {} {HELPER_BIN_PATH}; \
             install -m 0644 {} {HELPER_UNIT_PATH}; \
             systemctl daemon-reload; \
             systemctl enable --now {HELPER_UNIT_NAME}; \
             systemctl restart {HELPER_UNIT_NAME}",
            shell_quote(&src.to_string_lossy()),
            shell_quote(&tmp_unit.to_string_lossy()),
        );
        let status = Command::new("pkexec")
            .args(["sh", "-c", &script])
            .output()
            .map_err(|e| format!("pkexec unavailable: {e}"))?;
        let _ = fs::remove_file(&tmp_unit);
        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "Privileged helper installation cancelled or failed.".into()
            } else {
                stderr
            });
        }
        Ok(())
    }

    pub fn uninstall_helper(&self) -> Result<(), String> {
        let script = format!(
            "set -eu; \
             systemctl disable --now {HELPER_UNIT_NAME} 2>/dev/null || true; \
             rm -f {HELPER_UNIT_PATH} {HELPER_BIN_PATH} {DEFAULT_KERNEL_HELPER_SOCKET}; \
             systemctl daemon-reload"
        );
        let status = Command::new("pkexec")
            .args(["sh", "-c", &script])
            .output()
            .map_err(|e| format!("pkexec unavailable: {e}"))?;
        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "Privileged helper removal cancelled or failed.".into()
            } else {
                stderr
            });
        }
        Ok(())
    }
}

pub fn render_helper_unit(uid: u32) -> String {
    format!(
        "[Unit]\n\
         Description=Chaka Privileged TUN Kernel Helper\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         Type=simple\n\
         RuntimeDirectory=chaka-kernel\n\
         StateDirectory=chaka\n\
         StateDirectoryMode=0700\n\
         AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_CHOWN CAP_DAC_OVERRIDE CAP_FOWNER\n\
         CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_CHOWN CAP_DAC_OVERRIDE CAP_FOWNER\n\
         NoNewPrivileges=true\n\
         ProtectHome=true\n\
         PrivateTmp=true\n\
         ExecStart={HELPER_BIN_PATH} --kernel-helper --socket {DEFAULT_KERNEL_HELPER_SOCKET} --socket-uid {uid} --data-dir /var/lib/chaka\n\
         Restart=on-failure\n\
         RestartSec=2\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    )
}

pub fn find_daemon_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("CHAKA_DAEMON_BIN") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("chaka-daemon");
            if sibling.is_file() {
                return Some(sibling);
            }
            let lib_rel = dir.join("../lib/chaka/chaka-daemon");
            if lib_rel.is_file() {
                return Some(lib_rel);
            }
        }
    }
    for cand in [
        "/usr/local/lib/chaka/chaka-daemon",
        "/usr/lib/chaka/chaka-daemon",
        "/usr/local/bin/chaka-daemon",
        "/usr/bin/chaka-daemon",
    ] {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join("chaka-daemon");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_lower(&hasher.finalize()))
}

pub fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn shell_quote(raw: &str) -> String {
    let escaped = raw.replace('\'', "'\"'\"'");
    format!("'{escaped}'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_helper_unit_with_socket_uid_and_caps() {
        let unit = render_helper_unit(1001);
        assert!(unit.contains("--kernel-helper"));
        assert!(unit.contains("--socket-uid 1001"));
        assert!(unit.contains("CAP_NET_ADMIN"));
        assert!(unit.contains(DEFAULT_KERNEL_HELPER_SOCKET));
    }
}
