use std::{env, path::PathBuf};

use crate::AppResult;

const SOCKET_DIRECTORY: &str = "livescape";

const SOCKET_FILENAME: &str = "control.sock";

pub(crate) fn socket_path() -> AppResult<PathBuf> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;

    let runtime_dir = PathBuf::from(runtime_dir);

    if !runtime_dir.is_absolute() {
        return Err("XDG_RUNTIME_DIR must be an absolute path".into());
    }

    Ok(runtime_dir.join(SOCKET_DIRECTORY).join(SOCKET_FILENAME))
}
