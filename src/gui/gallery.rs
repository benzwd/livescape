use std::path::Path;

use gpui::{Context, Div, SharedString, div, img, prelude::*, px};

use gpui_component::{ActiveTheme, StyledExt};

use crate::library::{Library, entry::LibraryEntry, origin::WallpaperOrigin};

use super::active_wallpapers::ActiveWallpapers;
use super::{app::LivescapeApp, page::Page};
use gpui::rgb;

fn render_card(
    entry: &LibraryEntry,
    selected: bool,
    active_outputs: &[String],
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement + use<> {
    let is_active = !active_outputs.is_empty();

    let active_label = format!("Active on {}", active_outputs.join(", "),);

    let path = entry.path.clone();

    let media_type = if entry.is_video() { "Video" } else { "Image" };

    let origin = match entry.origin {
        WallpaperOrigin::Builtin => "Built-in",
        WallpaperOrigin::Personal => "Personal",
    };

    let border_color = if selected {
        cx.theme().primary
    } else {
        cx.theme().border
    };

    div()
        .id(SharedString::from(format!(
            "wallpaper:{}",
            entry.path.display()
        )))
        .w(px(240.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .rounded_lg()
        .overflow_hidden()
        .border_2()
        .border_color(border_color)
        .bg(cx.theme().secondary)
        .cursor_pointer()
        .hover(|style| style.border_color(cx.theme().primary))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_wallpaper(path.clone(), cx);
        }))
        .child(render_thumbnail(entry, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .p_3()
                .gap_1()
                .child(div().font_semibold().child(entry.name.clone()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(media_type)
                        .child(origin),
                )
                .when(is_active, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x4ade80))
                            .child(active_label),
                    )
                }),
        )
}

fn render_thumbnail(entry: &LibraryEntry, cx: &mut Context<LivescapeApp>) -> Div {
    let container = div()
        .w_full()
        .h(px(135.0))
        .overflow_hidden()
        .bg(cx.theme().muted);

    match &entry.thumbnail {
        Some(path) => container.child(img(path.clone()).size_full()),

        None => container
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child("No preview"),
    }
}

pub(crate) fn render(
    library: &Library,
    selected: Option<&Path>,
    page: Page,
    active_wallpapers: &ActiveWallpapers,
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement + use<> {
    let entries: Vec<_> = library
        .entries()
        .iter()
        .filter(|entry| page != Page::Personal || entry.origin == WallpaperOrigin::Personal)
        .collect();

    let count = entries.len();

    div()
        .id("wallpaper-gallery")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{count} wallpapers")),
        )
        .when(count == 0, |this| {
            this.child(
                div()
                    .py_12()
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child("No wallpapers available"),
            )
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .children(entries.into_iter().map(|entry| {
                    let is_selected = selected == Some(entry.path.as_path());

                    let active_outputs = active_wallpapers.outputs_for(&entry.path);

                    render_card(entry, is_selected, active_outputs, cx)
                })),
        )
}
