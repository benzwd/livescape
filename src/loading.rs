use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum LoadingStatus {
    #[default]
    Idle,

    Pending {
        id: u64,
        path: PathBuf,
    },

    Loading {
        id: u64,
        path: PathBuf,
    },

    Completed {
        id: u64,
        path: PathBuf,
    },

    Failed {
        id: u64,
        path: PathBuf,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_status_is_idle() {
        assert!(matches!(LoadingStatus::default(), LoadingStatus::Idle,));
    }

    #[test]
    fn loading_status_serializes() {
        let status = LoadingStatus::Loading {
            id: 42,

            path: PathBuf::from("/tmp/test.mp4"),
        };

        let json = serde_json::to_value(status).unwrap();

        assert_eq!(json["state"], "loading");

        assert_eq!(json["id"], 42);

        assert_eq!(json["path"], "/tmp/test.mp4",);
    }

    #[test]
    fn failed_status_contains_error() {
        let status = LoadingStatus::Failed {
            id: 7,

            path: PathBuf::from("/tmp/broken.mp4"),

            message: "Invalid video".into(),
        };

        let json = serde_json::to_value(status).unwrap();

        assert_eq!(json["state"], "failed");

        assert_eq!(json["id"], 7);

        assert_eq!(json["message"], "Invalid video",);
    }
}
