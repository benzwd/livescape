use std::path::PathBuf;

use clap::Args;

use crate::{
    AppResult,
    backend::RenderBackend,
    gpu::transfer::GpuTransfer,
    persistent_config::PersistentConfig,
    renderers::scale::ScaleMode,
    transition::{Easing, TransitionConfig},
    video::hwaccel::HwDecode,
};

#[derive(Debug, Args)]
pub(crate) struct DaemonArgs {
    #[arg(
        long,
        value_parser = clap::value_parser!(u32).range(1..=240)
    )]
    pub(crate) fps: Option<u32>,

    #[arg(long)]
    pub(crate) output: Option<String>,

    #[arg(long, conflicts_with = "video")]
    pub(crate) image: Option<PathBuf>,

    #[arg(long, conflicts_with = "image")]
    pub(crate) video: Option<PathBuf>,

    #[arg(long, value_enum)]
    pub(crate) mode: Option<ScaleMode>,

    #[arg(long, conflicts_with = "loop_video")]
    pub(crate) no_loop: bool,

    #[arg(long = "loop", conflicts_with = "no_loop")]
    pub(crate) loop_video: bool,

    #[arg(long, value_enum)]
    pub(crate) hwdec: Option<HwDecode>,

    #[arg(long, value_enum)]
    pub(crate) backend: Option<RenderBackend>,

    #[arg(long, value_enum)]
    pub(crate) gpu_transfer: Option<GpuTransfer>,

    #[arg(
        long,
        value_parser = clap::value_parser!(u64).range(0..=10000)
    )]
    pub(crate) transition_duration: Option<u64>,

    #[arg(long, value_enum)]
    pub(crate) transition_easing: Option<Easing>,
}

#[derive(Debug)]
pub(crate) struct Config {
    pub(crate) fps: u32,
    pub(crate) output: Option<String>,
    pub(crate) image: Option<PathBuf>,
    pub(crate) video: Option<PathBuf>,
    pub(crate) mode: ScaleMode,
    pub(crate) no_loop: bool,
    pub(crate) hwdec: HwDecode,
    pub(crate) backend: RenderBackend,
    pub(crate) gpu_transfer: GpuTransfer,
    pub(crate) transition_duration: u64,
    pub(crate) transition_easing: Easing,
}

impl Config {
    pub(crate) fn resolve(args: DaemonArgs, persistent: PersistentConfig) -> AppResult<Self> {
        let looping = if args.no_loop {
            false
        } else if args.loop_video {
            true
        } else {
            persistent.wallpaper.looping
        };

        let config = Self {
            fps: args.fps.unwrap_or(persistent.daemon.fps),

            output: args.output,
            image: args.image,
            video: args.video,

            mode: args.mode.unwrap_or(persistent.wallpaper.mode),

            no_loop: !looping,

            hwdec: args.hwdec.unwrap_or(persistent.daemon.hwdec),

            backend: args.backend.unwrap_or(persistent.daemon.backend),

            gpu_transfer: args.gpu_transfer.unwrap_or(persistent.daemon.gpu_transfer),

            transition_duration: args
                .transition_duration
                .unwrap_or(persistent.transition.duration),

            transition_easing: args
                .transition_easing
                .unwrap_or(persistent.transition.easing),
        };

        config.validate()?;

        Ok(config)
    }

    pub(crate) fn validate(&self) -> AppResult<()> {
        if !(1..=240).contains(&self.fps) {
            return Err("FPS must be between 1 and 240".into());
        }

        if self.transition_duration > 10_000 {
            return Err("Transition duration must not exceed 10000 ms".into());
        }

        if self.image.is_some() && self.video.is_some() {
            return Err("Image and video are mutually exclusive".into());
        }

        if matches!(self.gpu_transfer, GpuTransfer::Direct) {
            if !matches!(self.backend, RenderBackend::Egl) {
                return Err("Direct GPU transfer requires the EGL backend".into());
            }

            if !matches!(self.hwdec, HwDecode::Cuda) {
                return Err("Direct GPU transfer requires CUDA decoding".into());
            }
        }

        Ok(())
    }

