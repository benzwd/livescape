use gpui::{App, rgb};
use gpui_component::{Theme, ThemeMode};

pub(crate) fn init(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);

    let theme = Theme::global_mut(cx);

    theme.colors.background = rgb(0x18181b).into();
    theme.colors.foreground = rgb(0xf4f4f5).into();

    theme.colors.primary = rgb(0xea580c).into();
    theme.colors.primary_foreground = rgb(0xffffff).into();
    theme.colors.primary_hover = rgb(0xf97316).into();
    theme.colors.primary_active = rgb(0xc2410c).into();

    theme.colors.secondary = rgb(0x27272a).into();
    theme.colors.secondary_foreground = rgb(0xf4f4f5).into();

    theme.colors.muted = rgb(0x27272a).into();
    theme.colors.muted_foreground = rgb(0xa1a1aa).into();

    theme.colors.border = rgb(0x3f3f46).into();
}
