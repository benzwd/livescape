use gpui::{Context, div, prelude::*, px};

use super::{app::LivescapeApp, import::ImportState, page::Page};
use gpui_component::{
    ActiveTheme, Disableable, IconName, StyledExt,
    button::{Button, ButtonVariants},
};

pub(crate) fn render(
    page: Page,
    import_state: ImportState,
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(80.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .px_6()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_2xl().font_semibold().child(page.title()))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(page.description()),
                ),
        )
        .when(matches!(page, Page::Gallery | Page::Personal), |this| {
            this.child(
                Button::new("import-wallpaper")
                    .primary()
                    .icon(IconName::Plus)
                    .label(import_state.label())
                    .disabled(import_state.is_busy())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_import_dialog(window, cx);
                    })),
            )
        })
}
