use gpui::{
    ColorExt, Context, Entity, Focusable as _, FontWeight, IntoElement, ParentElement, Styled,
    Window, div, px, svg,
};
use gpui_component::input::{Input, InputState};
use ui::components::IconButton;
use ui::theme::Theme;

use crate::settings::Settings;

pub fn render_header(
    search_input_state: &Entity<InputState>,
    window: &Window,
    theme: &Theme,
    cx: &mut Context<Settings>,
) -> gpui::AnyElement {
    let is_searching = search_input_state
        .read(cx)
        .focus_handle(cx)
        .is_focused(window);
    let query_empty = search_input_state.read(cx).value().is_empty();

    let suffix = if query_empty && !is_searching {
        Some(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(theme.surface_container_highest())
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.foreground_muted().opacity(0.7))
                .child("Ctrl+F")
                .into_any_element(),
        )
    } else {
        None
    };

    let mut search_input = Input::new(search_input_state)
        .cleanable(true)
        .appearance(false)
        .bordered(false)
        .w_full()
        .prefix(
            svg()
                .path("search.svg")
                .size(px(15.0))
                .text_color(if is_searching {
                    theme.primary()
                } else {
                    theme.on_surface_variant()
                }),
        );

    if let Some(sfx) = suffix {
        search_input = search_input.suffix(sfx);
    }

    let search_pill = div()
        .w(px(420.0))
        .max_w(px(420.0))
        .h(px(44.0))
        .px(px(12.0))
        .rounded_full()
        .bg(theme.surface_container_high())
        .border_1()
        .border_color(if is_searching {
            theme.primary()
        } else {
            theme.outline_variant().opacity(0.35)
        })
        .flex()
        .items_center()
        .child(search_input);

    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .min_w_0()
        .h(px(48.0))
        .flex_shrink_0()
        .child(div().w(px(30.0)).flex_shrink_0())
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .justify_center()
                .child(search_pill),
        )
        .child(
            IconButton::new("settings-close-btn", "close.svg")
                .size(30.0)
                .tooltip(if cx.has_global::<services::AppState>() {
                    cx.global::<services::AppState>()
                        .language
                        .get("common.close")
                } else {
                    "Cerrar".to_string()
                })
                .on_click(cx.listener(|this, _, _, cx| this.request_close(cx))),
        )
        .into_any_element()
}
