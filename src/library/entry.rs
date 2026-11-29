use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::{AppResult, media::MediaKind};

use super::metadata::MediaMetadata;
use super::origin::WallpaperOrigin;

#[derive(Debug, Clone)]
pub(crate) struct LibraryEntry {
    pub(crate) path: PathBuf,

    pub(crate) name: String,

    pub(crate) kind: MediaKind,

    pub(crate) size_bytes: u64,

    pub(crate) modified: Option<SystemTime>,

    pub(crate) metadata: Option<MediaMetadata>,

    pub(crate) thumbnail: Option<PathBuf>,

    pub(crate) origin: WallpaperOrigin,
}

impl LibraryEntry {
    pub(crate) fn from_path(path: &Path) -> AppResult<Self> {
        let path = path.canonicalize()?;

        let file_metadata = fs::metadata(&path)?;

        if !file_metadata.is_file() {
            return Err(format!("Not a regular file: {}", path.display(),).into());
        }

        let kind = MediaKind::detect(&path)?;

        let name = path
            .file_stem()
            .ok_or("Media file has no name")?
            .to_string_lossy()
            .into_owned();

        Ok(Self {
            path,
            name,
            kind,
            size_bytes: file_metadata.len(),
            modified: file_metadata.modified().ok(),
            metadata: None,
            thumbnail: None,
            origin: WallpaperOrigin::Personal,
        })
    }

    pub(crate) fn is_image(&self) -> bool {
        self.kind == MediaKind::Image
    }

    pub(crate) fn is_video(&self) -> bool {
        self.kind == MediaKind::Video
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_image_entry() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("wallpaper.png");

        fs::write(&path, b"test").unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert_eq!(entry.name, "wallpaper");
        assert_eq!(entry.kind, MediaKind::Image);
        assert_eq!(entry.size_bytes, 4);
        assert!(entry.is_image());
        assert!(!entry.is_video());
    }

    #[test]
    fn create_video_entry() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("animated.mp4");

        fs::write(&path, b"video").unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert_eq!(entry.name, "animated");
        assert_eq!(entry.kind, MediaKind::Video);
        assert_eq!(entry.size_bytes, 5);
        assert!(entry.is_video());
        assert!(!entry.is_image());
    }

    #[test]
    fn entry_path_is_canonical() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.jpg");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert_eq!(entry.path, path.canonicalize().unwrap(),);
    }

    #[test]
    fn metadata_is_initially_missing() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert!(entry.metadata.is_none());
        assert!(entry.thumbnail.is_none());
    }

    #[test]
    fn missing_file_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("missing.mp4");

        assert!(LibraryEntry::from_path(&path).is_err());
    }

    #[test]
    fn directory_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("fake.mp4");

        fs::create_dir(&path).unwrap();

        assert!(LibraryEntry::from_path(&path).is_err());
    }

    #[test]
    fn unsupported_extension_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("document.txt");

        fs::write(&path, []).unwrap();

        assert!(LibraryEntry::from_path(&path).is_err());
    }

    #[test]
    fn filename_with_spaces() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("Night City 4K.mp4");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert_eq!(entry.name, "Night City 4K");
    }
}
