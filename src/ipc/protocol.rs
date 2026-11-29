use crate::loading::LoadingStatus;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub(crate) enum Request {
    Ping,

    Status,

    Stop,

    SetWallpaper {
        path: PathBuf,

        #[serde(default)]
        output: Option<String>,
    },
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

    pub(crate) source_id: u64,

    pub(crate) current_wallpaper: Option<PathBuf>,

    pub(crate) elapsed_seconds: f64,

    pub(crate) loading: LoadingStatus,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_wallpaper_without_output_is_global() {
        let json = r#"{
            "command": "set_wallpaper",
            "path": "/tmp/test.mp4"
        }"#;

        let request: Request = serde_json::from_str(json).unwrap();

        match request {
            Request::SetWallpaper { path, output } => {
                assert_eq!(path, PathBuf::from("/tmp/test.mp4"),);

                assert!(output.is_none());
            }

            _ => panic!("Expected SetWallpaper"),
        }
    }

    #[test]
    fn set_wallpaper_preserves_output() {
        let request = Request::SetWallpaper {
            path: PathBuf::from("/tmp/test.mp4"),

            output: Some("HDMI-A-1".into()),
        };

        let json = serde_json::to_string(&request).unwrap();

        let decoded: Request = serde_json::from_str(&json).unwrap();

        match decoded {
            Request::SetWallpaper { output, .. } => {
                assert_eq!(output.as_deref(), Some("HDMI-A-1"),);
            }

            _ => panic!("Expected SetWallpaper"),
        }
    }
}
