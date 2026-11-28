use super::protocol::{DaemonStatus, OutputStatus, Request, Response};
use crate::{backend::RenderBackend, gpu::transfer::GpuTransfer, state::AppState};
use crate::{media::MediaKind, source_switch::validate_source};

pub(crate) fn handle_request(request: Request, state: &mut AppState) -> Response {
    match request {
        Request::Ping => Response::Pong,

        Request::Status => Response::Status {
            status: build_status(state),
        },

        Request::Stop => Response::Ok,

        Request::SetWallpaper { path } => {
            if !path.is_absolute() {
                return Response::Error {
                    message: String::from("Wallpaper path must be absolute"),
                };
            }

            let kind = match MediaKind::detect(&path) {
                Ok(kind) => kind,

                Err(error) => {
                    return Response::Error {
                        message: error.to_string(),
                    };
                }
            };

            if let Err(error) = validate_source(state, kind) {
                return Response::Error {
                    message: error.to_string(),
                };
            }

            let request_id = state.request_wallpaper(path);

            Response::Accepted { request_id }
        }
    }
}

fn build_status(state: &AppState) -> DaemonStatus {
    let backend = match state.backend {
        RenderBackend::Shm => "shm",
        RenderBackend::Egl => "egl",
    };

    let gpu_transfer = match state.gpu_transfer {
        GpuTransfer::Download => "download",
        GpuTransfer::Direct => "direct",
    };

    let outputs = state
        .wallpapers
        .iter()
        .filter(|wallpaper| wallpaper.active)
        .map(|wallpaper| {
            let name = state
                .outputs
                .iter()
                .find(|output| output.id == wallpaper.output_id)
                .and_then(|output| output.name.clone())
                .unwrap_or_else(|| "unknown".to_string());

            let (physical_width, physical_height) = wallpaper.physical_size();

            OutputStatus {
                name,

                width: wallpaper.width,

                height: wallpaper.height,

                physical_width,
                physical_height,

                scale: wallpaper.effective_scale_120() as f64 / 120.0,
            }
        })
        .collect();

    DaemonStatus {
        running: state.running,

        backend: backend.to_string(),

        gpu_transfer: gpu_transfer.to_string(),

        target_fps: state.target_fps,

        uptime_seconds: state.start_time.elapsed().as_secs_f64(),

        outputs,

        current_wallpaper: state.current_wallpaper.clone(),

        loading: state.loading_status.clone(),
    }
}
