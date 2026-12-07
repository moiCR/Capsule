use super::style;
use crate::island::module::polkit::PolkitModule;
use gpui::{
    AnyElement, ColorExt, Context, FocusHandle, FontWeight, IntoElement, div, prelude::*, px, svg,
};
use gpui_component::input::Input;
use ui::components::{Button, ButtonVariant};
use ui::theme::Theme;

pub const WIDTH: f32 = 432.0;
pub const HEIGHT: f32 = 232.0;

pub(crate) fn message_lines(message: &str) -> f32 {
    let mut lines = 1.0_f32;
    let mut line_length = 0;
    for word in message.split_whitespace() {
        let word_length = word.chars().count();
        let wraps = line_length > 0 && line_length + word_length + 1 > 58;
        if wraps {
            lines += 1.0;
        }
        lines += (word_length.saturating_sub(1) / 58) as f32;
        line_length = if wraps {
            word_length % 58
        } else {
            line_length + word_length + usize::from(line_length > 0)
        };
    }
    lines.clamp(1.0, 3.0)
}

pub(crate) fn height(has_error: bool, message: Option<&str>) -> f32 {
    let lines = message.map_or(2.0, message_lines);
    HEIGHT + (lines - 2.0) * 17.0 + if has_error { 44.0 } else { 0.0 }
}

pub(crate) fn render(
    module: &PolkitModule,
    focus: &FocusHandle,
    cx: &mut Context<PolkitModule>,
) -> AnyElement {
    let theme = cx.global::<Theme>().clone();
    let Some(request) = &module.request else {
        return div().into_any_element();
    };
    let message_height = message_lines(&request.message) * 17.0;
    let enabled = !module.authenticating && !module.password_input.read(cx).value().is_empty();

    let header = div()
        .w_full()
        .h(px(48.0))
        .px(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    svg()
                        .path("lock.svg")
                        .size(px(16.0))
                        .flex_shrink_0()
                        .text_color(theme.primary()),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_ellipsis()
                        .child(module.text("polkit.auth_required", cx)),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(8.0))
                .bg(style::subtle_surface(&theme))
                .text_size(px(11.0))
                .text_color(theme.foreground_muted())
                .child(format!(
                    "{}{}",
                    module.text("polkit.user_prefix", cx),
                    request.user_name
                )),
        );

    let field = div()
        .w_full()
        .h(px(42.0))
        .px(px(12.0))
        .rounded(px(12.0))
        .bg(theme.surface_container_high().opacity(0.75))
        .when(module.error.is_some(), |s| {
            s.border_1().border_color(theme.red())
        })
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(
            Input::new(&module.password_input)
                .appearance(false)
                .bordered(false)
                .w_full()
                .disabled(module.authenticating)
                .prefix(
                    svg()
                        .path("lock.svg")
                        .size(px(16.0))
                        .flex_shrink_0()
                        .text_color(theme.on_surface_variant()),
                ),
        );

    let message_block = div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .id("polkit-message")
                .w_full()
                .h(px(message_height))
                .flex_shrink_0()
                .overflow_y_scroll()
                .text_size(px(13.0))
                .line_height(px(17.0))
                .child(request.message.clone()),
        )
        .child(
            div()
                .w_full()
                .h(px(14.0))
                .flex_shrink_0()
                .text_size(px(11.0))
                .text_color(theme.foreground_muted())
                .whitespace_nowrap()
                .text_ellipsis()
                .child(request.action_id.clone()),
        );

    let body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(px(14.0))
        .py(px(12.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(10.0))
        .child(message_block)
        .child(field)
        .when_some(module.error.as_ref(), |s, err| {
            s.child(style::error_pill(err.clone(), &theme))
        })
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(
                    Button::new("polkit-cancel")
                        .label(module.text("common.cancel", cx))
                        .variant(ButtonVariant::Secondary)
                        .padding_x(16.0)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                )
                .child(
                    Button::new("polkit-authenticate")
                        .label(module.text(
                            if module.authenticating {
                                "polkit.verifying"
                            } else {
                                "common.authenticate"
                            },
                            cx,
                        ))
                        .variant(ButtonVariant::Primary)
                        .disabled(!enabled)
                        .padding_x(16.0)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                ),
        );

    div()
        .id("polkit-module")
        .track_focus(focus)
        .capture_key_down(cx.listener(PolkitModule::key_down))
        .w(px(WIDTH))
        .h(px(height(module.error.is_some(), Some(&request.message))))
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .flex()
        .flex_col()
        .child(header)
        .child(style::hairline(&theme))
        .child(body)
        .into_any_element()
}
