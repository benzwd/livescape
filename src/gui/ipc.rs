use gpui::{App, Task};

use crate::ipc::{
    client::send_request,
    protocol::{DaemonStatus, Request, Response},
};

use std::path::PathBuf;

use crate::source_target::SourceTarget;

pub(crate) fn request(request: Request, cx: &App) -> Task<Result<Response, String>> {
    cx.background_executor()
        .spawn(async move { send_request(&request).map_err(|error| error.to_string()) })
}

pub(crate) fn status(cx: &App) -> Task<Result<DaemonStatus, String>> {
    let task = request(Request::Status, cx);

    cx.background_executor().spawn(async move {
        match task.await? {
            Response::Status { status } => Ok(status),

            Response::Error { message } => Err(message),

            _ => Err("Unexpected response to status request".to_string()),
        }
    })
}

pub(crate) fn set_wallpaper(
    path: PathBuf,
    target: SourceTarget,
    cx: &App,
) -> Task<Result<u64, String>> {
    let output = match target {
        SourceTarget::All => None,
        SourceTarget::Output(name) => Some(name),
    };

    let task = request(Request::SetWallpaper { path, output }, cx);

    cx.background_executor().spawn(async move {
        match task.await? {
            Response::Accepted { request_id } => Ok(request_id),

            Response::Error { message } => Err(message),

            _ => Err("Unexpected response to set wallpaper request".to_string()),
        }
    })
}
