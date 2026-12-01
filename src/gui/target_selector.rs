use gpui::{Context, div, prelude::*};

use gpui_component::{
    ActiveTheme, Disableable, StyledExt,
    button::{Button, ButtonVariants},
};

use super::{app::LivescapeApp, apply::ApplyState, connection::ConnectionState};
use crate::source_target::SourceTarget;

fn render_target(
    label: String,
    target: SourceTarget,
    selected: bool,
    cx: &mut Context<LivescapeApp>,
) -> Button {
    let button = Button::new(gpui::SharedString::from(format!("target:{target:?}")))
        .label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_target(target.clone(), cx);
        }));

    if selected {
        button.primary()
    } else {
        button.ghost()
    }
}

pub(crate) fn render(
    connection: &ConnectionState,
    selected_target: &SourceTarget,
    can_apply: bool,
    apply_state: &ApplyState,
    cx: &mut Context<LivescapeApp>,
) -> impl IntoElement + use<> {
    let mut targets = div().flex().items_center().flex_wrap().gap_2();

    if let Some(status) = connection.status() {
        targets = targets.child(render_target(
            "All displays".to_string(),
            SourceTarget::All,
            selected_target == &SourceTarget::All,
            cx,
        ));

        for output in &status.outputs {
            let target = SourceTarget::Output(output.name.clone());

            let label = format!("{} ({}x{})", output.name, output.width, output.height,);

            let selected = selected_target == &target;

            targets = targets.child(render_target(label, target, selected, cx));
        }
    } else {
        targets = targets.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Daemon unavailable"),
        );
    }

    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .border_t_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .child(div().text_sm().font_semibold().child("Apply to"))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(targets)
                .child(
                    Button::new("apply-wallpaper")
                        .primary()
                        .label(apply_state.label())
                        .disabled(!can_apply)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.apply_wallpaper(window, cx);
                        })),
                ),
        )
}
