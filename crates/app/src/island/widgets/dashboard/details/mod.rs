mod audio;
mod calendar;
mod connectivity;
mod tray;

use super::error;
use super::{button, empty};
use crate::island::module::dashboard::{DashboardModule, DashboardSubView};
use gpui::{AnyElement, Context, IntoElement, div, prelude::*, px, svg};
use ui::theme::Theme;

pub(crate) fn render_subview(
    module: &DashboardModule,
    subview: &DashboardSubView,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    if matches!(subview, DashboardSubView::Calendar) {
        return calendar::render(theme, cx);
    }

    let content = match subview {
        DashboardSubView::Wifi => connectivity::wifi(module, theme, cx),
        DashboardSubView::Bluetooth => connectivity::bluetooth(module, theme, cx),
        DashboardSubView::Audio => audio::audio(module, theme, cx),
        DashboardSubView::Tray { bus, path } => tray::tray(bus, path, module, theme, cx),
        DashboardSubView::Home | DashboardSubView::Calendar => div().into_any_element(),
    };

    let title = match subview {
        DashboardSubView::Tray { bus, path } => module
            .snapshot
            .tray
            .iter()
            .find(|item| item.bus_name == *bus && item.object_path == *path)
            .map(|item| item.title.clone())
            .unwrap_or_else(|| module.text("dashboard_new.tray", cx)),
        _ => module.text(subview.title_key(), cx),
    };

    let icon = match subview {
        DashboardSubView::Audio => "volume-2.svg",
        DashboardSubView::Wifi => "wifi.svg",
        DashboardSubView::Bluetooth => "bluetooth.svg",
        DashboardSubView::Calendar => "calendar-days.svg",
        DashboardSubView::Tray { .. } => "sparkles.svg",
        DashboardSubView::Home => "grid.svg",
    };

    let mut panel = div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .text_size(px(13.0))
        .child(
            div()
                .h(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(super::icon_action(
                    "dashboard-subview-back",
                    "chevron-left.svg",
                    super::DashboardAction::CloseSubView,
                    true,
                    theme,
                    cx,
                ))
                .child(svg().path(icon).size(px(16.0)).text_color(theme.primary()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_ellipsis()
                        .child(title),
                ),
        );

    if let Some(message) = &module.navigation.error {
        panel = panel.child(error(message.clone(), theme));
    }

    panel.child(content).into_any_element()
}

pub(crate) fn list(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .overflow_y_scroll()
}
