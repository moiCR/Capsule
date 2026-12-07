use gpui::{Context, Entity, IntoElement, Styled, div, prelude::*, px, svg};
use gpui_component::input::{Input, InputState};
use ui::theme::Theme;

use super::COMPACT_HEIGHT;
use crate::island::module::launcher::LauncherModule;

pub fn render_search(
    search_input: &Entity<InputState>,
    theme: &Theme,
    _cx: &mut Context<LauncherModule>,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(COMPACT_HEIGHT))
        .px(px(16.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(
            Input::new(search_input)
                .cleanable(true)
                .appearance(false)
                .bordered(false)
                .w_full()
                .text_size(px(14.5))
                .prefix(
                    svg()
                        .path("search.svg")
                        .size(px(16.0))
                        .text_color(theme.on_surface_variant()),
                ),
        )
}
