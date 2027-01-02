//! Newline-delimited JSON-RPC v1 client over Unix domain socket covering all protocol/v1 methods.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::protocol::{
    AddEmbeddedTailnetParams, BindAccountParams, CheckUpdateParams, DelayReport, DiagResult,
    LogLevelResult, LogsResult, LogsSetLevelParams, LogsTailParams, OkResult, ProxyMode,
    RpcRequest, RpcResponse, SelectNodeParams, SetModeParams, SetUpdateConfigParams,
    StartTailnetLoginParams, StateSnapshot, TailnetIdParams, TailnetListResult,
    TailnetOptionsParams, TailnetProfile, TestDelaysParams, TunnelMode, UpdateInfo, VersionInfo,
    DEFAULT_PROXY_GROUP, PROTOCOL_VERSION,
};

pub const DEFAULT_KERNEL_HELPER_SOCKET: &str = "/var/run/chaka-kernel.sock";

static NEXT_REQ_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct DaemonClient {
    socket_path: String,
    timeout: Duration,
}

#[allow(dead_code)]
impl DaemonClient {
    pub fn new(socket_path: impl Into<String>) -> Self {
        Self {
            socket_path: socket_path.into(),
            timeout: Duration::from_secs(20),
        }
    }

    pub fn with_timeout(socket_path: impl Into<String>, timeout: Duration) -> Self {
        Self {
            socket_path: socket_path.into(),
            timeout,
        }
    }

    pub fn socket_path(&self) -> &str {
        &self.socket_path
    }

