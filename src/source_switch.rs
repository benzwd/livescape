use std::path::PathBuf;

use crate::{
    AppResult,
    backend::RenderBackend,
    gpu::{engine::GpuEngine, transfer::GpuTransfer},
    media::MediaKind,
    prepared_source::PreparedSource,
    source::WallpaperSource,
    source_target::SourceTarget,
    state::AppState,
    video::hwaccel::HwDecode,
};

pub(crate) fn validate_source(state: &AppState, kind: MediaKind) -> AppResult<()> {
    match kind {
        MediaKind::Image => {
            if state.backend == RenderBackend::Egl {
                return Err("Image wallpapers are not supported \
                     by the EGL backend yet"
                    .into());
            }
        }

        MediaKind::Video => {
            if state.backend == RenderBackend::Egl && state.source_config.hwdec == HwDecode::None {
                return Err("The EGL video backend requires \
                     hardware decoding"
                    .into());
            }

            if state.gpu_transfer == GpuTransfer::Direct
                && state.source_config.hwdec != HwDecode::Cuda
            {
                return Err("Direct GPU transfer requires CUDA \
                     hardware decoding"
                    .into());
            }
        }
    }

    Ok(())
}

pub(crate) fn apply_prepared_to(
    state: &mut AppState,
    gpu: Option<&mut GpuEngine<'_>>,
    path: PathBuf,
    prepared: PreparedSource,
    target: SourceTarget,
) -> AppResult<()> {
    let wallpaper_ids = state.wallpapers_for_target(&target)?;

    let source = WallpaperSource::from_prepared(prepared);

    let new_source_id = state.sources.next_id();

    if let Some(gpu) = gpu {
        gpu.replace_source(state, new_source_id, &source, &wallpaper_ids)?;
    }

    let actual_source_id =
        state.replace_source(source, Some(path.clone()), &target, &wallpaper_ids);

    debug_assert_eq!(actual_source_id, new_source_id,);

    println!(
        "Wallpaper changed to {} ({:?}), target: {:?}",
        path.display(),
        new_source_id,
        target,
    );

    Ok(())
}
