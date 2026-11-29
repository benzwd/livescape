use std::path::PathBuf;

use crate::source_target::SourceTarget;

#[derive(Debug, Clone)]
pub(crate) struct WallpaperRequest {
    pub(crate) id: u64,

    pub(crate) path: PathBuf,

    pub(crate) target: SourceTarget,
}
