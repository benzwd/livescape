use std::{
    fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

use crate::{AppResult, paths::AppPaths};

use super::{
    catalog::{Catalog, CatalogEntry},
    entry::LibraryEntry,
    thumbnail::{load_preview, save_thumbnail},
};

pub(crate) fn import_wallpaper(paths: &AppPaths, source: &Path) -> AppResult<LibraryEntry> {
    let source_entry = LibraryEntry::from_path(source)?;

    // Validate the media before copying it.
    let preview = load_preview(&source_entry)?;

    paths.ensure_wallpapers_dir()?;

    let catalog_path = paths.library_file();

    let mut catalog = load_personal_catalog(&catalog_path)?;

    if let Some(existing) = find_existing(&catalog, &paths.data_dir, &source_entry.path)? {
        return Ok(existing);
    }

    let destination = available_destination(&paths.wallpapers_dir(), &source_entry.path)?;

    let relative_path = destination.strip_prefix(&paths.data_dir)?.to_path_buf();

    let mut temporary = tempfile::NamedTempFile::new_in(paths.wallpapers_dir())?;

    let mut input = fs::File::open(&source_entry.path)?;

    std::io::copy(&mut input, temporary.as_file_mut())?;

    temporary.as_file().sync_all()?;

    temporary.persist_noclobber(&destination)?;

    let mut entry = LibraryEntry::from_path(&destination)?;

    entry.name = source_entry.name.clone();

    catalog.wallpapers.push(CatalogEntry {
        name: entry.name.clone(),
        file: relative_path,
    });

    catalog.save(&catalog_path)?;

    // A thumbnail failure must not invalidate an import.
    if let Err(error) = save_thumbnail(paths, &mut entry, &preview) {
        eprintln!("Failed to generate thumbnail for {}: {error}", entry.name,);
    }

    Ok(entry)
}

/// Returns the personal wallpaper whose content is identical to `source`, if any.
fn find_existing(catalog: &Catalog, root: &Path, source: &Path) -> AppResult<Option<LibraryEntry>> {
    for item in &catalog.wallpapers {
        let candidate = root.join(&item.file);

        // Entries whose file is missing or unreadable cannot be duplicates.
        let Ok(true) = same_content(source, &candidate) else {
            continue;
        };

        let mut entry = LibraryEntry::from_path(&candidate)?;

        entry.name = item.name.clone();

        return Ok(Some(entry));
    }

    Ok(None)
}

fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }

    let mut a = BufReader::new(fs::File::open(a)?);
    let mut b = BufReader::new(fs::File::open(b)?);

    let mut buffer_a = vec![0; 64 * 1024];
    let mut buffer_b = vec![0; 64 * 1024];

    loop {
        let read = a.read(&mut buffer_a)?;

        if read == 0 {
            return Ok(true);
        }

        b.read_exact(&mut buffer_b[..read])?;

        if buffer_a[..read] != buffer_b[..read] {
            return Ok(false);
        }
    }
}

fn load_personal_catalog(path: &Path) -> AppResult<Catalog> {
    match fs::read_to_string(path) {
        Ok(content) => Catalog::from_toml(&content),

        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Catalog::default()),

        Err(error) => Err(error.into()),
    }
}

fn available_destination(directory: &Path, source: &Path) -> AppResult<PathBuf> {
    let stem = source
        .file_stem()
        .ok_or("Missing wallpaper filename")?
        .to_string_lossy();

    let extension = source
        .extension()
        .ok_or("Missing wallpaper extension")?
        .to_string_lossy();

    for index in 0..10_000 {
        let filename = if index == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{index}.{extension}")
        };

        let destination = directory.join(filename);

        match fs::symlink_metadata(&destination) {
            Ok(_) => continue,

            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(destination);
            }

            Err(error) => return Err(error.into()),
        }
    }

    Err("No available wallpaper filename".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_filename() {
        let directory = tempfile::tempdir().unwrap();

        let destination =
            available_destination(directory.path(), Path::new("/tmp/bg.mp4")).unwrap();

        assert_eq!(destination, directory.path().join("bg.mp4"),);
    }

    #[test]
    fn filename_collision() {
        let directory = tempfile::tempdir().unwrap();

        fs::write(directory.path().join("bg.mp4"), []).unwrap();

        let destination =
            available_destination(directory.path(), Path::new("/tmp/bg.mp4")).unwrap();

        assert_eq!(destination, directory.path().join("bg-1.mp4"),);
    }

    #[test]
    fn multiple_filename_collisions() {
        let directory = tempfile::tempdir().unwrap();

        for name in ["bg.mp4", "bg-1.mp4"] {
            fs::write(directory.path().join(name), []).unwrap();
        }

        let destination =
            available_destination(directory.path(), Path::new("/tmp/bg.mp4")).unwrap();

        assert_eq!(destination, directory.path().join("bg-2.mp4"),);
    }

    #[test]
    fn missing_catalog_returns_empty_catalog() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("library.toml");

        let catalog = load_personal_catalog(&path).unwrap();

        assert!(catalog.wallpapers.is_empty());
    }

    #[test]
    fn invalid_catalog_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("library.toml");

        fs::write(&path, "invalid toml").unwrap();

        assert!(load_personal_catalog(&path).is_err());
    }

    #[test]
    fn existing_catalog_is_loaded() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("library.toml");

        fs::write(
            &path,
            r#"
version = 1

[[wallpapers]]
name = "Ocean"
file = "wallpapers/ocean.mp4"
"#,
        )
        .unwrap();

        let catalog = load_personal_catalog(&path).unwrap();

        assert_eq!(catalog.wallpapers.len(), 1);
        assert_eq!(catalog.wallpapers[0].name, "Ocean");
    }
}
