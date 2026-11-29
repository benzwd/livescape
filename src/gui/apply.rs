use crate::loading::LoadingStatus;
use crate::source_target::SourceTarget;

#[derive(Debug, Default)]
pub(crate) enum ApplyState {
    #[default]
    Idle,

    Sending,

    Waiting {
        request_id: u64,
        target: SourceTarget,
    },
}

impl ApplyState {
    pub(crate) fn is_busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Idle => "Apply wallpaper",
            Self::Sending => "Sending...",
            Self::Waiting { .. } => "Loading wallpaper...",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ApplyOutcome {
    Waiting,
    Completed,
    Failed(String),
    Superseded,
}

pub(crate) fn evaluate_loading(request_id: u64, loading: &LoadingStatus) -> ApplyOutcome {
    match loading {
        LoadingStatus::Idle => ApplyOutcome::Waiting,

        LoadingStatus::Pending { id, .. } | LoadingStatus::Loading { id, .. }
            if *id == request_id =>
        {
            ApplyOutcome::Waiting
        }

        LoadingStatus::Completed { id, .. } if *id == request_id => ApplyOutcome::Completed,

        LoadingStatus::Failed { id, message, .. } if *id == request_id => {
            ApplyOutcome::Failed(message.clone())
        }

        LoadingStatus::Pending { id, .. }
        | LoadingStatus::Loading { id, .. }
        | LoadingStatus::Completed { id, .. }
        | LoadingStatus::Failed { id, .. }
            if *id > request_id =>
        {
            ApplyOutcome::Superseded
        }

        _ => ApplyOutcome::Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn matching_request_is_completed() {
        let loading = LoadingStatus::Completed {
            id: 42,
            path: PathBuf::from("/tmp/wallpaper.mp4"),
        };

        assert_eq!(evaluate_loading(42, &loading), ApplyOutcome::Completed,);
    }

    #[test]
    fn older_status_is_ignored() {
        let loading = LoadingStatus::Completed {
            id: 41,
            path: PathBuf::from("/tmp/wallpaper.mp4"),
        };

        assert_eq!(evaluate_loading(42, &loading), ApplyOutcome::Waiting,);
    }

    #[test]
    fn newer_request_supersedes_previous_one() {
        let loading = LoadingStatus::Pending {
            id: 43,
            path: PathBuf::from("/tmp/wallpaper.mp4"),
        };

        assert_eq!(evaluate_loading(42, &loading), ApplyOutcome::Superseded,);
    }

    #[test]
    fn matching_failure_is_reported() {
        let loading = LoadingStatus::Failed {
            id: 42,
            path: PathBuf::from("/tmp/wallpaper.mp4"),
            message: "Invalid media".to_string(),
        };

        assert_eq!(
            evaluate_loading(42, &loading),
            ApplyOutcome::Failed("Invalid media".to_string(),),
        );
    }
}
