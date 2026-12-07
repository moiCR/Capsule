use super::style;
use gpui::{ColorExt, IntoElement, div, prelude::*, px, svg};
use ui::theme::Theme;

pub const WIDTH: f32 = 560.0;
pub const HEIGHT: f32 = 104.0;

pub fn render(theme: &Theme) -> impl IntoElement {
    div().id("shelf-drop-module").size_full().p(px(10.0)).child(
        div()
            .size_full()
            .rounded(px(14.0))
            .border_1()
            .border_dashed()
            .border_color(theme.primary().opacity(0.45))
            .bg(style::subtle_surface(theme))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("cloud-upload.svg")
                    .size(px(28.0))
                    .text_color(theme.primary()),
            ),
    )
}
