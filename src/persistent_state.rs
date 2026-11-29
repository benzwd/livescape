use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::AppResult;
use crate::atomic_write::atomic_write;

const STATE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PersistentState {
    pub(crate) version: u32,
    pub(crate) wallpaper: WallpaperAssignment,
    pub(crate) outputs: BTreeMap<String, WallpaperAssignment>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WallpaperAssignment {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) path: Option<PathBuf>,
}

impl Default for PersistentState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            wallpaper: WallpaperAssignment::default(),
            outputs: BTreeMap::new(),
        }
    }
}

impl PersistentState {
    pub(crate) fn validate(&self) -> AppResult<()> {
        if self.version != STATE_VERSION {
            return Err(format!(
                "Unsupported state version: {} (expected {})",
                self.version, STATE_VERSION,
            )
            .into());
        }

        Ok(())
    }

    pub(crate) fn from_toml(content: &str) -> AppResult<Self> {
        let state: Self = toml::from_str(content)?;

        state.validate()?;

        Ok(state)
    }

    pub(crate) fn to_toml(&self) -> AppResult<String> {
        self.validate()?;

        Ok(toml::to_string_pretty(self)?)
    }

    pub(crate) fn load(path: &Path) -> AppResult<Self> {
        match fs::read_to_string(path) {
            Ok(content) => Self::from_toml(&content).map_err(|error| {
                format!("Invalid persistent state {}: {}", path.display(), error,).into()
            }),

            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),

            Err(error) => Err(format!(
                "Failed to read persistent state {}: {}",
                path.display(),
                error,
            )
            .into()),
        }
    }

    pub(crate) fn assignment_for_output(&self, output: &str) -> &WallpaperAssignment {
        self.outputs.get(output).unwrap_or(&self.wallpaper)
    }

    pub(crate) fn set_global(&mut self, path: Option<PathBuf>) {
        self.wallpaper = WallpaperAssignment { path };
        self.outputs.clear();
    }

    pub(crate) fn set_output(&mut self, output: String, path: Option<PathBuf>) {
        self.outputs.insert(output, WallpaperAssignment { path });
    }

    pub(crate) fn clear_output(&mut self, output: &str) {
        self.outputs.remove(output);
    }

    pub(crate) fn save(&self, path: &Path) -> AppResult<()> {
        let content = self.to_toml()?;

        atomic_write(path, content.as_bytes())?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state() {
        let state = PersistentState::default();

        assert_eq!(state.version, STATE_VERSION);
        assert!(state.wallpaper.path.is_none());
        assert!(state.outputs.is_empty());
    }

    #[test]
    fn empty_toml_uses_defaults() {
        let state = PersistentState::from_toml("").unwrap();

        assert_eq!(state, PersistentState::default());
    }

    #[test]
    fn reject_unsupported_version() {
        let result = PersistentState::from_toml("version = 999");

        assert!(result.is_err());
    }

    #[test]
    fn parse_wallpaper_assignments() {
        let state = PersistentState::from_toml(
            r#"
            version = 1

            [wallpaper]
            path = "/media/bg.mp4"

            [outputs.HDMI-A-1]
            path = "/media/vertical.mp4"
            "#,
        )
        .unwrap();

        assert_eq!(
            state.wallpaper.path.as_deref(),
            Some(Path::new("/media/bg.mp4")),
        );

        assert_eq!(
            state.outputs["HDMI-A-1"].path.as_deref(),
            Some(Path::new("/media/vertical.mp4")),
        );
    }

    #[test]
    fn output_inherits_default_assignment() {
        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        assert_eq!(
            state.assignment_for_output("DP-2").path.as_deref(),
            Some(Path::new("/media/bg.mp4")),
        );
    }

    #[test]
    fn output_overrides_default_assignment() {
        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output(
            "HDMI-A-1".into(),
            Some(PathBuf::from("/media/vertical.mp4")),
        );

        assert_eq!(
            state.assignment_for_output("HDMI-A-1").path.as_deref(),
            Some(Path::new("/media/vertical.mp4")),
        );

        assert_eq!(
            state.assignment_for_output("DP-2").path.as_deref(),
            Some(Path::new("/media/bg.mp4")),
        );
    }

    #[test]
    fn global_assignment_clears_overrides() {
        let mut state = PersistentState::default();

        state.set_output("DP-2".into(), Some(PathBuf::from("/media/first.mp4")));

        state.set_output("HDMI-A-1".into(), Some(PathBuf::from("/media/second.mp4")));

        state.set_global(Some(PathBuf::from("/media/global.mp4")));

        assert!(state.outputs.is_empty());

        assert_eq!(
            state.assignment_for_output("DP-2").path.as_deref(),
            Some(Path::new("/media/global.mp4")),
        );
    }

    #[test]
    fn clear_output_restores_inheritance() {
        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output(
            "HDMI-A-1".into(),
            Some(PathBuf::from("/media/vertical.mp4")),
        );

        state.clear_output("HDMI-A-1");

        assert_eq!(state.assignment_for_output("HDMI-A-1"), &state.wallpaper,);
    }

    #[test]
    fn explicit_gradient_overrides_default() {
        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output("HDMI-A-1".into(), None);

        assert!(state.assignment_for_output("HDMI-A-1").path.is_none());

        assert!(state.wallpaper.path.is_some());
    }

    #[test]
    fn persistent_state_roundtrip() {
        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output(
            "HDMI-A-1".into(),
            Some(PathBuf::from("/media/vertical.mp4")),
        );

        state.set_output("DP-2".into(), None);

        let serialized = state.to_toml().unwrap();

        let restored = PersistentState::from_toml(&serialized).unwrap();

        assert_eq!(restored, state);
    }

    #[test]
    fn missing_state_file_uses_defaults() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("state.toml");

        let state = PersistentState::load(&path).unwrap();

        assert_eq!(state, PersistentState::default());
        assert!(!path.exists());
    }

    #[test]
    fn load_valid_state_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("state.toml");

        fs::write(
            &path,
            r#"
            version = 1

            [wallpaper]
            path = "/media/bg.mp4"
            "#,
        )
        .unwrap();

        let state = PersistentState::load(&path).unwrap();

        assert_eq!(
            state.wallpaper.path.as_deref(),
            Some(Path::new("/media/bg.mp4")),
        );
    }

    #[test]
    fn reject_invalid_state_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("state.toml");

        fs::write(&path, "version = 999").unwrap();

        assert!(PersistentState::load(&path).is_err());
    }

    #[test]
    fn reject_unknown_state_field() {
        let result = PersistentState::from_toml("unknown = true");

        assert!(result.is_err());
    }

    #[test]
    fn save_and_reload_state() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output("HDMI-A-1".into(), Some(PathBuf::from("/media/test.mp4")));

        state.save(&path).unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored, state);
    }

    #[test]
    fn save_replaces_previous_state() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/old.mp4")));

        state.save(&path).unwrap();

        state.set_global(Some(PathBuf::from("/media/new.mp4")));

        state.save(&path).unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored, state);
    }

    #[test]
    fn invalid_state_does_not_overwrite_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let original = PersistentState::default();

        original.save(&path).unwrap();

        let mut invalid = original.clone();

        invalid.version = 999;

        assert!(invalid.save(&path).is_err());

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored, original);
    }

    #[test]
    fn save_preserves_explicit_gradient_assignment() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut state = PersistentState::default();

        state.set_global(Some(PathBuf::from("/media/bg.mp4")));

        state.set_output("HDMI-A-1".into(), None);

        state.save(&path).unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored, state);

        assert!(restored.outputs.contains_key("HDMI-A-1"));
    }
}
