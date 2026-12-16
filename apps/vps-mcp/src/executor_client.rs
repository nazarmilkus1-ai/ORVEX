use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::timeout,
};

const PROTOCOL_VERSION: u16 = 1;
const MAX_FRAME_BYTES: usize = 1024 * 1024;
const DEFAULT_SOCKET_PATH: &str = "/run/orvex-admin-executor/control.sock";
const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 60_000;
const MAX_COMMAND_TIMEOUT_MS: u64 = 15 * 60 * 1_000;
const RESPONSE_GRACE_MS: u64 = 10_000;
static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
pub struct ExecCommandArgs {
    pub command: String,
    pub working_directory: Option<String>,
    pub environment: BTreeMap<String, String>,
    pub timeout_ms: Option<u64>,
    pub max_output_bytes: Option<usize>,
}

#[derive(Debug, Serialize)]
struct Request {
    protocol_version: u16,
    id: String,
    operation: Operation,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "arguments", rename_all = "snake_case")]
enum Operation {
    ExecCommand(ExecCommandArgs),
}

#[derive(Debug, Deserialize)]
struct Response {
    protocol_version: u16,
    request_id: String,
    result: ResponseResult,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
enum ResponseResult {
    Command(CommandResult),
    Error { code: String, message: String },
    Pong { service: String, version: String },
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CommandResult {
    pub exit_code: Option<i32>,
    pub termination_signal: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub duration_ms: u64,
}

fn next_request_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    let counter = REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("cmd-{timestamp}-{counter}")
}

pub async fn execute(args: ExecCommandArgs) -> Result<CommandResult, String> {
    let timeout_ms = args
        .timeout_ms
        .unwrap_or(DEFAULT_COMMAND_TIMEOUT_MS)
        .min(MAX_COMMAND_TIMEOUT_MS)
        .saturating_add(RESPONSE_GRACE_MS);
    timeout(Duration::from_millis(timeout_ms), execute_inner(args))
        .await
        .map_err(|_| "Timed out while waiting for the Privileged Executor response.".to_owned())?
}

async fn execute_inner(args: ExecCommandArgs) -> Result<CommandResult, String> {
    let request_id = next_request_id();
    let request = Request {
        protocol_version: PROTOCOL_VERSION,
        id: request_id.clone(),
        operation: Operation::ExecCommand(args),
    };

    let payload = serde_json::to_vec(&request)
        .map_err(|error| format!("Could not encode Executor request: {error}"))?;
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        return Err("Executor request exceeds the 1 MiB IPC frame limit.".to_owned());
    }
    let frame_len =
        u32::try_from(payload.len()).map_err(|_| "Executor request is too large.".to_owned())?;

    let socket_path =
        std::env::var("ORVEX_EXECUTOR_SOCKET").unwrap_or_else(|_| DEFAULT_SOCKET_PATH.to_owned());
    let mut stream = UnixStream::connect(&socket_path)
        .await
        .map_err(|error| {
            format!(
                "Could not connect to the local Privileged Executor socket ({socket_path}): {error}"
            )
        })?;

    stream
        .write_all(&frame_len.to_be_bytes())
        .await
        .map_err(|error| format!("Could not send Executor frame header: {error}"))?;
    stream
        .write_all(&payload)
        .await
        .map_err(|error| format!("Could not send Executor request: {error}"))?;
    stream
        .flush()
        .await
        .map_err(|error| format!("Could not flush Executor request: {error}"))?;

    let mut response_header = [0_u8; 4];
    stream
        .read_exact(&mut response_header)
        .await
        .map_err(|error| format!("Could not read Executor response header: {error}"))?;
    let response_len = u32::from_be_bytes(response_header) as usize;
    if response_len == 0 || response_len > MAX_FRAME_BYTES {
        return Err("Executor returned an invalid IPC response frame length.".to_owned());
    }

    let mut response_payload = vec![0_u8; response_len];
    stream
        .read_exact(&mut response_payload)
        .await
        .map_err(|error| format!("Could not read complete Executor response: {error}"))?;

    let response: Response = serde_json::from_slice(&response_payload)
        .map_err(|error| format!("Executor returned invalid JSON: {error}"))?;
    if response.protocol_version != PROTOCOL_VERSION {
        return Err(format!(
            "Executor protocol mismatch: expected {PROTOCOL_VERSION}, received {}.",
            response.protocol_version
        ));
    }
    if response.request_id != request_id {
        return Err("Executor response ID does not match the request.".to_owned());
    }

    match response.result {
        ResponseResult::Command(result) => Ok(result),
        ResponseResult::Error { code, message } => Err(format!("{code}: {message}")),
        ResponseResult::Pong { service, version } => Err(format!(
            "Executor returned an unexpected Ping response from {service} ({version})."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::next_request_id;

    #[test]
    fn request_ids_are_unique_and_protocol_safe() {
        let first = next_request_id();
        let second = next_request_id();
        assert_ne!(first, second);
        assert!(
            first
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        );
    }
}
