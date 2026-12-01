use gpui::{Context, div, prelude::*, px};

use super::connection::ConnectionState;
use gpui::rgb;
use gpui_component::{
    ActiveTheme, Icon, StyledExt,
    button::{Button, ButtonVariants},
};

use super::{app::LivescapeApp, assets, page::Page};

pub(crate) fn render(
    active_page: Page,
    connection: &ConnectionState,
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement {
    div()
        .w(px(220.0))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .p_3()
        .gap_2()
        .bg(cx.theme().secondary)
        .border_r_1()
        .border_color(cx.theme().border)
        .child(render_brand(cx))
        .child(render_section(
            "LIBRARY",
            &[Page::Gallery, Page::Personal, Page::Discover],
            active_page,
            cx,
        ))
        .child(render_section(
            "SYSTEM",
            &[Page::Outputs, Page::Settings],
            active_page,
            cx,
        ))
        .child(div().flex_1())
        .child(render_footer(connection, cx))
}

fn render_brand(cx: &mut Context<LivescapeApp>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_2()
        .py_4()
        .child(
            div()
                .size(px(36.0))
                .rounded_lg()
                .bg(cx.theme().primary)
                .text_color(cx.theme().primary_foreground)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::empty()
                        .path(assets::LOGO)
                        .size(px(20.0))
                        .text_color(cx.theme().primary_foreground),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().font_semibold().child("Livescape"))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                ),
        )
}

fn render_section(
    title: &'static str,
    pages: &[Page],
    active_page: Page,
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .mt_3()
        .child(
            div()
                .px_2()
                .py_1()
                .text_xs()
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .children(
            pages
                .iter()
                .copied()
                .map(|page| render_item(page, active_page, cx)),
        )
}

fn render_item(page: Page, active_page: Page, cx: &mut Context<LivescapeApp>) -> Button {
    let button = Button::new(page.title())
        .w_full()
        .justify_start()
        .icon(page.icon())
        .label(page.title())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.navigate(page, cx);
        }));

    if active_page == page {
        button.primary()
    } else {
        button.ghost()
    }
}

fn render_footer(connection: &ConnectionState, cx: &mut Context<LivescapeApp>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_3()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .size(px(8.0))
                .rounded_full()
                .bg(cx.theme().muted_foreground),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(render_connection(connection)),
        )
}

fn render_connection(connection: &ConnectionState) -> impl IntoElement + use<> {
    let color = match connection {
        ConnectionState::Connecting => rgb(0xfbbf24),
        ConnectionState::Connected(_) => rgb(0x4ade80),
        ConnectionState::Disconnected { .. } => rgb(0xf87171),
    };

    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_2()
        .child(div().size(px(8.0)).rounded_full().bg(color))
        .child(div().text_xs().text_color(color).child(connection.label()))
}
