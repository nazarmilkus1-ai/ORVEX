mod command;
mod protocol;

use std::{
    error::Error,
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use protocol::{
    Operation, PROTOCOL_VERSION, Request, Response, ResponseResult, read_frame, validate_request,
    write_frame,
};
use tokio::{
    net::{UnixListener, UnixStream},
    signal::unix::{SignalKind, signal},
    sync::Semaphore,
    task::JoinSet,
    time::timeout,
};
use tracing_subscriber::EnvFilter;

const DEFAULT_SOCKET_PATH: &str = "/run/orvex-admin-executor/control.sock";
const MAX_CONNECTIONS: usize = 16;
const REQUEST_READ_TIMEOUT: Duration = Duration::from_secs(10);

fn gateway_uid_from_env() -> Result<u32, Box<dyn Error + Send + Sync>> {
    let raw = std::env::var("ORVEX_GATEWAY_UID")
        .map_err(|_| "ORVEX_GATEWAY_UID must be set to the dedicated Gateway UID")?;
    let uid = raw.parse::<u32>()?;
    if uid == 0 {
        return Err("ORVEX_GATEWAY_UID must not be root".into());
    }
    Ok(uid)
}

fn validate_socket_parent(path: &Path) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "socket path must have a parent",
        )
    })?;
    let metadata = fs::symlink_metadata(parent)?;
    if !metadata.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "socket parent must be a real directory",
        ));
    }
    if metadata.uid() != 0 || metadata.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "socket parent must be root-owned and not group/world writable",
        ));
    }
    Ok(())
}

async fn bind_socket(path: &Path) -> io::Result<UnixListener> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "executor socket path must be absolute",
        ));
    }
    validate_socket_parent(path)?;

    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.file_type().is_socket() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "executor socket path exists and is not a Unix socket",
                ));
            }
            match UnixStream::connect(path).await {
                Ok(_active_connection) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AddrInUse,
                        "another executor is already listening on the socket",
                    ));
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                    ) =>
                {
                    fs::remove_file(path)?;
                }
                Err(error) => return Err(error),
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let listener = UnixListener::bind(path)?;
    if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(0o660)) {
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(listener)
}

fn validation_error_result(error: protocol::ValidationError) -> ResponseResult {
    let (code, message) = match error {
        protocol::ValidationError::UnsupportedVersion => (
            "unsupported_version",
            "The requested IPC protocol version is not supported.",
        ),
        protocol::ValidationError::InvalidRequestId => (
            "invalid_request_id",
            "The request ID must contain 1-128 ASCII letters, digits, '_' or '-'.",
        ),
        protocol::ValidationError::EmptyCommand => (
            "empty_command",
            "The command must contain non-empty text and no NUL byte.",
        ),
        protocol::ValidationError::CommandTooLong => {
            ("command_too_long", "The command exceeds the 64 KiB limit.")
        }
        protocol::ValidationError::InvalidWorkingDirectory => (
            "invalid_working_directory",
            "The working directory must be non-empty and contain no NUL byte.",
        ),
        protocol::ValidationError::TooManyEnvironmentVariables => (
            "too_many_environment_variables",
            "The request exceeds the environment variable count limit.",
        ),
        protocol::ValidationError::InvalidEnvironmentKey => (
            "invalid_environment_key",
            "Environment keys must use ASCII letters, digits and underscores, and start with a letter or underscore.",
        ),
        protocol::ValidationError::InvalidEnvironmentValue => (
            "invalid_environment_value",
            "An environment value exceeds the size limit or contains a NUL byte.",
        ),
        protocol::ValidationError::InvalidTimeout => (
            "invalid_timeout",
            "The timeout must be between 1 millisecond and 15 minutes.",
        ),
        protocol::ValidationError::InvalidOutputLimit => (
            "invalid_output_limit",
            "The output limit must be between 1 byte and 32 KiB per stream.",
        ),
    };

    ResponseResult::Error {
        code: code.to_owned(),
        message: message.to_owned(),
    }
}

async fn dispatch_operation(
    request_id: &str,
    operation: Operation,
    peer_uid: u32,
) -> ResponseResult {
    match operation {
        Operation::Ping => {
            tracing::info!(
                target: "orvex_admin_audit",
                request_id,
                peer_uid,
                operation = "ping",
                result = "success",
                "executor request"
            );
            ResponseResult::Pong {
                service: "orvex-vps-executor".to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
            }
        }
        Operation::ExecCommand(args) => match command::execute(args).await {
            Ok(result) => {
                tracing::info!(
                    target: "orvex_admin_audit",
                    request_id,
                    peer_uid,
                    operation = "exec_command",
                    exit_code = ?result.exit_code,
                    timed_out = result.timed_out,
                    duration_ms = result.duration_ms,
                    "executor request completed"
                );
                ResponseResult::Command(result)
            }
            Err(error) => {
                tracing::warn!(
                    target: "orvex_admin_audit",
                    request_id,
                    peer_uid,
                    operation = "exec_command",
                    error = %error,
                    "executor request failed to start or complete"
                );
                ResponseResult::Error {
                    code: "command_execution_failed".to_owned(),
                    message: error.to_string(),
                }
            }
        },
    }
}

