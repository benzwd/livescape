use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};

use crate::{
    source_target::SourceTarget,
    wallpaper_request::{RequestOrigin, WallpaperRequest},
};

#[derive(Default)]
pub(crate) struct RequestQueue {
    next_id: u64,

    pending: VecDeque<WallpaperRequest>,

    latest_global: Option<u64>,

    latest_by_output: HashMap<String, u64>,
}

impl RequestQueue {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push_with_origin(
        &mut self,
        path: PathBuf,
        target: SourceTarget,
        origin: RequestOrigin,
    ) -> u64 {
        self.next_id = self.next_id.checked_add(1).expect("Request ID overflow");

        let id = self.next_id;

        match &target {
            SourceTarget::All => {
                self.latest_global = Some(id);

                self.latest_by_output.clear();
                self.pending.clear();
            }

            SourceTarget::Output(name) => {
                self.latest_by_output.insert(name.clone(), id);

                self.pending.retain(|request| request.target != target);
            }
        }

        self.pending.push_back(WallpaperRequest {
            id,
            path,
            target,
            origin,
        });

        id
    }

    pub(crate) fn push(&mut self, path: PathBuf, target: SourceTarget) -> u64 {
        self.push_with_origin(path, target, RequestOrigin::User)
    }

    pub(crate) fn pop(&mut self) -> Option<WallpaperRequest> {
        self.pending.pop_front()
    }

    pub(crate) fn is_latest(&self, id: u64, target: &SourceTarget) -> bool {
        match target {
            SourceTarget::All => self.latest_global == Some(id),

            SourceTarget::Output(name) => {
                let latest = self.latest_by_output.get(name).copied();

                let superseded_by_global =
                    self.latest_global.is_some_and(|global_id| global_id > id);

                latest == Some(id) && !superseded_by_global
            }
        }
    }

    pub(crate) fn latest_id(&self) -> u64 {
        self.next_id
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> PathBuf {
        PathBuf::from("/tmp/test.mp4")
    }

    fn output(name: &str) -> SourceTarget {
        SourceTarget::Output(name.into())
    }

    #[test]
    fn empty_queue_returns_none() {
        let mut queue = RequestQueue::new();

        assert!(queue.pop().is_none());
    }

    #[test]
    fn request_ids_are_unique() {
        let mut queue = RequestQueue::new();

        let first = queue.push(path(), SourceTarget::All);

        let second = queue.push(path(), SourceTarget::All);

        assert!(second > first);
    }

    #[test]
    fn different_outputs_are_preserved() {
        let mut queue = RequestQueue::new();

        let first = queue.push(path(), output("DP-2"));

        let second = queue.push(path(), output("HDMI-A-1"));

        assert_eq!(queue.pop().unwrap().id, first);
        assert_eq!(queue.pop().unwrap().id, second);
        assert!(queue.pop().is_none());
    }

    #[test]
    fn same_output_replaces_pending_request() {
        let mut queue = RequestQueue::new();

        let target = output("DP-2");

        queue.push(path(), target.clone());

        let second = queue.push(path(), target);

        assert_eq!(queue.pop().unwrap().id, second);
        assert!(queue.pop().is_none());
    }

    #[test]
    fn global_request_clears_pending_requests() {
        let mut queue = RequestQueue::new();

        queue.push(path(), output("DP-2"));
        queue.push(path(), output("HDMI-A-1"));

        let global = queue.push(path(), SourceTarget::All);

        assert_eq!(queue.pop().unwrap().id, global);
        assert!(queue.pop().is_none());
    }

    #[test]
    fn targeted_request_preserves_global_request() {
        let mut queue = RequestQueue::new();

        let global = queue.push(path(), SourceTarget::All);

        let targeted = queue.push(path(), output("DP-2"));

        assert_eq!(queue.pop().unwrap().id, global);
        assert_eq!(queue.pop().unwrap().id, targeted);
    }

    #[test]
    fn newer_request_invalidates_inflight_same_output() {
        let mut queue = RequestQueue::new();

        let target = output("DP-2");

        let first = queue.push(path(), target.clone());

        queue.pop().unwrap();

        let second = queue.push(path(), target.clone());

        assert!(!queue.is_latest(first, &target));
        assert!(queue.is_latest(second, &target));
    }

    #[test]
    fn different_output_preserves_inflight_request() {
        let mut queue = RequestQueue::new();

        let first_target = output("DP-2");
        let second_target = output("HDMI-A-1");

        let first = queue.push(path(), first_target.clone());

        queue.pop().unwrap();

        let second = queue.push(path(), second_target.clone());

        assert!(queue.is_latest(first, &first_target));
        assert!(queue.is_latest(second, &second_target));
    }

    #[test]
    fn global_request_invalidates_inflight_output() {
        let mut queue = RequestQueue::new();

        let target = output("DP-2");

        let first = queue.push(path(), target.clone());

        queue.pop().unwrap();

        let global = queue.push(path(), SourceTarget::All);

        assert!(!queue.is_latest(first, &target));

        assert!(queue.is_latest(global, &SourceTarget::All,));
    }

    #[test]
    fn targeted_request_preserves_inflight_global() {
        let mut queue = RequestQueue::new();

        let global = queue.push(path(), SourceTarget::All);

        queue.pop().unwrap();

        queue.push(path(), output("DP-2"));

        assert!(queue.is_latest(global, &SourceTarget::All,));
    }

    #[test]
    fn newer_global_invalidates_older_global() {
        let mut queue = RequestQueue::new();

        let first = queue.push(path(), SourceTarget::All);

        queue.pop().unwrap();

        let second = queue.push(path(), SourceTarget::All);

        assert!(!queue.is_latest(first, &SourceTarget::All,));

        assert!(queue.is_latest(second, &SourceTarget::All,));
    }

    #[test]
    fn default_request_origin_is_user() {
        let mut queue = RequestQueue::new();

        queue.push(PathBuf::from("/media/bg.mp4"), SourceTarget::All);

        let request = queue.pop().unwrap();

        assert_eq!(request.origin, RequestOrigin::User,);
    }

    #[test]
    fn restoration_origin_is_preserved() {
        let mut queue = RequestQueue::new();

        queue.push_with_origin(
            PathBuf::from("/media/bg.mp4"),
            SourceTarget::Output("DP-2".into()),
            RequestOrigin::Restore,
        );

        let request = queue.pop().unwrap();

        assert_eq!(request.origin, RequestOrigin::Restore,);
    }

    #[test]
    fn user_request_replaces_pending_restoration() {
        let mut queue = RequestQueue::new();

        let target = SourceTarget::Output("DP-2".into());

        queue.push_with_origin(
            PathBuf::from("/media/old.mp4"),
            target.clone(),
            RequestOrigin::Restore,
        );

        let id = queue.push(PathBuf::from("/media/new.mp4"), target);

        let request = queue.pop().unwrap();

        assert_eq!(request.id, id);

        assert_eq!(request.origin, RequestOrigin::User,);

        assert!(queue.pop().is_none());
    }
}
