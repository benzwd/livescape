pub(crate) mod catalog;
pub(crate) mod entry;
pub(crate) mod import;
pub(crate) mod metadata;
pub(crate) mod origin;
pub(crate) mod thumbnail;

use crate::{AppResult, paths::AppPaths};

use catalog::Catalog;
use origin::WallpaperOrigin;

use std::path::Path;

use entry::LibraryEntry;

#[derive(Debug, Default)]
pub(crate) struct Library {
    entries: Vec<LibraryEntry>,
}

impl Library {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn entries(&self) -> &[LibraryEntry] {
        &self.entries
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn get(&self, path: &Path) -> Option<&LibraryEntry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    pub(crate) fn insert(&mut self, entry: LibraryEntry) -> bool {
        if self.get(&entry.path).is_some() {
            return false;
        }

        self.entries.push(entry);

        true
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn sort_by_name(&mut self) {
        self.entries.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
    }

    pub(crate) fn load(paths: &AppPaths, builtin_root: &Path) -> AppResult<Self> {
        let mut library = Self::new();

        let builtin_catalog = builtin_root.join("catalog.toml");

        if let Some(catalog) = Self::load_optional_catalog(&builtin_catalog)? {
            catalog.populate(&mut library, builtin_root, WallpaperOrigin::Builtin)?;
        }

        let personal_catalog = paths.library_file();

        if let Some(catalog) = Self::load_optional_catalog(&personal_catalog)? {
            catalog.populate(&mut library, &paths.data_dir, WallpaperOrigin::Personal)?;
        }

        Ok(library)
    }

    fn load_optional_catalog(path: &Path) -> AppResult<Option<Catalog>> {
        match std::fs::read_to_string(path) {
            Ok(content) => Ok(Some(Catalog::from_toml(&content)?)),

            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),

            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn prepare_thumbnails(&mut self, paths: &AppPaths) {
        for entry in &mut self.entries {
            if let Err(error) = thumbnail::ensure_thumbnail(paths, entry) {
                eprintln!("Failed to prepare thumbnail for {}: {error}", entry.name,);
            }
        }
    }

    pub(crate) fn import(&mut self, paths: &AppPaths, source: &Path) -> AppResult<LibraryEntry> {
        let entry = import::import_wallpaper(paths, source)?;

        self.insert(entry.clone());

        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    #[test]
    fn new_library_is_empty() {
        let library = Library::new();

        assert!(library.is_empty());
        assert_eq!(library.len(), 0);
        assert!(library.entries().is_empty());
    }

    #[test]
    fn insert_entry() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        let mut library = Library::new();

        assert!(library.insert(entry));
        assert_eq!(library.len(), 1);
        assert!(!library.is_empty());
    }

    #[test]
    fn duplicate_entry_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        let mut library = Library::new();

        assert!(library.insert(entry.clone()));
        assert!(!library.insert(entry));

        assert_eq!(library.len(), 1);
    }

    #[test]
    fn find_entry_by_path() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.png");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        let canonical_path = entry.path.clone();

        let mut library = Library::new();

        library.insert(entry);

        let found = library.get(&canonical_path).unwrap();

        assert_eq!(found.name, "bg");
    }

    #[test]
    fn unknown_entry_returns_none() {
        let library = Library::new();

        assert!(library.get(Path::new("/missing.mp4")).is_none());
    }

    #[test]
    fn clear_library() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        let mut library = Library::new();

        library.insert(entry);
        library.clear();

        assert!(library.is_empty());
    }

    fn test_paths(root: &Path) -> AppPaths {
        AppPaths {
            config_dir: root.join("config"),
            state_dir: root.join("state"),
            cache_dir: root.join("cache"),
            data_dir: root.join("data"),
        }
    }

    fn create_test_image(path: &Path) {
        let image = image::RgbImage::from_pixel(640, 360, image::Rgb([20, 100, 200]));

        image.save(path).unwrap();
    }

    #[test]
    fn import_image_with_thumbnail() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let source = directory.path().join("bg.png");

        create_test_image(&source);

        let mut library = Library::new();

        let entry = library.import(&paths, &source).unwrap();

        assert_eq!(library.len(), 1);

