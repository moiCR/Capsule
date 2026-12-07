use std::time::Duration;

use gpui::{
    AnyElement, ColorExt, Context, ElementId, FontWeight, IntoElement, MotionDurationExt, div,
    ease_in_out, prelude::*, px, svg,
};
use services::Application;
use ui::theme::Theme;

use super::ROW_HEIGHT;
use crate::island::module::launcher::LauncherModule;

struct RowContent {
    id: ElementId,
    index: usize,
    selected: bool,
    label: String,
    bold: bool,
    icon: AnyElement,
}

fn row(
    content: RowContent,
    duration: Duration,
    theme: &Theme,
    cx: &mut Context<LauncherModule>,
) -> impl IntoElement {
    let RowContent {
        id,
        index,
        selected,
        label,
        bold,
        icon,
    } = content;
    let background = if selected {
        theme.primary_container()
    } else {
        gpui::transparent_black()
    };
    let hover_bg = if selected {
        theme.primary_container()
    } else {
        theme.surface_container_high().opacity(0.6)
    };
    let text_color = if selected {
        theme.on_primary_container()
    } else {
        theme.foreground()
    };

    div()
        .id(id)
        .w_full()
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .px(px(12.0))
        .gap(px(10.0))
        .rounded(px(12.0))
        .bg(background)
        .cursor_pointer()
        .transitions(|transitions| transitions.bg(duration.with_easing(ease_in_out)))
        .hover_style(move |style| style.bg(hover_bg))
        .on_hover(cx.listener(move |this, &hovered, _, cx| {
            if hovered && this.mouse_moved {
                this.select(index, cx);
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select(index, cx);
            this.activate_selected(cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_shrink_0().child(icon))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .text_size(px(13.5))
                        .font_weight(if bold {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(text_color)
                        .text_ellipsis()
                        .child(label),
                ),
        )
        .when(selected, |this| {
            this.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .text_color(theme.on_primary_container().opacity(0.65))
                    .child("↵"),
            )
        })
}

pub fn render_app_row(
    app: &Application,
    index: usize,
    selected: bool,
    duration: Duration,
    theme: &Theme,
    cx: &mut Context<LauncherModule>,
) -> impl IntoElement {
    let icon = match &app.icon_path {
        Some(path) => gpui::img(path.clone()).size(px(26.0)).into_any_element(),
        None => svg()
            .path("question-mark.svg")
            .size(px(22.0))
            .text_color(theme.primary())
            .into_any_element(),
    };
    row(
        RowContent {
            id: format!("launcher-app-{}", app.id).into(),
            index,
            selected,
            label: app.name.clone(),
            bold: false,
            icon,
        },
        duration,
        theme,
        cx,
    )
}

pub fn render_calculator_row(
    result: &str,
    selected: bool,
    duration: Duration,
    theme: &Theme,
    cx: &mut Context<LauncherModule>,
) -> impl IntoElement {
    let icon = div()
        .size(px(26.0))
        .rounded(px(8.0))
        .bg(theme.primary().opacity(0.15))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(15.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.primary())
        .child("=")
        .into_any_element();
    row(
        RowContent {
            id: "launcher-calculator".into(),
            index: 0,
            selected,
            label: result.to_string(),
            bold: true,
            icon,
        },
        duration,
        theme,
        cx,
    )
}
