use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{AppResult, source::WallpaperSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SourceId(u64);

impl SourceId {
    pub(crate) fn as_u64(self) -> u64 {
        self.0
    }
}

pub(crate) struct ManagedSource {
    pub(crate) source: WallpaperSource,

    path: Option<PathBuf>,

    started_at: Instant,
}

impl ManagedSource {
    pub(crate) fn new(source: WallpaperSource, path: Option<PathBuf>, now: Instant) -> Self {
        Self {
            source,
            path,
            started_at: now,
        }
    }

    pub(crate) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub(crate) fn elapsed(&self, now: Instant) -> f64 {
        now.saturating_duration_since(self.started_at).as_secs_f64()
    }

    pub(crate) fn reset_clock(&mut self, now: Instant) {
        self.started_at = now;
    }

    pub(crate) fn update(&self, now: Instant) -> AppResult<bool> {
        self.source.update(self.elapsed(now))
    }

    pub(crate) fn next_timeout(&self, now: Instant) -> Option<Duration> {
        self.source.next_timeout(self.elapsed(now))
    }
}

#[derive(Default)]
pub(crate) struct SourceManager {
    sources: HashMap<SourceId, ManagedSource>,

    next_id: u64,
}

impl SourceManager {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn insert(
        &mut self,
        source: WallpaperSource,
        path: Option<PathBuf>,
        now: Instant,
    ) -> SourceId {
        let id = SourceId(self.next_id);

        self.next_id = self.next_id.checked_add(1).expect("SourceId overflow");

        let source = ManagedSource::new(source, path, now);

        self.sources.insert(id, source);

        id
    }

    pub(crate) fn get(&self, id: SourceId) -> Option<&ManagedSource> {
        self.sources.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: SourceId) -> Option<&mut ManagedSource> {
        self.sources.get_mut(&id)
    }

    #[cfg(test)]
    pub(crate) fn remove(&mut self, id: SourceId) -> Option<ManagedSource> {
        self.sources.remove(&id)
    }

    pub(crate) fn contains(&self, id: SourceId) -> bool {
        self.sources.contains_key(&id)
    }

    pub(crate) fn len(&self) -> usize {
        self.sources.len()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub(crate) fn update_all(&self, now: Instant) -> AppResult<Vec<SourceId>> {
        let mut changed = Vec::new();

        for (&id, source) in &self.sources {
            if source.update(now)? {
                changed.push(id);
            }
        }

        Ok(changed)
    }

    pub(crate) fn next_timeout(&self, now: Instant) -> Option<Duration> {
        self.sources
            .values()
            .filter_map(|source| source.next_timeout(now))
            .min()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (SourceId, &ManagedSource)> {
        self.sources.iter().map(|(&id, source)| (id, source))
    }

    pub(crate) fn next_id(&self) -> SourceId {
        SourceId(self.next_id)
    }

    pub(crate) fn retain_sources(&mut self, retained: &HashSet<SourceId>) {
        self.sources.retain(|id, _| retained.contains(id));
    }

    pub(crate) fn find_by_path(&self, path: &Path) -> Option<SourceId> {
        self.sources
            .iter()
            .filter(|(_, source)| source.path() == Some(path) && source.source.is_reusable())
            .map(|(&id, _)| id)
            .min_by_key(|id| id.as_u64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_starts_empty() {
        let manager = SourceManager::new();

        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
    }

    #[test]
    fn insert_and_get_source() {
        let mut manager = SourceManager::new();

        let id = manager.insert(WallpaperSource::Gradient, None, Instant::now());

        assert!(manager.contains(id));
        assert!(manager.get(id).is_some());
        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn source_ids_are_unique() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        let second = manager.insert(WallpaperSource::Gradient, None, now);

        assert_ne!(first, second);
    }

    #[test]
    fn removed_ids_are_not_reused() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        assert!(manager.remove(first).is_some());
        assert!(!manager.contains(first));

        let second = manager.insert(WallpaperSource::Gradient, None, now);

        assert_ne!(first, second);
        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn sources_have_independent_clocks() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        let second = manager.insert(
            WallpaperSource::Gradient,
            None,
            now + Duration::from_secs(2),
        );

        let later = now + Duration::from_secs(5);

        assert_eq!(manager.get(first).unwrap().elapsed(later), 5.0,);

        assert_eq!(manager.get(second).unwrap().elapsed(later), 3.0,);
    }

    #[test]
    fn source_clock_saturates() {
        let now = Instant::now();

        let source = ManagedSource::new(
            WallpaperSource::Gradient,
            None,
            now + Duration::from_secs(1),
        );

        assert_eq!(source.elapsed(now), 0.0);
    }

    #[test]
    fn source_preserves_path() {
        let source = ManagedSource::new(
            WallpaperSource::Gradient,
            Some(PathBuf::from("/tmp/test.mp4")),
            Instant::now(),
        );

        assert_eq!(source.path(), Some(Path::new("/tmp/test.mp4")),);
    }

    #[test]
    fn empty_manager_has_no_timeout() {
        let manager = SourceManager::new();

        assert_eq!(manager.next_timeout(Instant::now()), None,);
    }

    #[test]
    fn gradient_has_no_source_timeout() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        manager.insert(WallpaperSource::Gradient, None, now);

        assert_eq!(manager.next_timeout(now), None,);
    }

    #[test]
    fn gradient_update_returns_no_changes() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        manager.insert(WallpaperSource::Gradient, None, now);

        assert!(manager.update_all(now).unwrap().is_empty());
    }

    #[test]
    fn next_id_matches_inserted_id() {
        let mut manager = SourceManager::new();

        let expected = manager.next_id();

        let actual = manager.insert(WallpaperSource::Gradient, None, Instant::now());

        assert_eq!(expected, actual);

        assert_ne!(manager.next_id(), actual);
    }

    #[test]
    fn iterator_returns_all_sources() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        let second = manager.insert(WallpaperSource::Gradient, None, now);

        let ids: Vec<SourceId> = manager.iter().map(|(id, _)| id).collect();

        assert_eq!(ids.len(), 2);

        assert!(ids.contains(&first));
        assert!(ids.contains(&second));
    }

    #[test]
    fn retain_preserves_used_source() {
        let mut manager = SourceManager::new();

        let id = manager.insert(WallpaperSource::Gradient, None, Instant::now());

        let retained = HashSet::from([id]);

        manager.retain_sources(&retained);

        assert!(manager.contains(id));

        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn retain_removes_unused_source() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let used = manager.insert(WallpaperSource::Gradient, None, now);

        let unused = manager.insert(WallpaperSource::Gradient, None, now);

        let retained = HashSet::from([used]);

        manager.retain_sources(&retained);

        assert!(manager.contains(used));

        assert!(!manager.contains(unused));

        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn retain_preserves_multiple_sources() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        let second = manager.insert(WallpaperSource::Gradient, None, now);

        let retained = HashSet::from([first, second]);

        manager.retain_sources(&retained);

        assert_eq!(manager.len(), 2);
    }

    #[test]
    fn retain_empty_removes_all_sources() {
        let mut manager = SourceManager::new();

        manager.insert(WallpaperSource::Gradient, None, Instant::now());

        manager.retain_sources(&HashSet::new());

        assert!(manager.is_empty());
    }

    #[test]
    fn retain_does_not_reuse_source_ids() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(WallpaperSource::Gradient, None, now);

        manager.retain_sources(&HashSet::new());

        let second = manager.insert(WallpaperSource::Gradient, None, now);

        assert_ne!(first, second);
    }

    #[test]
    fn sources_preserve_independent_paths() {
        let mut manager = SourceManager::new();

        let now = Instant::now();

        let first = manager.insert(
            WallpaperSource::Gradient,
            Some(PathBuf::from("first.mp4")),
            now,
        );

        let second = manager.insert(
            WallpaperSource::Gradient,
            Some(PathBuf::from("second.mp4")),
            now,
        );

        assert_eq!(
            manager.get(first).unwrap().path(),
            Some(Path::new("first.mp4")),
        );

        assert_eq!(
            manager.get(second).unwrap().path(),
            Some(Path::new("second.mp4")),
        );
    }

    #[test]
    fn find_existing_source_by_path() {
        let mut manager = SourceManager::new();

        let path = PathBuf::from("/tmp/bg.mp4");

        let id = manager.insert(
            WallpaperSource::Gradient,
            Some(path.clone()),
            Instant::now(),
        );

        assert_eq!(manager.find_by_path(&path), Some(id),);
    }

    #[test]
    fn find_unknown_path_returns_none() {
        let manager = SourceManager::new();

        assert_eq!(manager.find_by_path(Path::new("/tmp/unknown.mp4"),), None,);
    }

    #[test]
    fn find_by_path_ignores_pathless_sources() {
        let mut manager = SourceManager::new();

        manager.insert(WallpaperSource::Gradient, None, Instant::now());

        assert_eq!(manager.find_by_path(Path::new("/tmp/bg.mp4"),), None,);
    }

    #[test]
    fn find_by_path_selects_oldest_source() {
        let mut manager = SourceManager::new();

        let path = PathBuf::from("/tmp/bg.mp4");

        let first = manager.insert(
            WallpaperSource::Gradient,
            Some(path.clone()),
            Instant::now(),
        );

        manager.insert(
            WallpaperSource::Gradient,
            Some(path.clone()),
            Instant::now(),
        );

        assert_eq!(manager.find_by_path(&path), Some(first),);
    }

    #[test]
    fn removed_source_is_not_reusable() {
        let mut manager = SourceManager::new();

        let path = PathBuf::from("/tmp/bg.mp4");

        let id = manager.insert(
            WallpaperSource::Gradient,
            Some(path.clone()),
            Instant::now(),
        );

        manager.remove(id);

        assert_eq!(manager.find_by_path(&path), None,);
    }

    #[test]
    fn find_by_path_distinguishes_sources() {
        let mut manager = SourceManager::new();

        let first_path = PathBuf::from("/tmp/bg.mp4");
        let second_path = PathBuf::from("/tmp/test.mp4");

        let first = manager.insert(
            WallpaperSource::Gradient,
            Some(first_path.clone()),
            Instant::now(),
        );

        let second = manager.insert(
            WallpaperSource::Gradient,
            Some(second_path.clone()),
            Instant::now(),
        );

        assert_eq!(manager.find_by_path(&first_path), Some(first),);

        assert_eq!(manager.find_by_path(&second_path), Some(second),);
    }
}
