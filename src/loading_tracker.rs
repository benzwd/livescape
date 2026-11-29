use std::collections::HashMap;

use crate::{loading::LoadingStatus, source_target::SourceTarget};

#[derive(Default)]
pub(crate) struct LoadingTracker {
    global: LoadingStatus,

    outputs: HashMap<String, LoadingStatus>,
}

impl LoadingTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register(&mut self, target: &SourceTarget, status: LoadingStatus) {
        match target {
            SourceTarget::All => {
                self.global = status;

                self.outputs.clear();
            }

            SourceTarget::Output(name) => {
                self.outputs.insert(name.clone(), status);
            }
        }
    }

    pub(crate) fn for_output(&self, name: &str) -> &LoadingStatus {
        self.outputs.get(name).unwrap_or(&self.global)
    }

    pub(crate) fn update(&mut self, target: &SourceTarget, status: LoadingStatus) {
        match target {
            SourceTarget::All => {
                self.global = status;
            }

            SourceTarget::Output(name) => {
                self.outputs.insert(name.clone(), status);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pending(id: u64) -> LoadingStatus {
        LoadingStatus::Pending {
            id,
            path: PathBuf::from("/tmp/test.mp4"),
        }
    }

    fn completed(id: u64) -> LoadingStatus {
        LoadingStatus::Completed {
            id,
            path: PathBuf::from("/tmp/test.mp4"),
        }
    }

    fn output(name: &str) -> SourceTarget {
        SourceTarget::Output(name.into())
    }

    #[test]
    fn default_status_is_idle() {
        let tracker = LoadingTracker::new();

        assert!(matches!(tracker.for_output("DP-2"), LoadingStatus::Idle));
    }

    #[test]
    fn global_status_applies_to_all_outputs() {
        let mut tracker = LoadingTracker::new();

        tracker.register(&SourceTarget::All, pending(1));

        assert!(matches!(
            tracker.for_output("DP-2"),
            LoadingStatus::Pending { id: 1, .. }
        ));

        assert!(matches!(
            tracker.for_output("HDMI-A-1"),
            LoadingStatus::Pending { id: 1, .. }
        ));
    }

    #[test]
    fn targeted_status_is_independent() {
        let mut tracker = LoadingTracker::new();

        tracker.register(&output("DP-2"), pending(1));

        tracker.register(&output("HDMI-A-1"), pending(2));

        assert!(matches!(
            tracker.for_output("DP-2"),
            LoadingStatus::Pending { id: 1, .. }
        ));

        assert!(matches!(
            tracker.for_output("HDMI-A-1"),
            LoadingStatus::Pending { id: 2, .. }
        ));
    }

    #[test]
    fn new_global_request_clears_overrides() {
        let mut tracker = LoadingTracker::new();

        tracker.register(&output("DP-2"), pending(1));

        tracker.register(&SourceTarget::All, pending(2));

        assert!(matches!(
            tracker.for_output("DP-2"),
            LoadingStatus::Pending { id: 2, .. }
        ));
    }

    #[test]
    fn global_completion_preserves_newer_override() {
        let mut tracker = LoadingTracker::new();

        tracker.register(&SourceTarget::All, pending(1));

        tracker.register(&output("DP-2"), pending(2));

        tracker.update(&SourceTarget::All, completed(1));

        assert!(matches!(
            tracker.for_output("DP-2"),
            LoadingStatus::Pending { id: 2, .. }
        ));

        assert!(matches!(
            tracker.for_output("HDMI-A-1"),
            LoadingStatus::Completed { id: 1, .. }
        ));
    }

    #[test]
    fn targeted_completion_preserves_other_output() {
        let mut tracker = LoadingTracker::new();

        tracker.register(&output("DP-2"), pending(1));

        tracker.register(&output("HDMI-A-1"), pending(2));

        tracker.update(&output("DP-2"), completed(1));

        assert!(matches!(
            tracker.for_output("DP-2"),
            LoadingStatus::Completed { id: 1, .. }
        ));

        assert!(matches!(
            tracker.for_output("HDMI-A-1"),
            LoadingStatus::Pending { id: 2, .. }
        ));
    }
}
