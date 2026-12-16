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

async fn handle_connection(
    mut stream: UnixStream,
    expected_gateway_uid: u32,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let credentials = stream.peer_cred()?;
    let peer_uid = credentials.uid();
    if peer_uid != expected_gateway_uid {
        tracing::warn!(
            peer_uid,
            expected_gateway_uid,
            "rejected executor IPC connection from unexpected UID"
        );
        return Ok(());
    }

    let frame = match timeout(REQUEST_READ_TIMEOUT, read_frame(&mut stream)).await {
        Ok(result) => result?,
        Err(_) => {
            tracing::warn!(
                peer_uid,
                "executor IPC request timed out before a complete frame"
            );
            return Ok(());
        }
    };
    let Some(frame) = frame else {
        return Ok(());
    };

    let request: Request = serde_json::from_slice(&frame)?;
    let response = match validate_request(&request) {
        Ok(()) => match request.operation {
            Operation::Ping => {
                tracing::info!(
                    target: "orvex_admin_audit",
                    request_id = %request.request_id,
                    peer_uid,
                    operation = "ping",
                    result = "success",
                    "executor request"
                );
                Response {
                    protocol_version: PROTOCOL_VERSION,
                    request_id: request.request_id,
                    result: ResponseResult::Pong {
                        service: "orvex-vps-executor".to_owned(),
                        version: env!("CARGO_PKG_VERSION").to_owned(),
                    },
                }
            }
        },
        Err(error) => {
            let (code, message) = match error {
                protocol::ValidationError::UnsupportedVersion => (
                    "unsupported_version",
                    "The requested IPC protocol version is not supported.",
                ),
                protocol::ValidationError::InvalidRequestId => (
                    "invalid_request_id",
                    "The request ID must contain 1-128 ASCII letters, digits, '_' or '-'.",
                ),
            };
            Response {
                protocol_version: PROTOCOL_VERSION,
                request_id: "invalid".to_owned(),
                result: ResponseResult::Error {
                    code: code.to_owned(),
                    message: message.to_owned(),
                },
            }
        }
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
