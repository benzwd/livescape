use std::path::{Path, PathBuf};

use crate::{
    AppResult, persistent_state::PersistentState, source_target::SourceTarget,
    wallpaper_request::RequestOrigin,
};

pub(crate) struct PersistentStore {
    path: PathBuf,
    state: PersistentState,
}

impl PersistentStore {
    pub(crate) fn load(path: PathBuf) -> AppResult<Self> {
        let state = PersistentState::load(&path)?;

        Ok(Self { path, state })
    }

    pub(crate) fn state(&self) -> &PersistentState {
        &self.state
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn record_assignment(
        &mut self,
        target: &SourceTarget,
        path: Option<PathBuf>,
        origin: RequestOrigin,
    ) -> AppResult<()> {
        if origin == RequestOrigin::Restore {
            return Ok(());
        }

        match target {
            SourceTarget::All => {
                self.state.set_global(path);
            }

            SourceTarget::Output(name) => {
                self.state.set_output(name.clone(), path);
            }
        }

        self.state.save(&self.path)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_missing_store() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("state.toml");

        let store = PersistentStore::load(path.clone()).unwrap();

        assert_eq!(store.state(), &PersistentState::default(),);

        assert_eq!(store.path(), path.as_path());
        assert!(!path.exists());
    }

    #[test]
    fn user_global_assignment_is_saved() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        let media = PathBuf::from("/media/bg.mp4");

        store
            .record_assignment(&SourceTarget::All, Some(media.clone()), RequestOrigin::User)
            .unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored.wallpaper.path, Some(media),);
    }

    #[test]
    fn user_output_assignment_is_saved() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        let media = PathBuf::from("/media/test.mp4");

        store
            .record_assignment(
                &SourceTarget::Output("HDMI-A-1".into()),
                Some(media.clone()),
                RequestOrigin::User,
            )
            .unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored.outputs["HDMI-A-1"].path, Some(media),);
    }

    #[test]
    fn restoration_does_not_create_state_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        store
            .record_assignment(
                &SourceTarget::All,
                Some(PathBuf::from("/media/bg.mp4")),
                RequestOrigin::Restore,
            )
            .unwrap();

        assert!(!path.exists());

        assert_eq!(store.state(), &PersistentState::default(),);
    }

    #[test]
    fn restoration_does_not_overwrite_state() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        store
            .record_assignment(
                &SourceTarget::All,
                Some(PathBuf::from("/media/original.mp4")),
                RequestOrigin::User,
            )
            .unwrap();

        let original = store.state().clone();

        let original_bytes = std::fs::read(&path).unwrap();

        store
            .record_assignment(
                &SourceTarget::All,
                Some(PathBuf::from("/media/other.mp4")),
                RequestOrigin::Restore,
            )
            .unwrap();

        assert_eq!(store.state(), &original);

        assert_eq!(std::fs::read(&path).unwrap(), original_bytes,);
    }

    #[test]
    fn disconnected_output_assignment_is_preserved() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        store
            .record_assignment(
                &SourceTarget::Output("HDMI-A-1".into()),
                Some(PathBuf::from("/media/vertical.mp4")),
                RequestOrigin::User,
            )
            .unwrap();

        store
            .record_assignment(
                &SourceTarget::Output("DP-2".into()),
                Some(PathBuf::from("/media/bg.mp4")),
                RequestOrigin::User,
            )
            .unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert_eq!(restored.outputs.len(), 2);

        assert_eq!(
            restored.outputs["HDMI-A-1"].path.as_deref(),
            Some(Path::new("/media/vertical.mp4")),
        );
    }

    #[test]
    fn global_assignment_clears_saved_outputs() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.toml");

        let mut store = PersistentStore::load(path.clone()).unwrap();

        store
            .record_assignment(
                &SourceTarget::Output("HDMI-A-1".into()),
                Some(PathBuf::from("/media/test.mp4")),
                RequestOrigin::User,
            )
            .unwrap();

        store
            .record_assignment(
                &SourceTarget::All,
                Some(PathBuf::from("/media/bg.mp4")),
                RequestOrigin::User,
            )
            .unwrap();

        let restored = PersistentState::load(&path).unwrap();

        assert!(restored.outputs.is_empty());
    }
}
