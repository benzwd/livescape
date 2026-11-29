use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::ipc::protocol::DaemonStatus;

#[derive(Debug, Default)]
pub(crate) struct ActiveWallpapers {
    entries: HashMap<PathBuf, Vec<String>>,
}

impl ActiveWallpapers {
    pub(crate) fn from_status(status: Option<&DaemonStatus>) -> Self {
        let mut entries = HashMap::<PathBuf, Vec<String>>::new();

        if let Some(status) = status {
            for output in &status.outputs {
                let Some(path) = &output.current_wallpaper else {
                    continue;
                };

                entries
                    .entry(path.clone())
                    .or_default()
                    .push(output.name.clone());
            }
        }

        for outputs in entries.values_mut() {
            outputs.sort();
        }

        Self { entries }
    }

    pub(crate) fn outputs_for(&self, path: &Path) -> &[String] {
        self.entries
            .get(path)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_daemon_has_no_active_wallpapers() {
        let active = ActiveWallpapers::from_status(None);

        assert!(active.outputs_for(Path::new("/tmp/bg.mp4")).is_empty());
    }

    #[test]
    fn unknown_wallpaper_has_no_outputs() {
        let active = ActiveWallpapers::default();

        assert!(active.outputs_for(Path::new("/tmp/unknown.mp4")).is_empty());
    }

    #[test]
    fn wallpaper_can_have_multiple_outputs() {
        let path = PathBuf::from("/tmp/bg.mp4");

        let mut active = ActiveWallpapers::default();

        active.entries.insert(
            path.clone(),
            vec!["DP-2".to_string(), "HDMI-A-1".to_string()],
        );

        assert_eq!(active.outputs_for(&path), &["DP-2", "HDMI-A-1"],);
    }
}
