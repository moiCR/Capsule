mod audio;
mod calendar;
mod connectivity;
mod tray;

use std::time::Duration;

use super::DashboardAction;
use crate::island::module::dashboard::{DashboardModule, DashboardSubView};
use gpui::{
    AnyElement, ColorExt, Context, ElementId, FontWeight, IntoElement, MotionDurationExt, div,
    ease_in_out, prelude::*, px, svg,
};
use gpui_component::{Sizable as _, Size, switch::Switch as ComponentSwitch};
use ui::theme::Theme;

pub(super) const HEADER_HEIGHT: f32 = 48.0;
pub(super) const ROW_HEIGHT: f32 = 44.0;
pub(super) const ROW_RADIUS: f32 = 12.0;
pub(super) const LIST_PADDING: f32 = 8.0;
pub(super) const ROW_GAP: f32 = 2.0;

pub(crate) fn render_subview(
    module: &DashboardModule,
    subview: &DashboardSubView,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    match subview {
        DashboardSubView::Wifi => connectivity::wifi(module, theme, cx),
        DashboardSubView::Bluetooth => connectivity::bluetooth(module, theme, cx),
        DashboardSubView::Audio => audio::audio(module, theme, cx),
        DashboardSubView::Calendar => calendar::render(theme, cx),
        DashboardSubView::Tray { bus, path } => tray::tray(bus, path, module, theme, cx),
        DashboardSubView::Home => div().into_any_element(),
    }
}

pub(super) fn shell(
    header: AnyElement,
    error_message: Option<String>,
    body: AnyElement,
    theme: &Theme,
) -> AnyElement {
    let mut container = div()
        .size_full()
        .flex()
        .flex_col()
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .overflow_hidden()
        .child(header)
        .child(divider(theme));

    if let Some(message) = error_message {
        container = container.child(error_banner(message, theme));
    }

    container.child(body).into_any_element()
}

pub(super) fn divider(theme: &Theme) -> gpui::Div {
    div()
        .w_full()
        .h(px(1.0))
        .flex_shrink_0()
        .bg(theme.outline_variant().opacity(0.22))
}

pub(super) fn header_bar(
    title: AnyElement,
    trailing: Option<AnyElement>,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    div()
        .w_full()
        .h(px(HEADER_HEIGHT))
        .px(px(12.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(header_icon_btn(
            "dashboard-subview-back",
            "chevron-left.svg",
            DashboardAction::CloseSubView,
            false,
            theme,
            cx,
        ))
        .child(div().flex_1().min_w_0().child(title))
        .when_some(trailing, |s, elem| s.child(elem))
        .into_any_element()
}

pub(super) fn header_title(icon: &'static str, title: String, theme: &Theme) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            svg()
                .path(icon)
                .size(px(16.0))
                .flex_shrink_0()
                .text_color(theme.primary()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_ellipsis()
                .child(title),
        )
        .into_any_element()
}

pub(super) fn header_icon_btn(
    id: impl Into<ElementId>,
    icon: &'static str,
    action: DashboardAction,
    active: bool,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let hover = theme.surface_container_high().opacity(0.75);
    div()
        .id(id)
        .size(px(30.0))
        .flex_shrink_0()
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(active, |s| s.bg(theme.primary_container()))
        .hover_style(move |s| s.bg(hover))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.dispatch(action.clone(), cx);
        }))
        .child(svg().path(icon).size(px(15.0)).text_color(if active {
            theme.primary()
        } else {
            theme.on_surface_variant()
        }))
        .into_any_element()
}

pub(super) fn header_switch(
    id: impl Into<ElementId>,
    checked: bool,
    action: DashboardAction,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let entity = cx.entity().downgrade();
    ComponentSwitch::new(id)
        .with_size(Size::Small)
        .checked(checked)
        .color(theme.primary())
        .on_change(move |_, _, app| {
            let _ = entity.update(app, |this, cx| this.dispatch(action.clone(), cx));
        })
        .into_any_element()
}

pub(super) struct RowSpec {
    pub id: ElementId,
    pub icon: Option<&'static str>,
    pub title: String,
    pub subtitle: Option<String>,
    pub trailing: Option<AnyElement>,
    pub selected: bool,
    pub enabled: bool,
    pub action: Option<DashboardAction>,
}

pub(super) fn subview_row(
    spec: RowSpec,
    duration: Duration,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let RowSpec {
        id,
        icon,
        title,
        subtitle,
        trailing,
        selected,
        enabled,
        action,
    } = spec;

    let bg = if selected {
        theme.primary_container()
    } else {
        gpui::transparent_black()
    };
    let hover_bg = if selected {
        theme.primary_container()
    } else {
        theme.surface_container_high().opacity(0.6)
    };
    let fg = if selected {
        theme.on_primary_container()
    } else {
        theme.foreground()
    };
    let sub_fg = if selected {
        theme.on_primary_container().opacity(0.75)
    } else {
        theme.foreground_muted()
    };
    let icon_fg = if selected {
        theme.primary()
    } else {
        theme.on_surface_variant()
    };

    div()
        .id(id)
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .px(px(12.0))
        .py(px(6.0))
        .gap(px(10.0))
        .rounded(px(ROW_RADIUS))
        .bg(bg)
        .opacity(if enabled { 1.0 } else { 0.4 })
        .transitions(|t| t.bg(duration.with_easing(ease_in_out)))
        .when(enabled, |s| {
            s.cursor_pointer().hover_style(move |h| h.bg(hover_bg))
        })
        .when(enabled && action.is_some(), |s| {
            if let Some(act) = action {
                s.on_click(cx.listener(move |this, _, _, cx| this.dispatch(act.clone(), cx)))
            } else {
                s
            }
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.0))
                .when_some(icon, |s, path| {
                    s.child(
                        svg()
                            .path(path)
                            .size(px(16.0))
                            .flex_shrink_0()
                            .text_color(icon_fg),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .text_ellipsis()
                                .child(title),
                        )
                        .when_some(subtitle, |s, sub| {
                            s.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(sub_fg)
                                    .text_ellipsis()
                                    .child(sub),
                            )
                        }),
                ),
        )
        .when_some(trailing, |s, elem| s.child(elem))
        .into_any_element()
}

pub(super) fn empty_state(icon: &'static str, text: String, theme: &Theme) -> AnyElement {
    div()
        .flex_1()
        .w_full()
        .min_h(px(140.0))
        .p(px(24.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(
            svg()
                .path(icon)
                .size(px(22.0))
                .text_color(theme.foreground_muted().opacity(0.6)),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.foreground_muted())
                .child(text),
        )
        .into_any_element()
}

pub(super) fn error_banner(text: String, theme: &Theme) -> AnyElement {
    div()
        .mx(px(12.0))
        .mt(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(10.0))
        .bg(theme.red().opacity(0.12))
        .text_size(px(12.0))
        .text_color(theme.red())
        .child(text)
        .into_any_element()
}

pub(super) fn list(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .w_full()
        .p(px(LIST_PADDING))
        .flex()
        .flex_col()
        .gap(px(ROW_GAP))
        .overflow_y_scroll()
}
