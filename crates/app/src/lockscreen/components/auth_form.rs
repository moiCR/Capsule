use gpui::{
    ColorExt, Context, Entity, Focusable as _, IntoElement, ParentElement, Styled, Window, div, px,
};
use gpui_component::input::{Input, InputState};
use ui::theme::Theme;

pub fn render_auth_form(
    theme: &Theme,
    password_input: &Entity<InputState>,
    auth_failed: bool,
    window: &Window,
    cx: &mut Context<crate::lockscreen::LockScreen>,
) -> impl IntoElement {
    let is_focused = password_input.read(cx).focus_handle(cx).is_focused(window);

    div()
        .w(px(240.0))
        .max_w(px(240.0))
        .h(px(40.0))
        .px(px(14.0))
        .rounded_full()
        .bg(theme.surface_container_high().opacity(0.75))
        .border_1()
        .border_color(if auth_failed {
            theme.red()
        } else if is_focused {
            theme.primary()
        } else {
            theme.outline_variant().opacity(0.4)
        })
        .flex()
        .items_center()
        .child(
            Input::new(password_input)
                .appearance(false)
                .bordered(false)
                .w_full()
                .text_center(),
        )
}
