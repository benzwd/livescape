use serde::{Deserialize, Serialize};

use crate::{
    backend::RenderBackend, gpu::transfer::GpuTransfer, renderers::scale::ScaleMode,
    transition::Easing, video::hwaccel::HwDecode,
};

use std::{fs, io::ErrorKind, path::Path};

use crate::AppResult;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PersistentConfig {
    pub(crate) daemon: DaemonConfig,
    pub(crate) transition: TransitionSettings,
    pub(crate) wallpaper: WallpaperSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct DaemonConfig {
    pub(crate) fps: u32,
    pub(crate) backend: RenderBackend,
    pub(crate) hwdec: HwDecode,
    pub(crate) gpu_transfer: GpuTransfer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TransitionSettings {
    pub(crate) duration: u64,
    pub(crate) easing: Easing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WallpaperSettings {
    pub(crate) mode: ScaleMode,

    #[serde(rename = "loop")]
    pub(crate) looping: bool,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            fps: 60,
            backend: RenderBackend::Shm,
            hwdec: HwDecode::None,
            gpu_transfer: GpuTransfer::Download,
        }
    }
}

impl Default for TransitionSettings {
    fn default() -> Self {
        Self {
            duration: 800,
            easing: Easing::SmoothStep,
        }
    }
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        Self {
            mode: ScaleMode::Fill,
            looping: true,
        }
    }
}

impl PersistentConfig {
    pub(crate) fn validate(&self) -> AppResult<()> {
        if !(1..=240).contains(&self.daemon.fps) {
            return Err(format!("Invalid FPS: {} (expected 1..=240)", self.daemon.fps,).into());
        }

        if self.transition.duration > 10_000 {
            return Err(format!(
                "Invalid transition duration: {} ms \
                     (expected 0..=10000)",
                self.transition.duration,
            )
            .into());
        }

        Ok(())
    }

    pub(crate) fn from_toml(content: &str) -> AppResult<Self> {
        let config: Self = toml::from_str(content)?;

        config.validate()?;

        Ok(config)
    }

    pub(crate) fn to_toml(&self) -> AppResult<String> {
        self.validate()?;

        let content = toml::to_string_pretty(self)?;

        Ok(content)
    }

    pub(crate) fn load(path: &Path) -> AppResult<Self> {
        match fs::read_to_string(path) {
            Ok(content) => Self::from_toml(&content).map_err(|error| {
                format!("Invalid configuration {}: {}", path.display(), error,).into()
            }),

            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),

            Err(error) => {
                Err(format!("Failed to read configuration {}: {}", path.display(), error,).into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_daemon_config() {
        let config = PersistentConfig::default();

        assert_eq!(config.daemon.fps, 60);

        assert!(matches!(config.daemon.backend, RenderBackend::Shm));

        assert!(matches!(config.daemon.hwdec, HwDecode::None));

        assert!(matches!(config.daemon.gpu_transfer, GpuTransfer::Download));
    }

    #[test]
    fn default_transition_config() {
        let config = PersistentConfig::default();

        assert_eq!(config.transition.duration, 800);

        assert!(matches!(config.transition.easing, Easing::SmoothStep));
    }

    #[test]
    fn default_wallpaper_config() {
        let config = PersistentConfig::default();

        assert!(config.wallpaper.looping);

        assert!(matches!(config.wallpaper.mode, ScaleMode::Fill));
    }

    #[test]
    fn empty_toml_uses_defaults() {
        let config = PersistentConfig::from_toml("").unwrap();

        assert_eq!(config.daemon.fps, 60);
        assert_eq!(config.transition.duration, 800);
        assert!(config.wallpaper.looping);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let config = PersistentConfig::from_toml(
            r#"
        [daemon]
        fps = 120
        "#,
        )
        .unwrap();

        assert_eq!(config.daemon.fps, 120);

        assert!(matches!(config.daemon.backend, RenderBackend::Shm));

        assert_eq!(config.transition.duration, 800);
    }

    #[test]
    fn parse_complete_config() {
        let config = PersistentConfig::from_toml(
            r#"
        [daemon]
        fps = 144
        backend = "egl"
        hwdec = "cuda"
        gpu_transfer = "direct"

        [transition]
        duration = 1500
        easing = "ease-in-out-cubic"

        [wallpaper]
        mode = "fit"
        loop = false
        "#,
        )
        .unwrap();

        assert_eq!(config.daemon.fps, 144);

        assert!(matches!(config.daemon.backend, RenderBackend::Egl));

        assert!(matches!(config.daemon.hwdec, HwDecode::Cuda));

        assert!(matches!(config.daemon.gpu_transfer, GpuTransfer::Direct));

        assert_eq!(config.transition.duration, 1500);

        assert!(matches!(config.transition.easing, Easing::EaseInOutCubic));

        assert!(matches!(config.wallpaper.mode, ScaleMode::Fit));

        assert!(!config.wallpaper.looping);
    }

    #[test]
    fn reject_invalid_fps() {
        for fps in [0, 241, 1000] {
            let content = format!("[daemon]\nfps = {fps}");

            assert!(PersistentConfig::from_toml(&content).is_err());
        }
    }

    #[test]
    fn accept_fps_boundaries() {
        for fps in [1, 240] {
            let content = format!("[daemon]\nfps = {fps}");

            assert!(PersistentConfig::from_toml(&content).is_ok());
        }
    }

    #[test]
    fn reject_invalid_transition_duration() {
        let result = PersistentConfig::from_toml(
            r#"
        [transition]
        duration = 10001
        "#,
        );

        assert!(result.is_err());
    }

    #[test]
    fn accept_transition_duration_boundaries() {
        for duration in [0, 10_000] {
            let content = format!("[transition]\nduration = {duration}");

            assert!(PersistentConfig::from_toml(&content).is_ok());
        }
    }

    #[test]
    fn reject_unknown_field() {
        let result = PersistentConfig::from_toml(
            r#"
        [daemon]
        fpx = 120
        "#,
        );

        assert!(result.is_err());
    }

    #[test]
    fn reject_unknown_backend() {
        let result = PersistentConfig::from_toml(
            r#"
        [daemon]
        backend = "vulkan"
        "#,
        );

        assert!(result.is_err());
    }

    #[test]
    fn reject_invalid_toml_syntax() {
        let result = PersistentConfig::from_toml("[daemon\nfps = 60");

        assert!(result.is_err());
    }

    #[test]
    fn toml_roundtrip() {
        let mut config = PersistentConfig::default();

        config.daemon.fps = 144;
        config.daemon.backend = RenderBackend::Egl;
        config.wallpaper.looping = false;

        let serialized = config.to_toml().unwrap();

        let restored = PersistentConfig::from_toml(&serialized).unwrap();

        assert_eq!(restored.to_toml().unwrap(), serialized,);
    }

    #[test]
    fn missing_file_uses_defaults() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("config.toml");

        let config = PersistentConfig::load(&path).unwrap();

        assert_eq!(config.daemon.fps, 60);
        assert!(!path.exists());
    }

    #[test]
    fn load_valid_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("config.toml");

        fs::write(&path, "[daemon]\nfps = 120").unwrap();

        let config = PersistentConfig::load(&path).unwrap();

        assert_eq!(config.daemon.fps, 120);
    }

    #[test]
    fn reject_invalid_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("config.toml");

        fs::write(&path, "[daemon]\nfps = 0").unwrap();

        assert!(PersistentConfig::load(&path).is_err());
    }

    #[test]
    fn reject_directory_as_config_file() {
        let directory = tempfile::tempdir().unwrap();

        assert!(PersistentConfig::load(directory.path()).is_err());
    }
}