        assert!(entry.path.is_file());
        assert_ne!(entry.path, source);

        assert!(paths.library_file().is_file());

        let thumbnail = entry.thumbnail.unwrap();

        assert!(thumbnail.is_file());

        let image = image::open(thumbnail).unwrap();

        assert_eq!(image.width(), 320);
        assert_eq!(image.height(), 180);
    }

    #[test]
    fn importing_same_file_twice_reuses_existing_wallpaper() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let source = directory.path().join("bg.png");

        create_test_image(&source);

        let mut library = Library::new();

        let first = library.import(&paths, &source).unwrap();
        let second = library.import(&paths, &source).unwrap();

        assert_eq!(first.path, second.path);
        assert_eq!(library.len(), 1);

        let catalog = catalog::Catalog::load(&paths.library_file()).unwrap();

        assert_eq!(catalog.wallpapers.len(), 1);
        assert_eq!(fs::read_dir(paths.wallpapers_dir()).unwrap().count(), 1);
    }

    #[test]
    fn importing_different_file_with_same_name_keeps_both() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let first_source = directory.path().join("a").join("bg.png");
        let second_source = directory.path().join("b").join("bg.png");

        fs::create_dir_all(first_source.parent().unwrap()).unwrap();
        fs::create_dir_all(second_source.parent().unwrap()).unwrap();

        create_test_image(&first_source);

        image::RgbImage::from_pixel(640, 360, image::Rgb([200, 100, 20]))
            .save(&second_source)
            .unwrap();

        let mut library = Library::new();

        let first = library.import(&paths, &first_source).unwrap();
        let second = library.import(&paths, &second_source).unwrap();

        assert_ne!(first.path, second.path);
        assert_eq!(library.len(), 2);
    }

    #[test]
    fn imported_wallpaper_survives_restart() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let source = directory.path().join("bg.png");

        create_test_image(&source);

        let mut library = Library::new();

        let entry = library.import(&paths, &source).unwrap();

        fs::remove_file(&source).unwrap();

        drop(library);

        let builtin_root = directory.path().join("builtin");

        let restored = Library::load(&paths, &builtin_root).unwrap();

        assert_eq!(restored.len(), 1);

        let restored_entry = &restored.entries()[0];

        assert_eq!(restored_entry.path, entry.path);
        assert!(restored_entry.path.is_file());
    }

    #[test]
    fn existing_thumbnail_is_reused() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let source = directory.path().join("bg.png");

        create_test_image(&source);

        let mut library = Library::new();

        let mut entry = library.import(&paths, &source).unwrap();

        let thumbnail = entry.thumbnail.clone().unwrap();

        let before = fs::metadata(&thumbnail).unwrap().modified().unwrap();

        entry.thumbnail = None;

        let cached = thumbnail::ensure_thumbnail(&paths, &mut entry).unwrap();

        let after = fs::metadata(&cached).unwrap().modified().unwrap();

        assert_eq!(cached, thumbnail);
        assert_eq!(before, after);
        assert_eq!(entry.thumbnail, Some(cached));
    }

    #[test]
    fn corrupted_media_is_not_imported() {
        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let source = directory.path().join("broken.png");

        fs::write(&source, b"invalid image").unwrap();

        let mut library = Library::new();

        assert!(library.import(&paths, &source).is_err());

        assert!(library.is_empty());
        assert!(!paths.library_file().exists());
    }

    #[test]
    #[ignore = "requires a local video file"]
    fn import_real_video() {
        let source =
            std::env::var_os("LIVESCAPE_TEST_VIDEO").expect("Missing LIVESCAPE_TEST_VIDEO");

        let directory = tempfile::tempdir().unwrap();

        let paths = test_paths(directory.path());

        let mut library = Library::new();

        let entry = library.import(&paths, Path::new(&source)).unwrap();

        assert!(entry.is_video());
        assert!(entry.path.is_file());

        let thumbnail = entry.thumbnail.unwrap();

        let image = image::open(&thumbnail).unwrap();

        assert_eq!(image.width(), 320);
        assert_eq!(image.height(), 180);

        println!("Video import successful");
        println!("Thumbnail: {}", thumbnail.display());
    }
}
