use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) struct WallpaperRequest {
    pub(crate) id: u64,

    pub(crate) path: PathBuf,
}
