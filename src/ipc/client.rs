use std::{fs, os::unix::net::UnixStream, path::Path, time::Duration};

use crate::AppResult;

use super::{
    framing,
    path::socket_path,
    protocol::{Request, Response},
};

const IO_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) fn send_request(request: &Request) -> AppResult<Response> {
    let path = socket_path()?;

    let mut stream = UnixStream::connect(&path)?;

    stream.set_read_timeout(Some(IO_TIMEOUT))?;

    stream.set_write_timeout(Some(IO_TIMEOUT))?;

    framing::write_message(&mut stream, request)?;

    let response = framing::read_message::<Response>(&mut stream)?;

    Ok(response)
}

pub(crate) fn ping() -> AppResult<()> {
    match send_request(&Request::Ping)? {
        Response::Pong => {
            println!("PONG");

            Ok(())
        }

        Response::Error { message } => Err(message.into()),

        _ => Err("Unexpected IPC response".into()),
    }
}

pub(crate) fn status() -> AppResult<()> {
    match send_request(&Request::Status)? {
        Response::Status { status } => {
            println!("{}", serde_json::to_string_pretty(&status,)?,);

            Ok(())
        }

        Response::Error { message } => Err(message.into()),

        _ => Err("Unexpected IPC response".into()),
    }
}

pub(crate) fn stop() -> AppResult<()> {
    match send_request(&Request::Stop)? {
        Response::Ok => {
            println!("Shutdown requested");

            Ok(())
        }

        Response::Error { message } => Err(message.into()),

        _ => Err("Unexpected IPC response".into()),
    }
}

pub(crate) fn set_wallpaper(path: &Path, output: Option<&str>) -> AppResult<()> {
    let path = fs::canonicalize(path)?;

    if !path.is_file() {
        return Err("Wallpaper path is not a regular file".into());
    }

    let request = Request::SetWallpaper {
        path,
        output: output.map(str::to_owned),
    };

    match send_request(&request)? {
        Response::Accepted { request_id } => {
            println!("Wallpaper change requested (#{request_id})");

            Ok(())
        }

        Response::Error { message } => Err(message.into()),

        _ => Err("Unexpected IPC response".into()),
    }
}
