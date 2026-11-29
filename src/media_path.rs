use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crate::{AppResult, media::MediaKind};

#[derive(Debug)]
pub(crate) enum ResolvedWallpaper {
    Gradient,

    Media { path: PathBuf, kind: MediaKind },
}

fn expand_home(path: &Path, home: &Path) -> AppResult<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }

    if let Ok(relative) = path.strip_prefix("~") {
        if !home.is_absolute() {
            return Err("HOME must be an absolute path".into());
        }

        return Ok(home.join(relative));
    }

    Err(format!("Expected an absolute path or ~/ path: {}", path.display(),).into())
}

fn resolve_media_path(path: &Path, home: &Path) -> AppResult<PathBuf> {
    let expanded = expand_home(path, home)?;

    let canonical = fs::canonicalize(&expanded).map_err(|error| {
        format!(
            "Failed to resolve media path {}: {}",
            expanded.display(),
            error,
        )
    })?;

    if !canonical.is_file() {
        return Err(format!("Media path is not a regular file: {}", canonical.display(),).into());
    }

    Ok(canonical)
}

fn resolve_wallpaper_with_home(path: Option<&Path>, home: &Path) -> AppResult<ResolvedWallpaper> {
    let Some(path) = path else {
        return Ok(ResolvedWallpaper::Gradient);
    };

    let path = resolve_media_path(path, home)?;

    let kind = MediaKind::detect(&path)?;

    Ok(ResolvedWallpaper::Media { path, kind })
}

pub(crate) fn resolve_wallpaper(path: Option<&Path>) -> AppResult<ResolvedWallpaper> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();

    resolve_wallpaper_with_home(path, &home)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::os::unix::fs::symlink;

    #[test]
    fn absolute_path_is_preserved() {
        let path = expand_home(Path::new("/media/bg.mp4"), Path::new("/home/user")).unwrap();

        assert_eq!(path, PathBuf::from("/media/bg.mp4"),);
    }

    #[test]
    fn expand_home_prefix() {
        let path = expand_home(Path::new("~/Pictures/bg.mp4"), Path::new("/home/user")).unwrap();

        assert_eq!(path, PathBuf::from("/home/user/Pictures/bg.mp4"),);
    }

    #[test]
    fn reject_relative_path() {
        let result = expand_home(Path::new("assets/test.mp4"), Path::new("/home/user"));

        assert!(result.is_err());
    }

    #[test]
    fn reject_other_user_home() {
        let result = expand_home(Path::new("~other/bg.mp4"), Path::new("/home/user"));

        assert!(result.is_err());
    }

    #[test]
    fn reject_invalid_home() {
        let result = expand_home(Path::new("~/bg.mp4"), Path::new(""));

        assert!(result.is_err());
    }

    #[test]
    fn absolute_path_does_not_require_home() {
        let result = expand_home(Path::new("/media/bg.mp4"), Path::new(""));

        assert!(result.is_ok());
    }

    #[test]
    fn resolve_existing_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let resolved = resolve_media_path(&path, directory.path()).unwrap();

        assert_eq!(resolved, fs::canonicalize(&path).unwrap(),);
    }

    #[test]
    fn resolve_home_relative_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let resolved = resolve_media_path(Path::new("~/bg.mp4"), directory.path()).unwrap();

        assert_eq!(resolved, fs::canonicalize(&path).unwrap(),);
    }

    #[test]
    fn resolve_symbolic_link() {
        let directory = tempfile::tempdir().unwrap();

        let original = directory.path().join("bg.mp4");
        let link = directory.path().join("link.mp4");

        fs::write(&original, []).unwrap();

        symlink(&original, &link).unwrap();

        let resolved = resolve_media_path(&link, directory.path()).unwrap();

        assert_eq!(resolved, fs::canonicalize(&original).unwrap(),);
    }

    #[test]
    fn reject_missing_file() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("missing.mp4");

        let result = resolve_media_path(&path, directory.path());

        assert!(result.is_err());
    }

    #[test]
    fn reject_directory_as_media() {
        let directory = tempfile::tempdir().unwrap();

        let result = resolve_media_path(directory.path(), directory.path());

        assert!(result.is_err());
    }

    #[test]
    fn resolve_gradient() {
        let resolved = resolve_wallpaper(None).unwrap();

        assert!(matches!(resolved, ResolvedWallpaper::Gradient));
    }

    #[test]
    fn resolve_video_wallpaper() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let resolved = resolve_wallpaper_with_home(Some(&path), directory.path()).unwrap();

        match resolved {
            ResolvedWallpaper::Media { path: actual, kind } => {
                assert_eq!(actual, fs::canonicalize(&path).unwrap(),);

                assert!(matches!(kind, MediaKind::Video));
            }

            ResolvedWallpaper::Gradient => {
                panic!("Expected video wallpaper");
            }
        }
    }

    #[test]
    fn resolve_image_wallpaper() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.png");

        fs::write(&path, []).unwrap();

        let resolved = resolve_wallpaper_with_home(Some(&path), directory.path()).unwrap();

        assert!(matches!(
            resolved,
            ResolvedWallpaper::Media {
                kind: MediaKind::Image,
                ..
            }
        ));
    }

    #[test]
    fn reject_unsupported_media_extension() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.txt");

        fs::write(&path, []).unwrap();

        let result = resolve_wallpaper_with_home(Some(&path), directory.path());

        assert!(result.is_err());
    }
}
