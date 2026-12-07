use super::{DashboardAction as Action, HEADER};
use crate::island::module::dashboard::{DashboardModule, DashboardSubView};
use crate::island::widgets::style;
use gpui::{AnyElement, Context, FontWeight, IntoElement, div, prelude::*, px, svg};
use ui::theme::Theme;

pub fn render(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let hover = style::ghost_hover(theme);
    let leading = div()
        .id("dashboard-calendar")
        .min_w_0()
        .h(px(30.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover_style(move |s| s.bg(hover))
        .on_click(cx.listener(|this, _, _, cx| {
            this.dispatch(Action::OpenSubView(DashboardSubView::Calendar), cx)
        }))
        .child(
            svg()
                .path("calendar-days.svg")
                .size(px(14.0))
                .flex_shrink_0()
                .text_color(theme.primary()),
        )
        .child(
            div()
                .min_w_0()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.foreground())
                .whitespace_nowrap()
                .text_ellipsis()
                .child(module.snapshot.date.clone()),
        );

    let mut trailing = div().flex().items_center().gap(px(8.0)).flex_shrink_0();
    if let Some(battery) = module.snapshot.battery {
        trailing = trailing.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .px(px(6.0))
                .text_size(px(12.0))
                .text_color(theme.foreground_muted())
                .child(
                    svg()
                        .path(if battery.is_charging {
                            "battery-charging.svg"
                        } else if battery.percentage <= 20 {
                            "battery-low.svg"
                        } else {
                            "battery-full.svg"
                        })
                        .size(px(15.0))
                        .text_color(theme.foreground_muted()),
                )
                .child(format!("{}%", battery.percentage)),
        );
    }

    let settings_hover = style::ghost_hover(theme);
    trailing = trailing.child(
        div()
            .id("dashboard-settings")
            .size(px(30.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover_style(move |s| s.bg(settings_hover))
            .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::Settings, cx)))
            .child(
                svg()
                    .path("settings.svg")
                    .size(px(15.0))
                    .text_color(theme.on_surface_variant()),
            ),
    );

    div()
        .id("dashboard-header")
        .w_full()
        .h(px(HEADER))
        .px(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(leading)
        .child(trailing)
        .into_any_element()
}