async fn wait_for_client_disconnect(stream: &UnixStream) -> &'static str {
    let mut probe = [0_u8; 1];
    loop {
        if stream.readable().await.is_err() {
            return "socket_readiness_failed";
        }

        match stream.try_read(&mut probe) {
            Ok(0) => return "peer_closed",
            Ok(_) => return "unexpected_additional_data",
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
            Err(_) => return "socket_read_failed",
        }
    }
}

async fn handle_connection(
    mut stream: UnixStream,
    expected_gateway_uid: u32,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let peer_uid = stream.peer_cred()?.uid();
    if peer_uid != expected_gateway_uid {
        tracing::warn!(
            peer_uid,
            expected_gateway_uid,
            "rejected executor IPC connection from unexpected UID"
        );
        return Ok(());
    }

    let frame = if let Ok(result) = timeout(REQUEST_READ_TIMEOUT, read_frame(&mut stream)).await {
        result?
    } else {
        tracing::warn!(
            peer_uid,
            "executor IPC request timed out before a complete frame"
        );
        return Ok(());
    };
    let Some(frame) = frame else {
        return Ok(());
    };

    let request: Request = serde_json::from_slice(&frame)?;
    let request_id = request.id.clone();
    let result = match validate_request(&request) {
        Ok(()) => {
            tokio::select! {
                biased;
                reason = wait_for_client_disconnect(&stream) => {
                    tracing::info!(
                        target: "orvex_admin_audit",
                        request_id,
                        peer_uid,
                        operation = "exec_command",
                        reason,
                        "executor request cancelled because the IPC client disconnected"
                    );
                    return Ok(());
                }
                result = dispatch_operation(&request_id, request.operation, peer_uid) => result,
            }
        }
        Err(error) => validation_error_result(error),
    };
    let response = Response {
        protocol_version: PROTOCOL_VERSION,
        request_id,
        result,
    };

    let payload = serde_json::to_vec(&response)?;
    write_frame(&mut stream, &payload).await?;
    Ok(())
}

