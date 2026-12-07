use crate::island::module::{CapsuleModuleEvent, CapsuleModuleId, lyrics::LyricsModule};
use gpui::{
    Context, FontWeight, IntoElement, Pixels, Size, WindowTextSystem, div, prelude::*, px, size,
};
use ui::theme::Theme;

pub const MIN_WIDTH: f32 = 180.0;
pub const MAX_WIDTH: f32 = 520.0;
pub const PADDING_X: f32 = 20.0;
pub const FONT_SIZE: f32 = 13.0;

pub fn measure_width(line: &str, font_family: &str, text_system: &WindowTextSystem) -> f32 {
    if line.is_empty() {
        return MIN_WIDTH;
    }
    let runs = [gpui::TextRun {
        len: line.len(),
        font: gpui::Font {
            weight: FontWeight::MEDIUM,
            ..gpui::font(font_family.to_string())
        },
        color: gpui::white(),
        ..Default::default()
    }];
    let text_width = text_system
        .shape_text(line.to_owned(), px(FONT_SIZE), &runs, None, None)
        .map(|shaped| f32::from(shaped.size(px(18.0)).width).ceil())
        .unwrap_or_else(|_| line.chars().count() as f32 * (FONT_SIZE * 0.6));
    (text_width + PADDING_X * 2.0).clamp(MIN_WIDTH, MAX_WIDTH)
}

pub fn module_size(width: f32, idle_height: f32) -> Size<Pixels> {
    size(
        px(width.clamp(MIN_WIDTH, MAX_WIDTH)),
        px(idle_height.max(40.0)),
    )
}

pub fn render(
    line: &str,
    anim_progress: f32,
    theme: &Theme,
    cx: &mut Context<LyricsModule>,
) -> impl IntoElement {
    let inv = 1.0 - anim_progress.clamp(0.0, 1.0);
    let eased = 1.0 - inv * inv * inv;
    let opacity = 0.25 + 0.75 * eased;
    let offset_y = (1.0 - eased) * 5.0;

    div()
        .id("lyrics-module")
        .size_full()
        .px(px(PADDING_X))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .cursor_pointer()
        .on_click(cx.listener(|_, _, _, cx| {
            cx.emit(CapsuleModuleEvent::Open(CapsuleModuleId::DefaultExpanded));
        }))
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_center()
                .font_family(theme.font_family())
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(FONT_SIZE))
                .text_color(theme.foreground())
                .opacity(opacity)
                .relative()
                .top(px(offset_y))
                .whitespace_nowrap()
                .text_ellipsis()
                .child(line.to_string()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_size_clamps_width_and_minimum_idle_height() {
        assert_eq!(module_size(40.0, 20.0), size(px(MIN_WIDTH), px(40.0)));
        assert_eq!(module_size(320.0, 48.0), size(px(320.0), px(48.0)));
        assert_eq!(module_size(900.0, 52.0), size(px(MAX_WIDTH), px(52.0)));
    }
}
