//! Newline-delimited JSON-RPC v1 client over Unix domain socket.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::protocol::{RpcRequest, RpcResponse, PROTOCOL_VERSION};

pub struct DaemonClient {
    socket_path: String,
}

impl DaemonClient {
    pub fn new(socket_path: impl Into<String>) -> Self {
        Self {
            socket_path: socket_path.into(),
        }
    }

    pub fn call<P, R>(&self, method: &str, params: Option<P>) -> Result<R, String>
    where
        P: Serialize,
        R: DeserializeOwned,
    {
        let mut stream = UnixStream::connect(Path::new(&self.socket_path))
            .map_err(|e| format!("connect {}: {e}", self.socket_path))?;
        let req = RpcRequest {
            id: "linux-1".to_string(),
            version: PROTOCOL_VERSION,
            method: method.to_string(),
            params,
        };
        let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        line.push('\n');
        stream.write_all(line.as_bytes()).map_err(|e| e.to_string())?;

        let mut reader = BufReader::new(stream);
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line).map_err(|e| e.to_string())?;
        let resp: RpcResponse<R> =
            serde_json::from_str(&resp_line).map_err(|e| format!("invalid response: {e}"))?;
        if let Some(err) = resp.error {
            return Err(format!("{}: {}", err.code, err.message));
        }
        resp.result.ok_or_else(|| "empty RPC result".to_string())
    }
}
