use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::AppResult;

use super::{Library, entry::LibraryEntry, origin::WallpaperOrigin};

const CATALOG_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CatalogEntry {
    pub(crate) name: String,
    pub(crate) file: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    pub(crate) version: u32,

    #[serde(default)]
    pub(crate) wallpapers: Vec<CatalogEntry>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: CATALOG_VERSION,
            wallpapers: Vec::new(),
        }
    }
}

impl Catalog {
    pub(crate) fn load(path: &Path) -> AppResult<Self> {
        let content = fs::read_to_string(path)?;

        Self::from_toml(&content)
    }

    pub(crate) fn from_toml(content: &str) -> AppResult<Self> {
        let catalog: Self = toml::from_str(content)?;

        catalog.validate()?;

        Ok(catalog)
    }

    pub(crate) fn to_toml(&self) -> AppResult<String> {
        self.validate()?;

        Ok(toml::to_string_pretty(self)?)
    }

    pub(crate) fn validate(&self) -> AppResult<()> {
        if self.version != CATALOG_VERSION {
            return Err(format!("Unsupported catalog version: {}", self.version,).into());
        }

        for entry in &self.wallpapers {
            if entry.name.trim().is_empty() {
                return Err("Wallpaper name cannot be empty".into());
            }

            validate_relative_path(&entry.file)?;
        }

        Ok(())
    }

    pub(crate) fn populate(
        &self,
        library: &mut Library,
        root: &Path,
        origin: WallpaperOrigin,
    ) -> AppResult<usize> {
        self.validate()?;

        let root = root.canonicalize()?;

        let mut added = 0;

        for item in &self.wallpapers {
            let result = (|| -> AppResult<LibraryEntry> {
                let path = root.join(&item.file);

                let mut entry = LibraryEntry::from_path(&path)?;

                if !entry.path.starts_with(&root) {
                    return Err("Wallpaper is outside catalog root".into());
                }

                entry.name = item.name.clone();
                entry.origin = origin;

                Ok(entry)
            })();

            match result {
                Ok(entry) => {
                    if library.insert(entry) {
                        added += 1;
                    }
                }

                Err(error) => {
                    eprintln!("Skipping wallpaper {}: {error}", item.name,);
                }
            }
        }

        Ok(added)
    }

    pub(crate) fn save(&self, path: &Path) -> AppResult<()> {
        let content = self.to_toml()?;

        crate::atomic_write::atomic_write(path, content.as_bytes())?;

        Ok(())
    }
}

fn validate_relative_path(path: &Path) -> AppResult<()> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err("Wallpaper path must be relative".into());
    }

    if !path
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(format!("Invalid wallpaper path: {}", path.display(),).into());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_catalog() {
        let catalog = Catalog::from_toml("version = 1").unwrap();

        assert!(catalog.wallpapers.is_empty());
    }

    #[test]
    fn parse_catalog() {
        let catalog = Catalog::from_toml(
            r#"
version = 1

[[wallpapers]]
name = "Ocean"
file = "wallpapers/ocean.mp4"
"#,
        )
        .unwrap();

        assert_eq!(catalog.wallpapers.len(), 1);
        assert_eq!(catalog.wallpapers[0].name, "Ocean");
    }

    #[test]
    fn unsupported_version() {
        assert!(Catalog::from_toml("version = 99").is_err());
    }

    #[test]
    fn reject_absolute_path() {
        assert!(validate_relative_path(Path::new("/tmp/bg.mp4"),).is_err());
    }

    #[test]
    fn reject_parent_directory() {
        assert!(validate_relative_path(Path::new("../bg.mp4"),).is_err());
    }

    #[test]
    fn catalog_roundtrip() {
        let mut catalog = Catalog::default();

        catalog.wallpapers.push(CatalogEntry {
            name: "Ocean".into(),
            file: PathBuf::from("wallpapers/ocean.mp4"),
        });

        let content = catalog.to_toml().unwrap();

        let restored = Catalog::from_toml(&content).unwrap();

        assert_eq!(restored.version, 1);
        assert_eq!(restored.wallpapers.len(), 1);
        assert_eq!(restored.wallpapers[0].name, "Ocean");
    }

    #[test]
    fn populate_library() {
        let directory = tempfile::tempdir().unwrap();

        fs::write(directory.path().join("bg.mp4"), []).unwrap();

        let mut catalog = Catalog::default();

        catalog.wallpapers.push(CatalogEntry {
            name: "Official Wallpaper".into(),
            file: PathBuf::from("bg.mp4"),
        });

        let mut library = Library::new();

        let added = catalog
            .populate(&mut library, directory.path(), WallpaperOrigin::Builtin)
            .unwrap();

        assert_eq!(added, 1);
        assert_eq!(library.len(), 1);

        let entry = &library.entries()[0];

        assert_eq!(entry.name, "Official Wallpaper");
        assert_eq!(entry.origin, WallpaperOrigin::Builtin);
    }

    #[test]
    fn skip_missing_wallpaper() {
        let directory = tempfile::tempdir().unwrap();

        let mut catalog = Catalog::default();

        catalog.wallpapers.push(CatalogEntry {
            name: "Missing".into(),
            file: PathBuf::from("missing.mp4"),
        });

        let mut library = Library::new();

        let added = catalog
            .populate(&mut library, directory.path(), WallpaperOrigin::Personal)
            .unwrap();

        assert_eq!(added, 0);
        assert!(library.is_empty());
    }
}