async fn shutdown_signal() -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => {
            result?;
        }
        _ = terminate.recv() => {}
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let filter = EnvFilter::try_from_env("RUST_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let expected_gateway_uid = gateway_uid_from_env()?;
    let socket_path = PathBuf::from(
        std::env::var("ORVEX_EXECUTOR_SOCKET").unwrap_or_else(|_| DEFAULT_SOCKET_PATH.to_owned()),
    );
    let listener = bind_socket(&socket_path).await?;
    tracing::info!(
        socket = %socket_path.display(),
        expected_gateway_uid,
        "ORVEX VPS Privileged Executor listening on Unix socket"
    );

    let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut connections = JoinSet::new();
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            result = &mut shutdown => {
                result?;
                break;
            }
            accepted = listener.accept() => {
                let (stream, _) = accepted?;
                let permit = Arc::clone(&permits).acquire_owned().await?;
                let expected_uid = expected_gateway_uid;
                connections.spawn(async move {
                    let _permit = permit;
                    if let Err(error) = handle_connection(stream, expected_uid).await {
                        tracing::warn!(%error, "executor IPC connection failed");
                    }
                });
            }
            Some(result) = connections.join_next(), if !connections.is_empty() => {
                if let Err(error) = result {
                    tracing::warn!(%error, "executor IPC task failed");
                }
            }
        }
    }

    connections.abort_all();
    while connections.join_next().await.is_some() {}
    drop(listener);
    fs::remove_file(&socket_path)?;
    tracing::info!("ORVEX VPS Privileged Executor stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        os::unix::fs::MetadataExt,
        path::Path,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use crate::protocol::{
        ExecCommandArgs, Operation, PROTOCOL_VERSION, Request, Response, ResponseResult,
        read_frame, write_frame,
    };
    use tokio::net::{UnixListener, UnixStream};

    use super::handle_connection;

    fn test_socket_path() -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "orvex-executor-test-{}-{nonce}.sock",
            std::process::id()
        ))
    }

    fn current_uid() -> u32 {
        std::fs::metadata("/proc/self")
            .expect("process metadata should be available")
            .uid()
    }

    #[tokio::test]
    async fn accepts_ipc_from_the_configured_gateway_uid() {
        let socket_path = test_socket_path();
        let listener = UnixListener::bind(&socket_path).expect("test socket should bind");
        let mut client = UnixStream::connect(&socket_path)
            .await
            .expect("test client should connect");
        let (server, _) = listener
            .accept()
            .await
            .expect("connection should be accepted");
        let expected_uid = current_uid();
        let server_task = tokio::spawn(handle_connection(server, expected_uid));

        let request = Request {
            protocol_version: PROTOCOL_VERSION,
            id: "peer-check".to_owned(),
            operation: Operation::Ping,
        };
        let payload = serde_json::to_vec(&request).expect("request should serialize");
        write_frame(&mut client, &payload)
            .await
            .expect("request should be sent");

        let frame = read_frame(&mut client)
            .await
            .expect("response frame should be readable")
            .expect("authorized peer should receive a response");
        let response: Response =
            serde_json::from_slice(&frame).expect("response should deserialize");
        assert_eq!(response.request_id, "peer-check");
        assert!(matches!(response.result, ResponseResult::Pong { .. }));

        server_task
            .await
            .expect("executor task should join")
            .expect("authorized request should complete");
        drop(listener);
        std::fs::remove_file(socket_path).expect("test socket should be removed");
    }

    fn process_is_running(pid: u32) -> bool {
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return false;
        };
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            return false;
        };
        let Some(state) = fields.split_whitespace().next() else {
            return false;
        };
        !matches!(state, "Z" | "X")
    }

    #[tokio::test]
    async fn disconnecting_ipc_client_cancels_the_running_command() {
        let socket_path = test_socket_path();
        let pid_file = socket_path.with_extension("pid");
        let listener = UnixListener::bind(&socket_path).expect("test socket should bind");
        let mut client = UnixStream::connect(&socket_path)
            .await
            .expect("test client should connect");
        let (server, _) = listener
            .accept()
            .await
            .expect("connection should be accepted");
        let server_task = tokio::spawn(handle_connection(server, current_uid()));
        let command = format!("sleep 30 & echo $! > {}; wait", pid_file.display());
        let request = Request {
            protocol_version: PROTOCOL_VERSION,
            id: "disconnect-cancel".to_owned(),
            operation: Operation::ExecCommand(ExecCommandArgs {
                command,
                working_directory: None,
                environment: BTreeMap::new(),
                timeout_ms: None,
                max_output_bytes: None,
            }),
        };
        let payload = serde_json::to_vec(&request).expect("request should serialize");
        write_frame(&mut client, &payload)
            .await
            .expect("request should be sent");

        tokio::time::timeout(Duration::from_secs(3), async {
            while !Path::new(&pid_file).exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the child process should publish its PID");

        let child_pid = fs::read_to_string(&pid_file)
            .expect("the child PID file should be readable")
            .trim()
            .parse::<u32>()
            .expect("the child PID should be numeric");

        drop(client);
        tokio::time::timeout(Duration::from_secs(3), server_task)
            .await
            .expect("Executor should cancel the command after client disconnect")
            .expect("Executor connection task should join")
            .expect("client disconnect should be handled cleanly");

        let child_stopped = tokio::time::timeout(Duration::from_secs(3), async {
            while process_is_running(child_pid) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .is_ok();

        let _ = fs::remove_file(&pid_file);
        drop(listener);
        fs::remove_file(socket_path).expect("test socket should be removed");
        assert!(
            child_stopped,
            "disconnecting the IPC client must stop the root command process group"
        );
    }

    #[tokio::test]
    async fn rejects_ipc_from_an_unexpected_uid() {
        let socket_path = test_socket_path();
        let listener = UnixListener::bind(&socket_path).expect("test socket should bind");
        let mut client = UnixStream::connect(&socket_path)
            .await
            .expect("test client should connect");
        let (server, _) = listener
            .accept()
            .await
            .expect("connection should be accepted");
        let unexpected_uid = current_uid() ^ 1;
        let server_task = tokio::spawn(handle_connection(server, unexpected_uid));

        let request = Request {
            protocol_version: PROTOCOL_VERSION,
            id: "rejected-peer".to_owned(),
            operation: Operation::Ping,
        };
        let payload = serde_json::to_vec(&request).expect("request should serialize");
        write_frame(&mut client, &payload)
            .await
            .expect("request should be sent");

        let peer_was_rejected = match read_frame(&mut client).await {
            Ok(None) => true,
            Err(error) => error.kind() == std::io::ErrorKind::ConnectionReset,
            Ok(Some(_)) => false,
        };
        assert!(
            peer_was_rejected,
            "unexpected UID must not receive an IPC response"
        );

        server_task
            .await
            .expect("executor task should join")
            .expect("unauthorized peer should be rejected without a server error");
        drop(listener);
        std::fs::remove_file(socket_path).expect("test socket should be removed");
    }
}
