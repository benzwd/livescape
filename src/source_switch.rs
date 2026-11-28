use crate::{
    AppResult, backend::RenderBackend, gpu::engine::GpuEngine, media::MediaKind,
    source::WallpaperSource, state::AppState, video::hwaccel::HwDecode,
};

use std::path::PathBuf;

use crate::prepared_source::PreparedSource;

pub(crate) fn apply_prepared(
    state: &mut AppState,
    gpu: Option<&mut GpuEngine<'_>>,
    path: PathBuf,
    prepared: PreparedSource,
) -> AppResult<()> {
    let source = WallpaperSource::from_prepared(prepared);

    match state.backend {
        RenderBackend::Shm => {}

        RenderBackend::Egl => {
            let gpu = gpu.ok_or("GPU engine is not initialized")?;

            let old_elapsed = state.source_elapsed();

            gpu.replace_source(&source, &state.source, old_elapsed)?;
        }
    }

    state.replace_source(source);

    println!("Wallpaper changed: {}", path.display(),);

    state.current_wallpaper = Some(path);

    Ok(())
}

pub(crate) fn validate_source(state: &AppState, kind: MediaKind) -> AppResult<()> {
    if state.backend == RenderBackend::Egl {
        match kind {
            MediaKind::Image => {
                return Err("Static images are not yet \
                     supported by the EGL backend"
                    .into());
            }

            MediaKind::Video => {
                if state.source_config.hwdec == HwDecode::None {
                    return Err("EGL video rendering requires \
                         hardware decoding"
                        .into());
                }
            }
        }
    }

    Ok(())
}
