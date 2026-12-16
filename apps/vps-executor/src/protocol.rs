use std::io;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
const MAX_REQUEST_ID_BYTES: usize = 128;

#[derive(Debug, Deserialize, Serialize)]
pub struct Request {
    pub protocol_version: u16,
    pub request_id: String,
    pub operation: Operation,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    Ping,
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
    Error { code: String, message: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ValidationError {
    UnsupportedVersion,
    InvalidRequestId,
}

pub fn validate_request(request: &Request) -> Result<(), ValidationError> {
    if request.protocol_version != PROTOCOL_VERSION {
        return Err(ValidationError::UnsupportedVersion);
    }

    let id = request.request_id.as_bytes();
    if id.is_empty()
        || id.len() > MAX_REQUEST_ID_BYTES
        || !id
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_')
    {
        return Err(ValidationError::InvalidRequestId);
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

    let frame_len = u32::try_from(payload.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "IPC payload is too large")
    })?;

    writer.write_all(&frame_len.to_be_bytes()).await?;
    writer.write_all(payload).await?;
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_FRAME_BYTES, Operation, PROTOCOL_VERSION, Request, ValidationError, read_frame,
        validate_request, write_frame,
    };
    use tokio::io::{AsyncWriteExt, duplex};

    #[tokio::test]
    async fn frame_round_trip_preserves_payload() {
        let (mut writer, mut reader) = duplex(128);
        let expected = br#"{"hello":"orvex"}"#.to_vec();
        let write_task = tokio::spawn(async move {
            write_frame(&mut writer, &expected).await.unwrap();
        });

        let actual = read_frame(&mut reader).await.unwrap().unwrap();
        write_task.await.unwrap();
        assert_eq!(actual, br#"{"hello":"orvex"}"#);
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
        let oversized = (MAX_FRAME_BYTES as u32 + 1).to_be_bytes();
        writer.write_all(&oversized).await.unwrap();

        let error = read_frame(&mut reader).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn request_requires_supported_version_and_safe_id() {
        let valid = Request {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req_123-abc".to_owned(),
            operation: Operation::Ping,
        };
        assert_eq!(validate_request(&valid), Ok(()));

        let unsupported = Request {
            protocol_version: PROTOCOL_VERSION + 1,
            request_id: "req_123".to_owned(),
            operation: Operation::Ping,
        };
        assert_eq!(
            validate_request(&unsupported),
            Err(ValidationError::UnsupportedVersion)
        );

        let invalid_id = Request {
            protocol_version: PROTOCOL_VERSION,
            request_id: "bad id".to_owned(),
            operation: Operation::Ping,
        };
        assert_eq!(
            validate_request(&invalid_id),
            Err(ValidationError::InvalidRequestId)
        );
    }
}
