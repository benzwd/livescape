use std::io::{self, Read, Write};

use serde::{Serialize, de::DeserializeOwned};

use crate::AppResult;

pub(crate) const HEADER_SIZE: usize = 4;

pub(crate) const MAX_MESSAGE_SIZE: usize = 64 * 1024;

pub(crate) fn encode<T: Serialize>(message: &T) -> AppResult<Vec<u8>> {
    let payload = serde_json::to_vec(message)?;

    validate_size(payload.len())?;

    let size = payload.len() as u32;

    let mut frame = Vec::with_capacity(HEADER_SIZE + payload.len());

    frame.extend_from_slice(&size.to_be_bytes());

    frame.extend_from_slice(&payload);

    Ok(frame)
}

pub(crate) fn decode<T: DeserializeOwned>(payload: &[u8]) -> AppResult<T> {
    validate_size(payload.len())?;

    Ok(serde_json::from_slice(payload)?)
}

pub(crate) fn decode_header(header: [u8; HEADER_SIZE]) -> io::Result<usize> {
    let size = u32::from_be_bytes(header) as usize;

    validate_size(size)?;

    Ok(size)
}

fn validate_size(size: usize) -> io::Result<()> {
    if size == 0 || size > MAX_MESSAGE_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid IPC message size: {size}"),
        ));
    }

    Ok(())
}

pub(crate) fn write_message<T: Serialize>(writer: &mut impl Write, message: &T) -> AppResult<()> {
    let frame = encode(message)?;

    writer.write_all(&frame)?;

    Ok(())
}

pub(crate) fn read_message<T: DeserializeOwned>(reader: &mut impl Read) -> AppResult<T> {
    let mut header = [0; HEADER_SIZE];

    reader.read_exact(&mut header)?;

    let size = decode_header(header)?;

    let mut payload = vec![0; size];

    reader.read_exact(&mut payload)?;

    decode(&payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ipc::protocol::{Request, Response};

    #[test]
    fn encode_ping() {
        let frame = encode(&Request::Ping).unwrap();

        assert_eq!(&frame[..4], &[0, 0, 0, 18],);

        assert_eq!(&frame[4..], br#"{"command":"ping"}"#,);
    }

    #[test]
    fn request_roundtrip() {
        let mut buffer = Vec::new();

        write_message(&mut buffer, &Request::Status).unwrap();

        let request: Request = read_message(&mut buffer.as_slice()).unwrap();

        assert!(matches!(request, Request::Status));
    }

    #[test]
    fn response_roundtrip() {
        let mut buffer = Vec::new();

        write_message(&mut buffer, &Response::Pong).unwrap();

        let response: Response = read_message(&mut buffer.as_slice()).unwrap();

        assert!(matches!(response, Response::Pong));
    }

    #[test]
    fn reject_empty_message() {
        assert!(decode_header([0; 4]).is_err());
    }

    #[test]
    fn reject_oversized_message() {
        let header = u32::MAX.to_be_bytes();

        assert!(decode_header(header).is_err());
    }

    #[test]
    fn reject_invalid_json() {
        let result = decode::<Request>(b"invalid json");

        assert!(result.is_err());
    }

    #[test]
    fn reject_unknown_command() {
        let result = decode::<Request>(br#"{"command":"unknown"}"#);

        assert!(result.is_err());
    }

    #[test]
    fn set_wallpaper_roundtrip() {
        use std::path::PathBuf;

        let path = PathBuf::from("/home/user/Pictures/bg.mp4");

        let request = Request::SetWallpaper {
            path: path.clone(),
            output: Some("HDMI-A-1".into()),
        };

        let mut buffer = Vec::new();

        write_message(&mut buffer, &request).unwrap();

        let decoded: Request = read_message(&mut buffer.as_slice()).unwrap();

        match decoded {
            Request::SetWallpaper {
                path: decoded_path,
                output,
            } => {
                assert_eq!(decoded_path, path);
                assert_eq!(output.as_deref(), Some("HDMI-A-1"));
            }
            _ => panic!("Unexpected request"),
        }
    }

    #[test]
    fn accepted_response_roundtrip() {
        let response = Response::Accepted { request_id: 42 };

        let encoded = encode(&response).unwrap();

        let decoded: Response = decode(&encoded[HEADER_SIZE..]).unwrap();

        match decoded {
            Response::Accepted { request_id } => {
                assert_eq!(request_id, 42);
            }

            _ => panic!("Expected Accepted response"),
        }
    }
}
