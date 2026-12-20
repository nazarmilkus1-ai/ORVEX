use std::{collections::BTreeMap, io};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
pub const MAX_COMMAND_BYTES: usize = 64 * 1024;
pub const MAX_COMMAND_ENV_VARS: usize = 64;
pub const MAX_COMMAND_ENV_VALUE_BYTES: usize = 8 * 1024;
pub const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 60_000;
pub const MAX_COMMAND_TIMEOUT_MS: u64 = 15 * 60 * 1_000;
pub const DEFAULT_OUTPUT_BYTES: usize = 8 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 32 * 1024;
const MAX_REQUEST_ID_BYTES: usize = 128;

#[derive(Debug, Deserialize, Serialize)]
pub struct Request {
    pub protocol_version: u16,
    pub id: String,
    pub operation: Operation,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", content = "arguments", rename_all = "snake_case")]
pub enum Operation {
    Ping,
    ExecCommand(ExecCommandArgs),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ExecCommandArgs {
    pub command: String,
    #[serde(default)]
    pub working_directory: Option<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default)]
    pub max_output_bytes: Option<usize>,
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

#[derive(Debug, Deserialize, Serialize)]
pub struct Response {
    pub protocol_version: u16,
    pub request_id: String,
    pub result: ResponseResult,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum ResponseResult {
    Pong { service: String, version: String },
    Command(CommandResult),
    Error { code: String, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationError {
    UnsupportedVersion,
    InvalidRequestId,
    EmptyCommand,
    CommandTooLong,
    InvalidWorkingDirectory,
    TooManyEnvironmentVariables,
    InvalidEnvironmentKey,
    InvalidEnvironmentValue,
    InvalidTimeout,
    InvalidOutputLimit,
}

pub fn validate_request(request: &Request) -> Result<(), ValidationError> {
    if request.protocol_version != PROTOCOL_VERSION {
        return Err(ValidationError::UnsupportedVersion);
    }

    let id = request.id.as_bytes();
    if id.is_empty()
        || id.len() > MAX_REQUEST_ID_BYTES
        || !id
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_')
    {
        return Err(ValidationError::InvalidRequestId);
    }

    if let Operation::ExecCommand(args) = &request.operation {
        if args.command.trim().is_empty() || args.command.as_bytes().contains(&0) {
            return Err(ValidationError::EmptyCommand);
        }
        if args.command.len() > MAX_COMMAND_BYTES {
            return Err(ValidationError::CommandTooLong);
        }

        if let Some(directory) = &args.working_directory
            && (directory.is_empty() || directory.as_bytes().contains(&0))
        {
            return Err(ValidationError::InvalidWorkingDirectory);
        }

        if args.environment.len() > MAX_COMMAND_ENV_VARS {
            return Err(ValidationError::TooManyEnvironmentVariables);
        }
        for (key, value) in &args.environment {
            let mut bytes = key.bytes();
            let Some(first) = bytes.next() else {
                return Err(ValidationError::InvalidEnvironmentKey);
            };
            if !(first.is_ascii_alphabetic() || first == b'_')
                || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                || value.as_bytes().contains(&0)
            {
                return Err(if value.as_bytes().contains(&0) {
                    ValidationError::InvalidEnvironmentValue
                } else {
                    ValidationError::InvalidEnvironmentKey
                });
            }
            if value.len() > MAX_COMMAND_ENV_VALUE_BYTES {
                return Err(ValidationError::InvalidEnvironmentValue);
            }
        }

        if args
            .timeout_ms
            .is_some_and(|value| value == 0 || value > MAX_COMMAND_TIMEOUT_MS)
        {
            return Err(ValidationError::InvalidTimeout);
        }

        if args
            .max_output_bytes
            .is_some_and(|value| value == 0 || value > MAX_OUTPUT_BYTES)
        {
            return Err(ValidationError::InvalidOutputLimit);
        }
    }

    Ok(())
}

/// Reads one big-endian length-prefixed frame. A clean EOF before the first
/// header byte returns an empty option. Partial headers and bodies are errors.
pub async fn read_frame<R>(reader: &mut R) -> io::Result<Option<Vec<u8>>>
where
    R: AsyncRead + Unpin,
{
    let mut header = [0_u8; 4];
    let first_byte = reader.read(&mut header[..1]).await?;
    if first_byte == 0 {
        return Ok(None);
    }

    reader.read_exact(&mut header[1..]).await?;
    let frame_len = u32::from_be_bytes(header) as usize;
    if frame_len == 0 || frame_len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "IPC frame length is outside the permitted range",
        ));
    }

