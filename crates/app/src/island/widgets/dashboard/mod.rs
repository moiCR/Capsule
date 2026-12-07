pub(crate) mod details;
pub(crate) mod header;
pub(crate) mod home;
pub(crate) mod media;
mod notifications;

use crate::island::module::dashboard::DashboardModule;
use gpui::{
    AnyElement, Context, IntoElement, MotionDurationExt, Pixels, Size, div, ease_in_out, millis,
    prelude::*, px, size, svg,
};
use ui::theme::Theme;

pub const WIDTH: f32 = 560.0;
pub const PADDING: f32 = 12.0;
pub const GAP: f32 = 8.0;
pub const HEADER: f32 = 44.0;
pub const LEFT: f32 = 268.0;
pub const RIGHT: f32 = WIDTH - PADDING * 2.0 - LEFT - GAP;
pub const CONTROLS: f32 = 58.0;
pub const CONTENT: f32 = CONTROLS * 3.0 + GAP * 2.0;
pub const MEDIA_HEIGHT: f32 = CONTENT;
pub const SLIDER: f32 = 64.0;
pub const NOTIFICATIONS_EMPTY: f32 = 52.0;
pub const NOTIFICATIONS_FULL: f32 = 156.0;
pub const FOOTER: f32 = 38.0;
pub const BOTTOM_PADDING: f32 = 12.0;

pub fn module_size(has_tray: bool, has_notifications: bool) -> Size<Pixels> {
    let notif = if has_notifications {
        NOTIFICATIONS_FULL
    } else {
        NOTIFICATIONS_EMPTY
    };
    let body = PADDING + CONTENT + GAP + SLIDER + GAP + 1.0 + notif + BOTTOM_PADDING;
    let height = HEADER + 1.0 + body + if has_tray { 1.0 + FOOTER } else { 0.0 };
    size(px(WIDTH), px(height))
}

#[derive(Clone)]
pub(crate) enum DashboardAction {
    OpenSubView(crate::island::module::dashboard::DashboardSubView),
    Close,
    CloseSubView,
    Wifi,
    Bluetooth,
    Dnd,
    Mute,
    Brightness(u32),
    Sink(String),
    ScanWifi,
    ScanBluetooth,
    SelectWifi(String),
    ConnectWifi,
    BluetoothDevice(String),
    Month(i8),
    Settings,
    ClearNotifications,
    RemoveNotification(u32),
    Notification(u32, String),
    Media(i8),
    Seek(f64),
    TrayActivate { bus: String, path: String },
    TrayMenu(String, String, i32),
}

pub(crate) fn icon_action(
    id: impl Into<gpui::ElementId>,
    icon: &'static str,
    action: DashboardAction,
    enabled: bool,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let hover = super::style::ghost_hover(theme);
    div()
        .id(id)
        .size(px(28.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .opacity(if enabled { 1.0 } else { 0.35 })
        .transitions(|t| t.bg(millis(120).with_easing(ease_in_out)))
        .when(enabled, |s| {
            s.cursor_pointer()
                .hover_style(move |s| s.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.dispatch(action.clone(), cx);
                }))
        })
        .child(
            svg()
                .path(icon)
                .size(px(15.0))
                .text_color(theme.on_surface_variant()),
        )
        .into_any_element()
}

pub(crate) fn empty(text: String, theme: &Theme) -> AnyElement {
    div()
        .w_full()
        .p(px(14.0))
        .text_size(px(12.5))
        .text_color(theme.foreground_muted())
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dimensions_match_columns_and_vertical_layout() {
        assert_eq!(PADDING * 2.0 + LEFT + GAP + RIGHT, WIDTH);
        assert_eq!(CONTENT, CONTROLS * 3.0 + GAP * 2.0);
        let full = module_size(true, true);
        let empty_notifs = module_size(true, false);
        assert_eq!(
            f32::from(full.height) - f32::from(empty_notifs.height),
            NOTIFICATIONS_FULL - NOTIFICATIONS_EMPTY
        );
        let no_tray = module_size(false, true);
        assert_eq!(
            f32::from(full.height) - f32::from(no_tray.height),
            FOOTER + 1.0
        );
    }
}
