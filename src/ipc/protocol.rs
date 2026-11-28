use crate::loading::LoadingStatus;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub(crate) enum Request {
    Ping,

    Status,

    Stop,

    SetWallpaper { path: PathBuf },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Response {
    Pong,

    Status { status: DaemonStatus },

    Ok,

    Accepted { request_id: u64 },

    Error { message: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct DaemonStatus {
    pub(crate) running: bool,

    pub(crate) backend: String,

    pub(crate) gpu_transfer: String,

    pub(crate) target_fps: u32,

    pub(crate) uptime_seconds: f64,

    pub(crate) outputs: Vec<OutputStatus>,

    pub(crate) current_wallpaper: Option<PathBuf>,

    pub(crate) loading: LoadingStatus,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct OutputStatus {
    pub(crate) name: String,

    pub(crate) width: u32,

    pub(crate) height: u32,

    pub(crate) physical_width: u32,

    pub(crate) physical_height: u32,

    pub(crate) scale: f64,
}
