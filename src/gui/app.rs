use crate::source_target::SourceTarget;

use gpui::{Context, Window, div, prelude::*};

use super::active_wallpapers::ActiveWallpapers;
use super::apply::{ApplyOutcome, evaluate_loading};
use super::connection::ConnectionState;
use super::gallery;
use super::import::ImportState;
use super::{header, page::Page, sidebar, target_selector};
use gpui_component::{ActiveTheme, Icon, StyledExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::apply::ApplyState;
use crate::library::Library;
use crate::paths::AppPaths;

pub(crate) struct LivescapeApp {
    active_page: Page,
    library: Library,
    selected_wallpaper: Option<PathBuf>,
    paths: AppPaths,
    import_state: ImportState,
    connection: ConnectionState,
    selected_target: SourceTarget,
    apply_state: ApplyState,
    active_wallpapers: ActiveWallpapers,
}

impl LivescapeApp {
    pub(crate) fn new(library: Library, paths: AppPaths) -> Self {
        Self {
            active_page: Page::default(),
            library,
            selected_wallpaper: None,
            paths,
            import_state: ImportState::Idle,
            connection: ConnectionState::Connecting,
            selected_target: SourceTarget::All,
            apply_state: ApplyState::Idle,
            active_wallpapers: ActiveWallpapers::default(),
        }
    }

    pub(crate) fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.active_page == page {
            return;
        }

        self.active_page = page;

        println!("Navigated to {:?}", page);

        cx.notify();
    }

    fn render_placeholder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                Icon::new(self.active_page.icon())
                    .size_8()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .text_lg()
                    .font_semibold()
                    .child(self.active_page.title()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Coming soon"),
            )
    }

    fn render_content(&self, cx: &mut Context<Self>) -> impl IntoElement {
        match self.active_page {
            Page::Gallery | Page::Personal => {
                gallery::render(
                    &self.library,
                    self.selected_wallpaper(),
                    self.active_page,
                    &self.active_wallpapers,
                    cx,
                )
                .into_any_element()
            }
            .into_any_element(),

            _ => self.render_placeholder(cx).into_any_element(),
        }
    }

    pub(crate) fn select_wallpaper(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.library.get(&path).is_none() {
            return;
        }

        if self.selected_wallpaper.as_ref() == Some(&path) {
            return;
        }

        println!("Selected wallpaper: {}", path.display());

        self.selected_wallpaper = Some(path);

        cx.notify();
    }

    pub(crate) fn selected_wallpaper(&self) -> Option<&Path> {
        self.selected_wallpaper.as_deref()
    }

    pub(crate) fn open_import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.import_state.is_busy() {
            return;
        }

        self.set_import_state(ImportState::Selecting, cx);

        let picker = super::import::pick_file(cx);
        let paths = self.paths.clone();

        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = picker.await else {
                let _ = this.update_in(cx, |this, _window, cx| {
                    this.set_import_state(ImportState::Idle, cx);
                });

                return;
            };

            if this
                .update_in(cx, |this, _window, cx| {
                    this.set_import_state(ImportState::Importing, cx);
                })
                .is_err()
            {
                return;
            }

            println!("Importing {}", path.display());

            let task = match cx.update(|_window, cx| super::import::import_file(paths, path, cx)) {
                Ok(task) => task,

                Err(error) => {
                    eprintln!("Failed to start import: {error}");

                    let _ = this.update_in(cx, |this, window, cx| {
                        this.set_import_state(ImportState::Idle, cx);

                        super::notification::error(error.to_string(), window, cx);
                    });

                    return;
                }
            };

            let result = task.await;

            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(entry) => {
                        let name = entry.name.clone();
                        let path = entry.path.clone();

                        println!("Imported wallpaper: {}", path.display(),);

                        let added = this.library.insert(entry);
                        this.selected_wallpaper = Some(path);
                        this.active_page = Page::Personal;

                        let message = if added {
                            format!("{name} was imported")
                        } else {
                            format!("{name} is already in your library")
                        };

                        super::notification::success(message, window, cx);
                    }

                    Err(error) => {
                        eprintln!("Import failed: {error}");

                        super::notification::error(error, window, cx);
                    }
                }

                this.set_import_state(ImportState::Idle, cx);
            });
        })
        .detach();
    }

    pub(crate) fn import_state(&self) -> ImportState {
        self.import_state
    }

    fn set_import_state(&mut self, state: ImportState, cx: &mut Context<Self>) {
        self.import_state = state;
        cx.notify();
    }

    pub(crate) fn start_daemon_monitor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();

        cx.spawn_in(window, async move |this, cx| {
            loop {
                let task = match cx.update(|_window, cx| super::ipc::status(cx)) {
                    Ok(task) => task,
                    Err(_) => break,
                };

                let result = task.await;

                let updated = this.update_in(cx, |this, window, cx| {
                    let was_connected = this.connection.is_connected();

                    this.connection = match result {
                        Ok(status) => {
                            if !was_connected {
                                println!("Connected to Livescape daemon");
                            }

                            ConnectionState::Connected(status)
                        }

                        Err(error) => {
                            if was_connected {
                                eprintln!("Daemon disconnected: {error}");
                            }

                            ConnectionState::Disconnected { error }
                        }
                    };

                    this.active_wallpapers =
                        ActiveWallpapers::from_status(this.connection.status());

                    this.validate_selected_target();

                    this.update_apply_state(window, cx);

                    cx.notify();

                    this.apply_state.is_busy()
                });

                let busy = match updated {
                    Ok(busy) => busy,
                    Err(_) => break,
                };

                let interval = if busy {
                    Duration::from_millis(200)
                } else {
                    Duration::from_secs(2)
                };

                executor.timer(interval).await;
            }
        })
        .detach();
    }

    pub(crate) fn connection(&self) -> &ConnectionState {
        &self.connection
    }

    pub(crate) fn selected_target(&self) -> &SourceTarget {
        &self.selected_target
    }

    pub(crate) fn select_target(&mut self, target: SourceTarget, cx: &mut Context<Self>) {
        if self.selected_target == target {
            return;
        }

        println!("Selected target: {target:?}");

        self.selected_target = target;

        cx.notify();
    }

    fn validate_selected_target(&mut self) {
        let SourceTarget::Output(name) = &self.selected_target else {
            return;
        };

        let Some(status) = self.connection.status() else {
            return;
        };

        let exists = status.outputs.iter().any(|output| &output.name == name);

        if !exists {
            println!("Selected display is no longer available");

            self.selected_target = SourceTarget::All;
        }
    }

    pub(crate) fn apply_state(&self) -> &ApplyState {
        &self.apply_state
    }

    pub(crate) fn can_apply_wallpaper(&self) -> bool {
        !self.apply_state.is_busy()
            && self.selected_wallpaper.is_some()
            && self
                .connection
                .status()
                .is_some_and(|status| status.running && !status.outputs.is_empty())
    }

    pub(crate) fn apply_wallpaper(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_apply_wallpaper() {
            return;
        }

        let Some(path) = self.selected_wallpaper.clone() else {
            return;
        };

        let target = self.selected_target.clone();

        self.apply_state = ApplyState::Sending;

        cx.notify();

        let task = super::ipc::set_wallpaper(path, target.clone(), cx);

        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;

            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(request_id) => {
                        println!("Wallpaper request accepted: {request_id}");

                        this.apply_state = ApplyState::Waiting { request_id, target };
                    }

                    Err(error) => {
                        this.apply_state = ApplyState::Idle;

                        super::notification::error(error, window, cx);
                    }
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn evaluate_apply(&self) -> ApplyOutcome {
        let ApplyState::Waiting { request_id, target } = &self.apply_state else {
            return ApplyOutcome::Waiting;
        };

        let Some(status) = self.connection.status() else {
            return ApplyOutcome::Failed("Connection to daemon lost".to_string());
        };

        let loading = match target {
            SourceTarget::All => &status.loading,

            SourceTarget::Output(name) => {
                let Some(output) = status.outputs.iter().find(|output| &output.name == name) else {
                    return ApplyOutcome::Failed(format!("Display {name} is unavailable"));
                };

                &output.loading
            }
        };

        evaluate_loading(*request_id, loading)
    }

    fn update_apply_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.apply_state, ApplyState::Waiting { .. }) {
            return;
        }

        match self.evaluate_apply() {
            ApplyOutcome::Waiting => {}

            ApplyOutcome::Completed => {
                self.apply_state = ApplyState::Idle;

                super::notification::success("Wallpaper applied successfully", window, cx);
            }

            ApplyOutcome::Failed(error) => {
                self.apply_state = ApplyState::Idle;

                super::notification::error(error, window, cx);
            }

            ApplyOutcome::Superseded => {
                self.apply_state = ApplyState::Idle;

                super::notification::error(
                    "Wallpaper request replaced by a newer request",
                    window,
                    cx,
                );
            }
        }
    }
}

impl Render for LivescapeApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(sidebar::render(self.active_page, self.connection(), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(header::render(self.active_page, self.import_state(), cx))
                    .child(self.render_content(cx))
                    .when(
                        matches!(self.active_page, Page::Gallery | Page::Personal),
                        |this| {
                            this.child(target_selector::render(
                                self.connection(),
                                self.selected_target(),
                                self.can_apply_wallpaper(),
                                self.apply_state(),
                                cx,
                            ))
                        },
                    ),
            )
    }
}
