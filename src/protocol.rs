//! Rust models mirroring `chaka-core/protocol/v1` ("1.0").

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrayState {
    Off,
    Proxy,
    ProxyTailnet,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    Rule,
    Global,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelMode {
    SystemProxy,
    Tun,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TailnetDriver {
    Embedded,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quota {
    pub upload_bytes: i64,
    pub download_bytes: i64,
    pub total_bytes: i64,
    pub expire_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub bound: bool,
    pub base_url: Option<String>,
    pub title: Option<String>,
    pub update_interval_secs: Option<i32>,
    pub last_refresh_unix: Option<i64>,
    pub quota: Quota,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeItem {
    pub name: String,
    pub delay_ms: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeGroup {
    pub id: String,
    pub label: String,
    pub nodes: Vec<NodeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TailnetProfile {
    pub id: String,
    pub name: String,
    pub driver: TailnetDriver,
    pub hostname: Option<String>,
    pub control_url: Option<String>,
    pub accept_routes: bool,
    pub exit_node: Option<String>,
    pub ips: Option<Vec<String>>,
    pub active: bool,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateSnapshot {
    pub connected: bool,
    pub tray_state: TrayState,
    pub mode: ProxyMode,
    pub tunnel_mode: TunnelMode,
    pub selected_node: String,
    pub account: AccountInfo,
    pub groups: Vec<NodeGroup>,
    pub tailnets: Vec<TailnetProfile>,
    pub active_tailnet_id: Option<String>,
    pub system_tailscale_available: bool,
    pub last_error: Option<String>,
    pub updated_at_unix: i64,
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
    pub id: String,
    pub version: String,
    pub result: Option<R>,
    pub error: Option<RpcError>,
}
