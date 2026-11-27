use clap::Parser;
use std::path::PathBuf;

use crate::backend::RenderBackend;
use crate::gpu::transfer::GpuTransfer;
use crate::renderers::scale::ScaleMode;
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

    #[arg(long, conflicts_with = "image")]
    pub(crate) decode_video: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["image", "decode_video"])]
    pub(crate) video: Option<PathBuf>,

    #[arg(long, requires = "video")]
    pub(crate) no_loop: bool,

    #[arg(long, value_enum, default_value = "none")]
    pub(crate) hwdec: HwDecode,

    #[arg(long)]
    pub(crate) test_egl: bool,

    #[arg(long, conflicts_with = "test_egl")]
    pub(crate) test_shader: bool,

    #[arg(long, value_enum, default_value_t)]
    pub(crate) backend: RenderBackend,

    #[arg(long, conflicts_with_all = ["test_egl", "test_shader", "image", "video", "decode_video"])]
    pub(crate) test_nv12: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda: bool,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_frame: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_cuda_frame", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_interop: bool,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_cuda_frame", "test_cuda_interop", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_transfer: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_cuda_frame", "test_cuda_interop", "test_cuda_transfer", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_lifetime: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_cuda_frame", "test_cuda_interop", "test_cuda_transfer", "test_cuda_lifetime", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_persistent: Option<PathBuf>,

    #[arg(long, conflicts_with_all = ["test_cuda", "test_cuda_frame", "test_cuda_interop", "test_cuda_transfer", "test_cuda_lifetime", "test_cuda_persistent", "test_egl", "test_shader", "test_nv12", "decode_video", "image", "video"])]
    pub(crate) test_cuda_sequence: Option<PathBuf>,

    #[arg(long, value_enum, default_value_t)]
    pub(crate) gpu_transfer: GpuTransfer,
}

impl Config {
    pub(crate) fn validate(&self) -> crate::AppResult<()> {
        if self.backend == RenderBackend::Egl {
            if self.image.is_some() {
                return Err("The EGL backend does not support static images yet".into());
            }

            if self.video.is_some() && self.hwdec == HwDecode::None {
                return Err("The EGL video backend currently requires \
                     --hwdec cuda or --hwdec auto"
                    .into());
            }
        }

        if self.gpu_transfer == GpuTransfer::Direct {
            if self.video.is_none() {
                return Err("Direct GPU transfer requires --video".into());
            }

            if self.backend != RenderBackend::Egl {
                return Err("Direct GPU transfer requires --backend egl".into());
            }

            if self.hwdec != HwDecode::Cuda {
                return Err("Direct GPU transfer requires --hwdec cuda".into());
            }
        }

        Ok(())
    }
}
