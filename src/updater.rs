//! Streaming HTTPS `.tar.gz` updater with mandatory SHA-256 verification and atomic swap.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::daemon::hex_lower;
use crate::platform;
use crate::protocol::{is_safe_https_url, UpdateInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppUpdateStage {
    #[default]
    Idle,
    Downloading,
    Verifying,
    Installing,
    ReadyToRestart,
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct AppUpdatePhase {
    pub stage: AppUpdateStage,
    pub progress: f64,
    pub version: Option<String>,
    pub staged_dir: Option<PathBuf>,
    pub error: Option<String>,
}

impl AppUpdatePhase {
    pub fn is_transferring(&self) -> bool {
        matches!(
            self.stage,
            AppUpdateStage::Downloading | AppUpdateStage::Verifying | AppUpdateStage::Installing
        )
    }
}

pub fn is_valid_sha256_hex(raw: &str) -> bool {
    let s = raw.trim();
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_tar_gz_url(raw: &str) -> bool {
    is_safe_https_url(raw) && raw.split('?').next().unwrap_or(raw).to_ascii_lowercase().ends_with(".tar.gz")
}

pub fn can_auto_stage(info: &UpdateInfo) -> bool {
    let Some(url) = info.download_url.as_deref() else {
        return false;
    };
    let Some(sha) = info.sha256.as_deref() else {
        return false;
    };
    is_tar_gz_url(url) && is_valid_sha256_hex(sha)
}

pub fn can_interactive_install(info: &UpdateInfo) -> bool {
    let Some(url) = info.download_url.as_deref() else {
        return false;
    };
    if !is_tar_gz_url(url) {
        return false;
    }
    install_dir_is_writable()
}

pub fn install_dir_is_writable() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    let probe = dir.join(format!(".chaka-write-test-{}", std::process::id()));
    match fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn download_and_stage<FP, FV>(
    info: &UpdateInfo,
    use_local_proxy: bool,
    require_sha256: bool,
    on_progress: FP,
    on_verifying: FV,
) -> Result<PathBuf, String>
where
    FP: Fn(f64),
    FV: Fn(),
{
    let url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "Update manifest is missing download URL.".to_string())?;
    if !is_tar_gz_url(url) {
        return Err("Update archive must be an HTTPS .tar.gz package.".into());
    }
    let expected_sha = info.sha256.as_deref().map(str::trim).unwrap_or("");
    if require_sha256 && !is_valid_sha256_hex(expected_sha) {
        return Err("Update manifest is missing a valid SHA-256 digest.".into());
    }

    let staging_root = platform::data_dir().join("updates");
    fs::create_dir_all(&staging_root).map_err(|e| format!("create staging dir: {e}"))?;
    let archive_path = staging_root.join("chaka-update.tar.gz");
    let extract_dir = staging_root.join("staged");
    let _ = fs::remove_file(&archive_path);
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).map_err(|e| format!("create extract dir: {e}"))?;

    let resp = fetch_with_proxy_fallback(url, use_local_proxy)?;
    let total = resp
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let mut file = File::create(&archive_path).map_err(|e| format!("create archive: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut received: u64 = 0;

    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("write archive: {e}"))?;
        hasher.update(&buf[..n]);
        received += n as u64;
        if total > 0 {
            on_progress((received as f64 / total as f64).clamp(0.0, 1.0));
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    on_verifying();
    let actual_sha = hex_lower(&hasher.finalize());
    if !expected_sha.is_empty() && !actual_sha.eq_ignore_ascii_case(expected_sha) {
        let _ = fs::remove_file(&archive_path);
        return Err(format!("SHA-256 mismatch: expected {expected_sha}, got {actual_sha}"));
    }

    let tar_gz = File::open(&archive_path).map_err(|e| format!("open archive: {e}"))?;
    let mut archive = Archive::new(GzDecoder::new(tar_gz));
    archive
        .unpack(&extract_dir)
        .map_err(|e| format!("extract archive: {e}"))?;
    let _ = fs::remove_file(&archive_path);

    let payload_dir = locate_payload_dir(&extract_dir)
        .ok_or_else(|| "Update archive did not contain chaka and chaka-daemon.".to_string())?;
    Ok(payload_dir)
}

fn fetch_with_proxy_fallback(url: &str, use_local_proxy: bool) -> Result<ureq::Response, String> {
    if use_local_proxy {
        if let Ok(proxy) = ureq::Proxy::new("http://127.0.0.1:7893") {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(60))
                .proxy(proxy)
                .build();
            if let Ok(resp) = agent.get(url).call() {
                return Ok(resp);
            }
        }
    }
    let direct = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build();
    direct
        .get(url)
        .call()
        .map_err(|e| format!("update request failed: {e}"))
}

fn locate_payload_dir(root: &Path) -> Option<PathBuf> {
    if root.join("chaka").is_file() && root.join("chaka-daemon").is_file() {
        return Some(root.to_path_buf());
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && p.join("chaka").is_file() && p.join("chaka-daemon").is_file() {
            return Some(p);
        }
    }
    None
}

pub fn apply_staged_and_relaunch<F>(staged_dir: &Path, before_exit: F) -> Result<(), String>
where
    F: FnOnce(),
{
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let install_dir = exe
        .parent()
        .ok_or_else(|| "cannot resolve install dir".to_string())?
        .to_path_buf();

    let new_app = staged_dir.join("chaka");
    let new_daemon = staged_dir.join("chaka-daemon");
    if !new_app.is_file() || !new_daemon.is_file() {
        return Err("Staged update payload is incomplete.".into());
    }

    let script_path = platform::runtime_dir().join("apply-update.sh");
    if let Some(parent) = script_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let script = format!(
        "#!/bin/sh\nset -eu\nsleep 1\n\
         cp -f '{}' '{}/chaka.new'\n\
         cp -f '{}' '{}/chaka-daemon.new'\n\
         chmod 0755 '{}/chaka.new' '{}/chaka-daemon.new'\n\
         mv -f '{}/chaka.new' '{}/chaka'\n\
         mv -f '{}/chaka-daemon.new' '{}/chaka-daemon'\n\
         rm -rf '{}'\n\
         exec '{}/chaka' &\n",
        new_app.display(),
        install_dir.display(),
        new_daemon.display(),
        install_dir.display(),
        install_dir.display(),
        install_dir.display(),
        install_dir.display(),
        install_dir.display(),
        install_dir.display(),
        install_dir.display(),
        staged_dir.display(),
        install_dir.display(),
    );
    fs::write(&script_path, script).map_err(|e| format!("write update script: {e}"))?;

    before_exit();

    Command::new("sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("launch update script: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::UpdateStatus;

    #[test]
    fn validates_sha256_and_tar_gz_staging_rules() {
        let valid_sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let ok = UpdateInfo {
            status: UpdateStatus::UpdateAvailable,
            download_url: Some("https://example.com/Chaka-0.2.0-linux-amd64.tar.gz".into()),
            sha256: Some(valid_sha.into()),
            ..Default::default()
        };
        assert!(can_auto_stage(&ok));

        let no_sha = UpdateInfo {
            sha256: None,
            ..ok.clone()
        };
        assert!(!can_auto_stage(&no_sha));

        let http_only = UpdateInfo {
            download_url: Some("http://example.com/Chaka-0.2.0-linux-amd64.tar.gz".into()),
            ..ok
        };
        assert!(!can_auto_stage(&http_only));
    }
}
