use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::AppResult;

const APP_NAME: &str = "livescape";

#[derive(Debug, Clone)]
pub(crate) struct AppPaths {
    pub(crate) config_dir: PathBuf,
    pub(crate) state_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
    pub(crate) data_dir: PathBuf,
}

fn resolve_xdg_dir(value: Option<OsString>, home: &Path, fallback: &str) -> PathBuf {
    value
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(fallback))
}

impl AppPaths {
    pub(crate) fn discover() -> AppResult<Self> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or("HOME is missing or invalid")?;

        Ok(Self::from_environment(
            &home,
            env::var_os("XDG_CONFIG_HOME"),
            env::var_os("XDG_STATE_HOME"),
            env::var_os("XDG_CACHE_HOME"),
            env::var_os("XDG_DATA_HOME"),
        ))
    }

    fn from_environment(
        home: &Path,
        config: Option<OsString>,
        state: Option<OsString>,
        cache: Option<OsString>,
        data: Option<OsString>,
    ) -> Self {
        Self {
            config_dir: resolve_xdg_dir(config, home, ".config").join(APP_NAME),

            state_dir: resolve_xdg_dir(state, home, ".local/state").join(APP_NAME),

            cache_dir: resolve_xdg_dir(cache, home, ".cache").join(APP_NAME),

            data_dir: resolve_xdg_dir(data, home, ".local/share").join(APP_NAME),
        }
    }

    pub(crate) fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub(crate) fn state_file(&self) -> PathBuf {
        self.state_dir.join("state.toml")
    }

    pub(crate) fn thumbnails_dir(&self) -> PathBuf {
        self.cache_dir.join("thumbnails")
    }

    pub(crate) fn wallpapers_dir(&self) -> PathBuf {
        self.data_dir.join("wallpapers")
    }

    pub(crate) fn ensure_config_dir(&self) -> AppResult<()> {
        fs::create_dir_all(&self.config_dir)?;
        Ok(())
    }

    pub(crate) fn ensure_state_dir(&self) -> AppResult<()> {
        fs::create_dir_all(&self.state_dir)?;
        Ok(())
    }

    pub(crate) fn ensure_thumbnails_dir(&self) -> AppResult<()> {
        fs::create_dir_all(self.thumbnails_dir())?;
        Ok(())
    }

    pub(crate) fn ensure_wallpapers_dir(&self) -> AppResult<()> {
        fs::create_dir_all(self.wallpapers_dir())?;
        Ok(())
    }

    pub(crate) fn library_file(&self) -> PathBuf {
        self.data_dir.join("library.toml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_xdg_directories() {
        let paths = AppPaths::from_environment(Path::new("/home/user"), None, None, None, None);

        assert_eq!(
            paths.config_dir,
            PathBuf::from("/home/user/.config/livescape"),
        );

        assert_eq!(
            paths.state_dir,
            PathBuf::from("/home/user/.local/state/livescape"),
        );

        assert_eq!(
            paths.cache_dir,
            PathBuf::from("/home/user/.cache/livescape"),
        );

        assert_eq!(
            paths.data_dir,
            PathBuf::from("/home/user/.local/share/livescape"),
        );
    }

    #[test]
    fn custom_xdg_directories() {
        let paths = AppPaths::from_environment(
            Path::new("/home/user"),
            Some("/custom/config".into()),
            Some("/custom/state".into()),
            Some("/custom/cache".into()),
            Some("/custom/data".into()),
        );

        assert_eq!(paths.config_dir, PathBuf::from("/custom/config/livescape"),);

        assert_eq!(paths.state_dir, PathBuf::from("/custom/state/livescape"),);

        assert_eq!(paths.cache_dir, PathBuf::from("/custom/cache/livescape"),);

        assert_eq!(paths.data_dir, PathBuf::from("/custom/data/livescape"),);
    }

    #[test]
    fn empty_xdg_variable_uses_fallback() {
        let path = resolve_xdg_dir(Some(OsString::new()), Path::new("/home/user"), ".config");

        assert_eq!(path, PathBuf::from("/home/user/.config"),);
    }

    #[test]
    fn relative_xdg_variable_uses_fallback() {
        let path = resolve_xdg_dir(
            Some("custom/config".into()),
            Path::new("/home/user"),
            ".config",
        );

        assert_eq!(path, PathBuf::from("/home/user/.config"),);
    }

    #[test]
    fn absolute_xdg_variable_is_preserved() {
        let path = resolve_xdg_dir(
            Some("/custom/config".into()),
            Path::new("/home/user"),
            ".config",
        );

        assert_eq!(path, PathBuf::from("/custom/config"),);
    }

    #[test]
    fn config_file_path() {
        let paths = AppPaths::from_environment(Path::new("/home/user"), None, None, None, None);

        assert_eq!(
            paths.config_file(),
            PathBuf::from("/home/user/.config/livescape/config.toml"),
        );
    }

    #[test]
    fn state_file_path() {
        let paths = AppPaths::from_environment(Path::new("/home/user"), None, None, None, None);

        assert_eq!(
            paths.state_file(),
            PathBuf::from("/home/user/.local/state/livescape/state.toml"),
        );
    }

    #[test]
    fn thumbnails_directory_path() {
        let paths = AppPaths::from_environment(Path::new("/home/user"), None, None, None, None);

        assert_eq!(
            paths.thumbnails_dir(),
            PathBuf::from("/home/user/.cache/livescape/thumbnails"),
        );
    }

    #[test]
    fn wallpapers_directory_path() {
        let paths = AppPaths::from_environment(Path::new("/home/user"), None, None, None, None);

        assert_eq!(
            paths.wallpapers_dir(),
            PathBuf::from("/home/user/.local/share/livescape/wallpapers"),
        );
    }

    #[test]
    fn resolving_paths_does_not_create_directories() {
        let directory = tempfile::tempdir().unwrap();

        let paths = AppPaths::from_environment(directory.path(), None, None, None, None);

        assert!(!paths.config_dir.exists());
        assert!(!paths.state_dir.exists());
        assert!(!paths.cache_dir.exists());
        assert!(!paths.data_dir.exists());
    }

    #[test]
    fn create_application_directories() {
        let directory = tempfile::tempdir().unwrap();

        let paths = AppPaths::from_environment(directory.path(), None, None, None, None);

        paths.ensure_config_dir().unwrap();
        paths.ensure_state_dir().unwrap();
        paths.ensure_thumbnails_dir().unwrap();
        paths.ensure_wallpapers_dir().unwrap();

        assert!(paths.config_dir.is_dir());
        assert!(paths.state_dir.is_dir());
        assert!(paths.thumbnails_dir().is_dir());
        assert!(paths.wallpapers_dir().is_dir());
    }

    #[test]
    fn directory_creation_is_idempotent() {
        let directory = tempfile::tempdir().unwrap();

        let paths = AppPaths::from_environment(directory.path(), None, None, None, None);

        paths.ensure_config_dir().unwrap();
        paths.ensure_config_dir().unwrap();

        assert!(paths.config_dir.is_dir());
    }

    #[test]
    fn reject_file_as_directory() {
        let directory = tempfile::tempdir().unwrap();

        let paths = AppPaths::from_environment(directory.path(), None, None, None, None);

        fs::create_dir_all(paths.config_dir.parent().unwrap()).unwrap();

        fs::write(&paths.config_dir, "not a directory").unwrap();

        assert!(paths.ensure_config_dir().is_err());
    }
}
