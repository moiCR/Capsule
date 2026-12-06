use std::time::Duration;

use gpui::{ColorExt, Context, Entity, IntoElement, Styled, div, prelude::*, px, svg};
use gpui_component::input::{Input, InputState};
use ui::theme::Theme;

use crate::island::module::launcher::LauncherModule;

pub fn render_search(
    search_input: &Entity<InputState>,
    _duration: Duration,
    theme: &Theme,
    _cx: &mut Context<LauncherModule>,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(44.0))
        .px(px(14.0))
        .rounded_full()
        .bg(theme.surface_container_high())
        .border_1()
        .border_color(theme.outline_variant().opacity(0.40))
        .flex()
        .items_center()
        .child(
            Input::new(search_input)
                .cleanable(true)
                .appearance(false)
                .bordered(false)
                .w_full()
                .prefix(
                    svg()
                        .path("search.svg")
                        .size(px(17.0))
                        .text_color(theme.on_surface_variant()),
                ),
        )
}