    pub fn call<P, R>(&self, method: &str, params: Option<P>) -> Result<R, String>
    where
        P: Serialize,
        R: DeserializeOwned,
    {
        let mut stream = UnixStream::connect(Path::new(&self.socket_path))
            .map_err(|e| format!("connect {}: {e}", self.socket_path))?;
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));

        let id = format!("linux-{}", NEXT_REQ_ID.fetch_add(1, Ordering::Relaxed));
        let req = RpcRequest {
            id,
            version: PROTOCOL_VERSION,
            method: method.to_string(),
            params,
        };
        let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        line.push('\n');
        stream
            .write_all(line.as_bytes())
            .map_err(|e| format!("write {method}: {e}"))?;
        stream
            .flush()
            .map_err(|e| format!("flush {method}: {e}"))?;

        let mut reader = BufReader::new(stream);
        let mut resp_line = String::new();
        reader
            .read_line(&mut resp_line)
            .map_err(|e| format!("read {method}: {e}"))?;
        if resp_line.trim().is_empty() {
            return Err(format!("empty response from daemon for {method}"));
        }
        let resp: RpcResponse<R> =
            serde_json::from_str(&resp_line).map_err(|e| format!("invalid response for {method}: {e}"))?;
        if let Some(err) = resp.error {
            return Err(format!("{}: {}", err.code, err.message));
        }
        resp.result
            .ok_or_else(|| format!("empty RPC result for {method}"))
    }

    pub fn get_version(&self) -> Result<VersionInfo, String> {
        self.call::<(), VersionInfo>("core.version", None)
    }

    pub fn fetch_state(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("state.get", None)
    }

    pub fn bind_account(&self, input: &str) -> Result<StateSnapshot, String> {
        self.call(
            "account.bind",
            Some(BindAccountParams {
                input: input.to_string(),
            }),
        )
    }

    pub fn refresh_account(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("account.refresh", None)
    }

    pub fn unbind_account(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("account.unbind", None)
    }

    pub fn connect(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("proxy.connect", None)
    }

    pub fn disconnect(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("proxy.disconnect", None)
    }

    pub fn set_mode(
        &self,
        mode: Option<ProxyMode>,
        tunnel_mode: Option<TunnelMode>,
    ) -> Result<StateSnapshot, String> {
        self.call("proxy.setMode", Some(SetModeParams { mode, tunnel_mode }))
    }

    pub fn select_node(&self, node: &str) -> Result<StateSnapshot, String> {
        self.call(
            "proxy.selectNode",
            Some(SelectNodeParams {
                group: DEFAULT_PROXY_GROUP.to_string(),
                node: node.to_string(),
            }),
        )
    }

    pub fn test_delays(
        &self,
        url: Option<String>,
        nodes: Option<Vec<String>>,
    ) -> Result<DelayReport, String> {
        self.call("proxy.testDelays", Some(TestDelaysParams { url, nodes }))
    }

    pub fn reconcile_network(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("network.reconcile", None)
    }

    pub fn list_tailnets(&self) -> Result<TailnetListResult, String> {
        self.call::<(), TailnetListResult>("tailnet.list", None)
    }

    pub fn add_embedded_tailnet(
        &self,
        params: AddEmbeddedTailnetParams,
    ) -> Result<TailnetProfile, String> {
        self.call("tailnet.addEmbedded", Some(params))
    }

    pub fn start_tailnet_login(
        &self,
        params: StartTailnetLoginParams,
    ) -> Result<TailnetProfile, String> {
        self.call("tailnet.startLogin", Some(params))
    }

    pub fn cancel_tailnet_login(&self, id: &str) -> Result<StateSnapshot, String> {
        self.call("tailnet.cancelLogin", Some(TailnetIdParams { id: id.into() }))
    }

    pub fn remove_tailnet(&self, id: &str) -> Result<TailnetListResult, String> {
        self.call("tailnet.remove", Some(TailnetIdParams { id: id.into() }))
    }

    pub fn switch_tailnet(&self, id: &str) -> Result<StateSnapshot, String> {
        self.call("tailnet.switch", Some(TailnetIdParams { id: id.into() }))
    }

    pub fn disconnect_tailnet(&self) -> Result<StateSnapshot, String> {
        self.call::<(), StateSnapshot>("tailnet.disconnect", None)
    }

    pub fn set_tailnet_options(
        &self,
        params: TailnetOptionsParams,
    ) -> Result<TailnetProfile, String> {
        self.call("tailnet.setOptions", Some(params))
    }

    pub fn run_diag(&self) -> Result<DiagResult, String> {
        self.call::<(), DiagResult>("diag.run", None)
    }

    pub fn check_update(&self, params: CheckUpdateParams) -> Result<UpdateInfo, String> {
        self.call("update.check", Some(params))
    }

    pub fn set_update_config(&self, auto_check: bool) -> Result<UpdateInfo, String> {
        self.call(
            "update.setConfig",
            Some(SetUpdateConfigParams {
                auto_check: Some(auto_check),
            }),
        )
    }

    pub fn tail_logs(
        &self,
        after_seq: Option<u64>,
        limit: Option<i32>,
        level: Option<String>,
        source: Option<String>,
    ) -> Result<LogsResult, String> {
        self.call(
            "logs.tail",
            Some(LogsTailParams {
                after_seq,
                limit,
                level,
                source,
            }),
        )
    }

    pub fn clear_logs(&self) -> Result<OkResult, String> {
        self.call::<(), OkResult>("logs.clear", None)
    }

    pub fn set_log_level(&self, level: &str) -> Result<LogLevelResult, String> {
        self.call(
            "logs.setLevel",
            Some(LogsSetLevelParams {
                level: level.to_string(),
            }),
        )
    }

    pub fn shutdown(&self) -> Result<OkResult, String> {
        self.call::<(), OkResult>("core.shutdown", None)
    }
}

pub fn send_shutdown_sync(socket_path: &str, timeout: Duration) -> bool {
    DaemonClient::with_timeout(socket_path, timeout)
        .shutdown()
        .is_ok()
}

pub fn send_kernel_stop_sync(helper_socket: &str, timeout: Duration) -> bool {
    DaemonClient::with_timeout(helper_socket, timeout)
        .call::<(), serde_json::Value>("kernel.stop", None)
        .is_ok()
}
