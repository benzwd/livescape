use gpui::{App, PathPromptOptions};

use gpui::Task;
use std::path::PathBuf;

use crate::{
    library::{entry::LibraryEntry, import::import_wallpaper},
    paths::AppPaths,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportState {
    #[default]
    Idle,
    Selecting,
    Importing,
}

impl ImportState {
    pub(crate) fn is_busy(self) -> bool {
        self != Self::Idle
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Idle => "Import",
            Self::Selecting => "Selecting...",
            Self::Importing => "Importing...",
        }
    }
}

pub(crate) fn pick_file(cx: &App) -> impl Future<Output = Option<PathBuf>> + use<> {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });

    async move {
        match receiver.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next(),

            Ok(Ok(None)) => None,

            Ok(Err(error)) => {
                eprintln!("File picker failed: {error}");
                None
            }

            Err(error) => {
                eprintln!("File picker cancelled: {error}");
                None
            }
        }
    }
}

pub(crate) fn import_file(
    paths: AppPaths,
    path: PathBuf,
    cx: &App,
) -> Task<Result<LibraryEntry, String>> {
    cx.background_executor()
        .spawn(async move { import_wallpaper(&paths, &path).map_err(|error| error.to_string()) })
}