    pub(crate) fn transition_config(&self) -> TransitionConfig {
        TransitionConfig {
            duration: std::time::Duration::from_millis(self.transition_duration),
            easing: self.transition_easing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use clap::Parser;

    #[derive(Parser)]
    struct TestCli {
        #[command(flatten)]
        daemon: DaemonArgs,
    }

    fn parse_args(args: &[&str]) -> DaemonArgs {
        TestCli::try_parse_from(std::iter::once("livescape").chain(args.iter().copied()))
            .unwrap()
            .daemon
    }

    #[test]
    fn absent_cli_arguments_are_none() {
        let args = parse_args(&[]);

        assert!(args.fps.is_none());
        assert!(args.backend.is_none());
        assert!(args.hwdec.is_none());
        assert!(args.gpu_transfer.is_none());
        assert!(args.mode.is_none());
        assert!(args.transition_duration.is_none());
        assert!(args.transition_easing.is_none());
        assert!(!args.no_loop);
        assert!(!args.loop_video);
    }

    #[test]
    fn resolve_defaults() {
        let config = Config::resolve(parse_args(&[]), PersistentConfig::default()).unwrap();

        assert_eq!(config.fps, 60);
        assert_eq!(config.transition_duration, 800);
        assert!(!config.no_loop);

        assert!(matches!(config.backend, RenderBackend::Shm));
    }

    #[test]
    fn toml_values_are_preserved() {
        let persistent = PersistentConfig::from_toml(
            r#"
            [daemon]
            fps = 144
            backend = "egl"
            hwdec = "cuda"
            gpu_transfer = "direct"

            [transition]
            duration = 1500

            [wallpaper]
            mode = "fit"
            loop = false
            "#,
        )
        .unwrap();

        let config = Config::resolve(parse_args(&[]), persistent).unwrap();

        assert_eq!(config.fps, 144);
        assert_eq!(config.transition_duration, 1500);
        assert!(config.no_loop);

        assert!(matches!(config.backend, RenderBackend::Egl));

        assert!(matches!(config.hwdec, HwDecode::Cuda));

        assert!(matches!(config.gpu_transfer, GpuTransfer::Direct));

        assert!(matches!(config.mode, ScaleMode::Fit));
    }

    #[test]
    fn cli_overrides_toml() {
        let persistent = PersistentConfig::from_toml("[daemon]\nfps = 144").unwrap();

        let config = Config::resolve(parse_args(&["--fps", "30"]), persistent).unwrap();

        assert_eq!(config.fps, 30);
    }

    #[test]
    fn explicit_default_overrides_toml() {
        let persistent = PersistentConfig::from_toml("[daemon]\nfps = 144").unwrap();

        let config = Config::resolve(parse_args(&["--fps", "60"]), persistent).unwrap();

        assert_eq!(config.fps, 60);
    }

    #[test]
    fn no_loop_overrides_toml() {
        let config =
            Config::resolve(parse_args(&["--no-loop"]), PersistentConfig::default()).unwrap();

        assert!(config.no_loop);
    }

    #[test]
    fn loop_overrides_toml() {
        let persistent = PersistentConfig::from_toml("[wallpaper]\nloop = false").unwrap();

        let config = Config::resolve(parse_args(&["--loop"]), persistent).unwrap();

        assert!(!config.no_loop);
    }

    #[test]
    fn reject_conflicting_loop_arguments() {
        let result = TestCli::try_parse_from(["livescape", "--loop", "--no-loop"]);

        assert!(result.is_err());
    }

    #[test]
    fn reject_invalid_gpu_combination() {
        let persistent = PersistentConfig::from_toml(
            r#"
            [daemon]
            backend = "shm"
            hwdec = "cuda"
            gpu_transfer = "direct"
            "#,
        )
        .unwrap();

        let result = Config::resolve(parse_args(&[]), persistent);

        assert!(result.is_err());
    }

    #[test]
    fn cli_can_fix_gpu_combination() {
        let persistent = PersistentConfig::from_toml(
            r#"
            [daemon]
            backend = "shm"
            hwdec = "cuda"
            gpu_transfer = "direct"
            "#,
        )
        .unwrap();

        let result = Config::resolve(parse_args(&["--backend", "egl"]), persistent);

        assert!(result.is_ok());
    }

    #[test]
    fn reject_direct_transfer_without_cuda() {
        let result = Config::resolve(
            parse_args(&[
                "--backend",
                "egl",
                "--hwdec",
                "none",
                "--gpu-transfer",
                "direct",
            ]),
            PersistentConfig::default(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn cli_media_path_is_preserved() {
        let config = Config::resolve(
            parse_args(&["--video", "/tmp/video.mp4"]),
            PersistentConfig::default(),
        )
        .unwrap();

        assert_eq!(config.video, Some(PathBuf::from("/tmp/video.mp4")),);
    }
}
