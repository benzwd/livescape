use std::path::PathBuf;

use crate::source_target::SourceTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RequestOrigin {
    User,
    Restore,
}

pub(crate) struct WallpaperRequest {
    pub(crate) id: u64,
    pub(crate) path: PathBuf,
    pub(crate) target: SourceTarget,
    pub(crate) origin: RequestOrigin,
}
