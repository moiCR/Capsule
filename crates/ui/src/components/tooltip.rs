use crate::theme::Theme;
use gpui::{AnyView, App, ParentElement, SharedString, Styled, Window, div, px};

pub type TooltipView = gpui_component::tooltip::Tooltip;

pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| gpui_component::tooltip::Tooltip::new(text.clone()).build(window, cx)
}

pub fn tooltip_with_shortcut(
    text: impl Into<SharedString>,
    shortcut: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    let shortcut = shortcut.into();
    move |window, cx| {
        let text = text.clone();
        let shortcut = shortcut.clone();
        gpui_component::tooltip::Tooltip::element(move |_, cx| {
            let theme = cx.global::<Theme>();
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .text_color(theme.foreground())
                .child(text.clone())
                .child(
                    div()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(theme.surface_container())
                        .text_color(theme.foreground_muted())
                        .text_size(px(10.0))
                        .child(shortcut.clone()),
                )
        })
        .build(window, cx)
    }
}
