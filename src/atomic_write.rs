use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};

use tempfile::NamedTempFile;

use crate::AppResult;

pub(crate) fn atomic_write(path: &Path, content: &[u8]) -> AppResult<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    fs::create_dir_all(parent)?;

    let mut temporary = NamedTempFile::new_in(parent)?;

    temporary.write_all(content)?;

    temporary.as_file().sync_all()?;

    temporary.persist(path)?;

    File::open(parent)?.sync_all()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_new_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        atomic_write(&path, b"version = 1").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"version = 1",);
    }

    #[test]
    fn replaces_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        fs::write(&path, b"old content").unwrap();

        atomic_write(&path, b"new content").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new content",);
    }

    #[test]
    fn replaces_longer_content() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        fs::write(&path, b"very long previous content").unwrap();

        atomic_write(&path, b"new").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new",);
    }

    #[test]
    fn creates_parent_directories() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("livescape").join("state.toml");

        atomic_write(&path, b"version = 1").unwrap();

        assert!(path.is_file());
    }

    #[test]
    fn supports_empty_content() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        atomic_write(&path, b"").unwrap();

        assert!(fs::read(&path).unwrap().is_empty());
    }

    #[test]
    fn leaves_no_temporary_file_after_success() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        atomic_write(&path, b"version = 1").unwrap();

        let count = fs::read_dir(directory.path()).unwrap().count();

        assert_eq!(count, 1);
    }

    #[test]
    fn rejects_directory_destination() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        fs::create_dir(&path).unwrap();

        assert!(atomic_write(&path, b"version = 1").is_err());

        assert!(path.is_dir());

        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1,);
    }

    #[test]
    fn supports_repeated_writes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        for index in 0..10 {
            let content = format!("value = {index}");

            atomic_write(&path, content.as_bytes()).unwrap();

            assert_eq!(fs::read_to_string(&path).unwrap(), content,);
        }
    }
}
