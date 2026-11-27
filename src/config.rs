use clap::Parser;
use std::path::PathBuf;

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

    #[arg(long, conflicts_with_all = ["test_egl", "test_shader", "image", "test_nv12", "decode_video"])]
    pub(crate) test_egl_wallpaper: bool,

    #[arg(long, conflicts_with_all = ["test_egl", "test_shader", "test_egl_wallpaper", "image", "video", "decode_video"])]
    pub(crate) test_nv12: Option<PathBuf>,
}