    let mut payload = vec![0_u8; frame_len];
    reader.read_exact(&mut payload).await?;
    Ok(Some(payload))
}

pub async fn write_frame<W>(writer: &mut W, payload: &[u8]) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
{
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "IPC payload length is outside the permitted range",
        ));
    }

    let frame_len = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "IPC payload is too large"))?;

    writer.write_all(&frame_len.to_be_bytes()).await?;
    writer.write_all(payload).await?;
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        DEFAULT_COMMAND_TIMEOUT_MS, ExecCommandArgs, MAX_COMMAND_TIMEOUT_MS, MAX_FRAME_BYTES,
        MAX_OUTPUT_BYTES, Operation, PROTOCOL_VERSION, Request, ValidationError, read_frame,
        validate_request, write_frame,
    };
    use tokio::io::{AsyncWriteExt, duplex};

    fn request(operation: Operation) -> Request {
        Request {
            protocol_version: PROTOCOL_VERSION,
            id: "req_123-abc".to_owned(),
            operation,
        }
    }

    #[tokio::test]
    async fn frame_round_trip_preserves_payload() {
        let (mut writer, mut reader) = duplex(128);
        let expected = br#"{\"hello\":\"orvex\"}"#.to_vec();
        let write_task = tokio::spawn(async move {
            write_frame(&mut writer, &expected).await.unwrap();
        });

        let actual = read_frame(&mut reader).await.unwrap().unwrap();
        write_task.await.unwrap();
        assert_eq!(actual, br#"{\"hello\":\"orvex\"}"#);
    }

    #[tokio::test]
    async fn frame_rejects_zero_length() {
        let (mut writer, mut reader) = duplex(16);
        writer.write_all(&0_u32.to_be_bytes()).await.unwrap();

        let error = read_frame(&mut reader).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn frame_rejects_payload_over_limit() {
        let (mut writer, mut reader) = duplex(16);
        let oversized = u32::try_from(MAX_FRAME_BYTES + 1)
            .unwrap_or(u32::MAX)
            .to_be_bytes();
        writer.write_all(&oversized).await.unwrap();

        let error = read_frame(&mut reader).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn request_requires_supported_version_and_safe_id() {
        let valid = request(Operation::Ping);
        assert_eq!(validate_request(&valid), Ok(()));

        let mut unsupported = request(Operation::Ping);
        unsupported.protocol_version = PROTOCOL_VERSION + 1;
        assert_eq!(
            validate_request(&unsupported),
            Err(ValidationError::UnsupportedVersion)
        );

        let mut invalid_id = request(Operation::Ping);
        invalid_id.id = "bad id".to_owned();
        assert_eq!(
            validate_request(&invalid_id),
            Err(ValidationError::InvalidRequestId)
        );
    }

    #[test]
    fn command_validation_rejects_invalid_values() {
        let base = ExecCommandArgs {
            command: "echo ok".to_owned(),
            working_directory: None,
            environment: BTreeMap::new(),
            timeout_ms: None,
            max_output_bytes: None,
        };
        assert_eq!(
            validate_request(&request(Operation::ExecCommand(base.clone()))),
            Ok(())
        );

        let mut empty = base.clone();
        empty.command = "  ".to_owned();
        assert_eq!(
            validate_request(&request(Operation::ExecCommand(empty))),
            Err(ValidationError::EmptyCommand)
        );

        let mut invalid_env = base.clone();
        invalid_env
            .environment
            .insert("BAD=KEY".to_owned(), "x".to_owned());
        assert_eq!(
            validate_request(&request(Operation::ExecCommand(invalid_env))),
            Err(ValidationError::InvalidEnvironmentKey)
        );

        let mut invalid_timeout = base.clone();
        invalid_timeout.timeout_ms = Some(MAX_COMMAND_TIMEOUT_MS + 1);
        assert_eq!(
            validate_request(&request(Operation::ExecCommand(invalid_timeout))),
            Err(ValidationError::InvalidTimeout)
        );

        let mut invalid_output = base;
        invalid_output.max_output_bytes = Some(MAX_OUTPUT_BYTES + 1);
        assert_eq!(
            validate_request(&request(Operation::ExecCommand(invalid_output))),
            Err(ValidationError::InvalidOutputLimit)
        );
    }

    #[test]
    fn command_defaults_match_documented_limits() {
        assert_eq!(DEFAULT_COMMAND_TIMEOUT_MS, 60_000);
    }
}
