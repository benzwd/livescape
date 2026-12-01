mod active_wallpapers;
mod app;
mod apply;
mod connection;
mod displays;
mod gallery;
mod header;
mod import;
mod ipc;
mod notification;
mod page;
mod sidebar;
mod target_selector;
mod theme;

use std::path::Path;

use gpui::{App, AppContext, Application, Bounds, WindowBounds, WindowOptions, px, size};

use gpui_component::Root;
use gpui_component_assets::Assets;

use app::LivescapeApp;

use crate::{AppResult, library::Library, paths::AppPaths};

pub(crate) fn run() -> AppResult<()> {
    let paths = AppPaths::discover()?;

    let builtin_root = if Path::new("assets/catalog.toml").is_file() {
        Path::new("assets")
    } else {
        Path::new("/usr/share/livescape")
    };

    let mut library = Library::load(&paths, builtin_root)?;

    library.prepare_thumbnails(&paths);

    println!("Loaded {} wallpapers", library.len());

    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);

            theme::init(cx);

            let bounds = Bounds::centered(None, size(px(1100.0), px(750.0)), cx);

            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| {
                    let view = cx.new(|cx| {
                        let mut app = LivescapeApp::new(library, paths);

                        app.start_daemon_monitor(window, cx);

                        app
                    });

                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .expect("Failed to open Livescape window");

            cx.activate(true);

            println!("GPUI compositor: {}", cx.compositor_name(),);
        });

    Ok(())
}
