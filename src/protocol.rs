//! Rust models mirroring `chaka-core/protocol/v1` ("1.0") 1:1.

use serde::{Deserialize, Serialize};

use crate::flag;

pub const PROTOCOL_VERSION: &str = "1.0";
pub const DEFAULT_PROXY_GROUP: &str = "PROXY";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrayState {
    #[default]
    Off,
    Proxy,
    ProxyTailnet,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    #[default]
    Rule,
    Global,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TunnelMode {
    #[default]
    SystemProxy,
    Tun,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TailnetDriver {
    #[default]
    Embedded,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTabId {
    #[default]
    General,
    Network,
    Updates,
    Account,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStatus {
    #[default]
    Unconfigured,
    UpToDate,
    UpdateAvailable,
    UpdateRequired,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum HelperStatus {
    #[default]
    NotInstalled,
    Ready,
    Outdated,
    Incompatible,
    Legacy,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct OkResult {
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct VersionInfo {
    pub core_version: String,
    pub protocol_version: String,
    pub min_mihomo_version: String,
    pub kernel_mode: String,
    pub binary_sha256: Option<String>,
    pub pid: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct HelperInfo {
    pub status: HelperStatus,
    pub installed: bool,
    pub up_to_date: bool,
    pub legacy_detected: Option<bool>,
    pub helper_version: Option<String>,
    pub mihomo_version: Option<String>,
    pub expected_mihomo: Option<String>,
    pub binary_sha256: Option<String>,
    pub expected_sha256: Option<String>,
}

impl HelperInfo {
    pub fn needs_upgrade(&self) -> bool {
        matches!(
            self.status,
            HelperStatus::Outdated | HelperStatus::Incompatible | HelperStatus::Legacy
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DailyTrafficPoint {
    pub day: String,
    pub upload_bytes: i64,
    pub download_bytes: i64,
}

impl DailyTrafficPoint {
    pub fn total_bytes(&self) -> i64 {
        self.upload_bytes.saturating_add(self.download_bytes).max(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Quota {
    pub upload_bytes: i64,
    pub download_bytes: i64,
    pub total_bytes: i64,
    pub expire_unix: i64,
}

impl Quota {
    pub fn used_bytes(&self) -> i64 {
        self.upload_bytes.saturating_add(self.download_bytes).max(0)
    }

    pub fn is_unlimited(&self) -> bool {
        self.total_bytes <= 0
    }

    pub fn is_over_quota(&self) -> bool {
        !self.is_unlimited() && self.used_bytes() > self.total_bytes
    }

    pub fn fraction(&self) -> f64 {
        if self.is_unlimited() {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64).clamp(0.0, 1.0)
        }
    }

    pub fn used_label(&self) -> String {
        ByteFormat::human(self.used_bytes())
    }

    pub fn total_label(&self) -> String {
        if self.is_unlimited() {
            "Unlimited".to_string()
        } else {
            ByteFormat::human(self.total_bytes)
        }
    }

    pub fn percent_label(&self) -> String {
        if self.is_unlimited() {
            String::new()
        } else {
            format!("{}%", (self.fraction() * 100.0).round() as i64)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountInfo {
    pub bound: bool,
    pub code: Option<String>,
    pub expires_at: Option<String>,
    pub base_url: Option<String>,
    pub service: Option<String>,
    pub portal_url: Option<String>,
    pub delay_test_url: Option<String>,
    pub title: Option<String>,
    pub config_etag: Option<String>,
    pub update_interval_secs: Option<i32>,
    pub last_refresh_unix: Option<i64>,
    pub quota: Quota,
    pub daily_traffic: Option<Vec<DailyTrafficPoint>>,
}

impl AccountInfo {
    pub fn display_name(&self) -> &str {
        self.code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Chaka")
    }

    pub fn service_host(&self) -> Option<String> {
        if let Some(s) = self.service.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
        let raw = self.base_url.as_deref()?.trim();
        let after = raw
            .strip_prefix("https://")
            .or_else(|| raw.strip_prefix("http://"))?;
        let host_port = after.split('/').next()?.split('?').next()?;
        let host = host_port.split(':').next()?.trim();
        if host.is_empty() {
            None
        } else {
            Some(host.to_string())
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct NodeItem {
    pub name: String,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub region: Option<String>,
    pub region_flag: Option<String>,
    pub tier: Option<String>,
    pub protocol: Option<String>,
    pub encrypted: Option<bool>,
    pub delay_ms: Option<i32>,
}

impl NodeItem {
    pub fn display_title(&self) -> &str {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }

    pub fn country_code(&self) -> Option<String> {
        flag::extract_iso_code(
            self.region_flag.as_deref(),
            self.region.as_deref(),
            &self.name,
        )
    }

    pub fn flag_emoji(&self) -> String {
        if let Some(f) = self.region_flag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return f.to_string();
        }
        self.country_code()
            .and_then(|c| flag::iso_to_flag_emoji(&c))
            .unwrap_or_default()
    }

    pub fn is_encrypted(&self) -> bool {
        self.encrypted == Some(true)
    }

    pub fn compact_tag(&self) -> Option<&'static str> {
        match self.tier.as_deref()?.to_ascii_lowercase().as_str() {
            "cdn" => Some("Relay"),
            "residential" | "resi" => Some("Residential"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct NodeGroup {
    pub id: String,
    pub label: String,
    pub nodes: Vec<NodeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TailnetProfile {
    pub id: String,
    pub name: String,
    pub driver: TailnetDriver,
    pub hostname: Option<String>,
    pub control_url: Option<String>,
    pub accept_routes: bool,
    pub exit_node: Option<String>,
    pub exit_node_allow_lan_access: Option<bool>,
    pub subnet_routes: Option<Vec<String>>,
    pub ips: Option<Vec<String>>,
    pub active: bool,
    pub auth_url: Option<String>,
    pub status: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateInfo {
    pub status: UpdateStatus,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub min_version: Option<String>,
    pub download_url: Option<String>,
    pub notes_url: Option<String>,
    pub release_notes: Option<String>,
    pub sha256: Option<String>,
    pub feed_url: Option<String>,
    pub source: Option<String>,
    pub auto_check: bool,
    pub checked_at_unix: Option<i64>,
    pub error: Option<String>,
}

impl UpdateInfo {
    pub fn action_url(&self) -> Option<&str> {
        for cand in [self.download_url.as_deref(), self.notes_url.as_deref()].into_iter().flatten() {
            let trimmed = cand.trim();
            if is_http_or_https(trimmed) {
                return Some(trimmed);
            }
        }
        None
    }

    pub fn display_latest_version(&self) -> String {
        normalize_version_label(self.latest_version.as_deref())
    }

    pub fn display_min_version(&self) -> String {
        normalize_version_label(self.min_version.as_deref())
    }

    pub fn has_attention(&self) -> bool {
        matches!(
            self.status,
            UpdateStatus::UpdateAvailable | UpdateStatus::UpdateRequired
        )
    }
}

fn normalize_version_label(raw: Option<&str>) -> String {
    let s = raw.unwrap_or("").trim();
    if s.is_empty() {
        String::new()
    } else if s.starts_with('v') || s.starts_with('V') {
        s.to_string()
    } else {
        format!("v{s}")
    }
}

fn is_http_or_https(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    !host.is_empty() && !host.contains(char::is_whitespace)
}

pub fn is_safe_https_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
    else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("").split('?').next().unwrap_or("");
    !host.is_empty() && !host.contains(char::is_whitespace) && !trimmed.chars().any(|c| c.is_control())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AnnouncementInfo {
    pub id: String,
    pub title: Option<String>,
    pub url: String,
    pub dismissible: bool,
    pub once: bool,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub expires_at: Option<String>,
}

impl AnnouncementInfo {
    pub fn valid_url(&self) -> Option<&str> {
        let s = self.url.trim();
        if is_safe_https_url(s) {
            Some(s)
        } else {
            None
        }
    }

    pub fn resolved_width(&self) -> i32 {
        self.width.unwrap_or(480).clamp(320, 720)
    }

    pub fn resolved_height(&self) -> i32 {
        self.height.unwrap_or(460).clamp(340, 680)
    }

    pub fn is_expired_at_day(&self, today_ymd: &str) -> bool {
        let raw = self.expires_at.as_deref().unwrap_or("").trim();
        if raw.is_empty() {
            return false;
        }
        let date_part = raw.get(..10).unwrap_or(raw);
        if date_part.len() == 10 && today_ymd.len() == 10 {
            date_part < today_ymd
        } else {
            false
        }
    }

    pub fn is_expired(&self) -> bool {
        let now = crate::logs::utc_rfc3339_millis_now();
        let today = now.get(..10).unwrap_or("");
        self.is_expired_at_day(today)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct StateSnapshot {
    pub connected: bool,
    pub tray_state: TrayState,
    pub mode: ProxyMode,
    pub tunnel_mode: TunnelMode,
    pub tun_privileged: bool,
    pub selected_node: String,
    pub account: AccountInfo,
    pub groups: Vec<NodeGroup>,
    pub tailnets: Vec<TailnetProfile>,
    pub active_tailnet_id: Option<String>,
    pub system_tailscale_available: bool,
    pub update: Option<UpdateInfo>,
    pub announcement: Option<AnnouncementInfo>,
    pub helper: Option<HelperInfo>,
    pub last_error: Option<String>,
    pub updated_at_unix: i64,
}

impl StateSnapshot {
    pub fn active_tailnet(&self) -> Option<&TailnetProfile> {
        let id = self.active_tailnet_id.as_deref()?.trim();
        if id.is_empty() {
            return None;
        }
        self.tailnets.iter().find(|t| t.id == id)
    }

    pub fn selected_node_item(&self) -> Option<&NodeItem> {
        for group in &self.groups {
            if let Some(hit) = group.nodes.iter().find(|n| n.name == self.selected_node) {
                return Some(hit);
            }
        }
        None
    }

    pub fn is_semantically_equal(&self, other: &StateSnapshot) -> bool {
        self.connected == other.connected
            && self.tray_state == other.tray_state
            && self.mode == other.mode
            && self.tunnel_mode == other.tunnel_mode
            && self.tun_privileged == other.tun_privileged
            && self.selected_node == other.selected_node
            && self.account == other.account
            && self.groups == other.groups
            && self.tailnets == other.tailnets
            && self.active_tailnet_id == other.active_tailnet_id
            && self.system_tailscale_available == other.system_tailscale_available
            && self.update == other.update
            && self.announcement == other.announcement
            && self.helper == other.helper
            && self.last_error == other.last_error
    }
}

// --- Request / Response payloads ---

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BindAccountParams {
    pub input: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetModeParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<ProxyMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tunnel_mode: Option<TunnelMode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectNodeParams {
    pub group: String,
    pub node: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestDelaysParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DelayReport {
    pub delays: std::collections::HashMap<String, i32>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TailnetListResult {
    pub system_available: bool,
    pub active_id: Option<String>,
    pub profiles: Vec<TailnetProfile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartTailnetLoginParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    pub accept_routes: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_node: Option<String>,
    pub exit_node_allow_lan_access: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subnet_routes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddEmbeddedTailnetParams {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_url: Option<String>,
    pub accept_routes: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_node: Option<String>,
    pub exit_node_allow_lan_access: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subnet_routes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TailnetIdParams {
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TailnetOptionsParams {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_routes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_node: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_node_allow_lan_access: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subnet_routes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckUpdateParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    pub force: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetUpdateConfigParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_check: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DiagResult {
    pub ok: bool,
    pub rtt_ms: i64,
    pub client_ip: Option<String>,
    pub ip_family: Option<String>,
    pub geo: Option<String>,
    pub is_exit_ip: bool,
    pub server_time_iso: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LogEntry {
    pub seq: u64,
    pub time: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LogsTailParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsSetLevelParams {
    pub level: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LogLevelResult {
    pub log_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct RuntimeStats {
    pub core_version: String,
    pub goos: String,
    pub goarch: String,
    pub pid: i32,
    pub uptime_seconds: i64,
    pub heap_alloc_bytes: i64,
    pub heap_sys_bytes: i64,
    pub num_gc: i64,
    pub goroutines: i64,
    pub gomaxprocs: i64,
    pub upload_bytes: i64,
    pub download_bytes: i64,
    pub connections: i64,
    pub mobile_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LogsResult {
    pub entries: Vec<LogEntry>,
    pub next_seq: u64,
    pub dropped: Option<u64>,
    pub log_level: String,
    pub stats: Option<RuntimeStats>,
}

#[derive(Debug, Serialize)]
pub struct RpcRequest<P: Serialize> {
    pub id: String,
    pub version: &'static str,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<P>,
}

#[derive(Debug, Deserialize)]
pub struct RpcError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct RpcResponse<R> {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub version: String,
    pub result: Option<R>,
    pub error: Option<RpcError>,
}

pub struct ByteFormat;

impl ByteFormat {
    pub fn human(bytes: i64) -> String {
        const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        let mut scaled = bytes.max(0) as f64;
        let mut idx = 0;
        while scaled >= 1024.0 && idx < UNITS.len() - 1 {
            scaled /= 1024.0;
            idx += 1;
        }
        if idx == 0 {
            format!("{} B", scaled as i64)
        } else {
            format!("{scaled:.1} {}", UNITS[idx])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_full_state_snapshot_and_equality() {
        let json = r#"{
          "connected": true,
          "trayState": "proxy_tailnet",
          "mode": "rule",
          "tunnelMode": "tun",
          "tunPrivileged": true,
          "selectedNode": "🇯🇵DR-Hysteria2",
          "account": {
            "bound": true,
            "code": "alice",
            "expiresAt": "2027-01-01",
            "baseUrl": "https://example.com/sub/abc",
            "service": "example.com",
            "updateIntervalSecs": 3600,
            "quota": { "uploadBytes": 1073741824, "downloadBytes": 2147483648, "totalBytes": 214748364800, "expireUnix": 1800000000 },
            "dailyTraffic": [{ "day": "2026-12-28", "uploadBytes": 100, "downloadBytes": 400 }]
          },
          "groups": [
            {
              "id": "jp_direct",
              "label": "Japan",
              "nodes": [{ "name": "🇯🇵DR-Hysteria2", "title": "Hysteria2", "tier": "direct", "encrypted": true, "delayMs": 140 }]
            }
          ],
          "tailnets": [
            { "id": "home", "name": "Home", "driver": "embedded", "acceptRoutes": true, "active": true, "status": "connected", "ips": ["100.64.0.5"] }
          ],
          "activeTailnetId": "home",
          "systemTailscaleAvailable": false,
          "update": { "status": "update_required", "currentVersion": "0.2.0", "latestVersion": "0.3.1", "minVersion": "0.3.0", "downloadUrl": "https://example.com/Chaka-0.3.1-linux-amd64.tar.gz", "autoCheck": true },
          "announcement": { "id": "n1", "title": "Notice", "url": "https://notice.example.com/h5", "dismissible": true, "once": true, "width": 999, "height": 200 },
          "helper": { "status": "outdated", "installed": true, "upToDate": false, "mihomoVersion": "v1.19.35" },
          "updatedAtUnix": 1000,
          "futureField": "ignored"
        }"#;

        let snap: StateSnapshot = serde_json::from_str(json).unwrap();
        assert!(snap.connected);
        assert!(snap.tun_privileged);
        assert_eq!(snap.account.display_name(), "alice");
        assert_eq!(snap.account.service_host().as_deref(), Some("example.com"));
        assert_eq!(snap.account.quota.total_label(), "200.0 GB");
        assert_eq!(snap.selected_node_item().unwrap().country_code().as_deref(), Some("JP"));
        assert!(snap.selected_node_item().unwrap().is_encrypted());
        assert_eq!(snap.update.as_ref().unwrap().display_latest_version(), "v0.3.1");
        assert_eq!(snap.announcement.as_ref().unwrap().resolved_width(), 720);
        assert_eq!(snap.announcement.as_ref().unwrap().resolved_height(), 340);
        assert!(snap.helper.as_ref().unwrap().needs_upgrade());

        let mut ticked = snap.clone();
        ticked.updated_at_unix = 2000;
        assert!(snap.is_semantically_equal(&ticked));
    }

    #[test]
    fn decodes_logs_result_and_runtime_stats() {
        let json = r#"{
          "entries": [
            { "seq": 1, "time": "2027-01-02T01:02:03.456Z", "level": "info", "source": "core", "message": "started" },
            { "seq": 2, "time": "2027-01-02T01:02:04.000Z", "level": "warn", "source": "mihomo", "message": "retry" }
          ],
          "nextSeq": 2,
          "dropped": 0,
          "logLevel": "info",
          "stats": {
            "coreVersion": "0.2.0",
            "goos": "linux",
            "goarch": "amd64",
            "pid": 4321,
            "uptimeSeconds": 120,
            "heapAllocBytes": 1048576,
            "heapSysBytes": 2097152,
            "numGC": 7,
            "goroutines": 24,
            "gomaxprocs": 8,
            "uploadBytes": 4096,
            "downloadBytes": 8192,
            "connections": 3,
            "mobileMode": false
          }
        }"#;
        let res: LogsResult = serde_json::from_str(json).unwrap();
        assert_eq!(res.next_seq, 2);
        assert_eq!(res.log_level, "info");
        assert_eq!(res.entries.len(), 2);
        assert_eq!(res.entries[1].source, "mihomo");
        assert_eq!(res.stats.unwrap().pid, 4321);
    }

    #[test]
    fn validates_https_announcement_and_expiry() {
        let bad = AnnouncementInfo {
            id: "bad".into(),
            url: "http://example.com/notice".into(),
            ..Default::default()
        };
        assert!(bad.valid_url().is_none());

        let old = AnnouncementInfo {
            id: "old".into(),
            url: "https://example.com/notice".into(),
            expires_at: Some("2020-01-01".into()),
            ..Default::default()
        };
        assert!(old.valid_url().is_some());
        assert!(old.is_expired_at_day("2027-01-02"));
        assert!(!old.is_expired_at_day("2019-12-31"));
    }
}
