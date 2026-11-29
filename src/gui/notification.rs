use gpui::{App, Window};

use gpui_component::{WindowExt, notification::Notification};

pub(crate) fn success(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::success(message.into()), cx);
}

pub(crate) fn error(message: impl Into<String>, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::error(message.into()), cx);
}
