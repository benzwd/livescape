use clap::Parser;
use std::path::PathBuf;
use std::time::Duration;

use crate::AppResult;
use crate::backend::RenderBackend;
use crate::gpu::transfer::GpuTransfer;
use crate::renderers::scale::ScaleMode;
use crate::transition::{Easing, TransitionConfig};
use crate::video::hwaccel::HwDecode;

#[derive(Parser, Debug)]
#[command(name = "rustwall", version, about)]
pub(crate) struct Config {
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u32).range(1..=240))]
    pub(crate) fps: u32,

    #[arg(long)]
    pub(crate) output: Option<String>,

    #[arg(long)]
    pub(crate) image: Option<PathBuf>,

    #[arg(long, value_enum, default_value = "fill")]
    pub(crate) mode: ScaleMode,

    #[arg(long, conflicts_with_all = ["image", "decode_video"])]
    pub(crate) video: Option<PathBuf>,

    #[arg(long, requires = "video")]
    pub(crate) no_loop: bool,

    #[arg(long, value_enum, default_value = "none")]
    pub(crate) hwdec: HwDecode,

    #[arg(long, value_enum, default_value_t)]
    pub(crate) backend: RenderBackend,

    #[arg(long, value_enum, default_value_t)]
    pub(crate) gpu_transfer: GpuTransfer,

    #[arg(long, default_value_t = 800, value_parser = clap::value_parser!(u64).range(0..=10000))]
    pub(crate) transition_duration: u64,

    #[arg(long, value_enum, default_value = "smooth-step")]
    pub(crate) transition_easing: Easing,
}

impl Config {
    pub(crate) fn validate(&self) -> AppResult<()> {
        if self.backend == RenderBackend::Egl && self.image.is_some() {
            return Err("Static images are not yet supported \
                 by the EGL backend"
                .into());
        }

        if self.backend == RenderBackend::Egl
            && self.video.is_some()
            && self.hwdec == HwDecode::None
        {
            return Err("EGL video rendering requires \
                 hardware decoding"
                .into());
        }

        if self.gpu_transfer == GpuTransfer::Direct {
            if self.video.is_none() {
                return Err("Direct GPU transfer requires a video".into());
            }

            if self.backend != RenderBackend::Egl {
                return Err("Direct GPU transfer requires \
                     the EGL backend"
                    .into());
            }

            if self.hwdec != HwDecode::Cuda {
                return Err("Direct GPU transfer requires \
                     CUDA hardware decoding"
                    .into());
            }
        }

        Ok(())
    }

    pub(crate) fn transition_config(&self) -> TransitionConfig {
        TransitionConfig {
            duration: Duration::from_millis(self.transition_duration),

            easing: self.transition_easing,
        }
    }
}
