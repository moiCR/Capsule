use crate::island::module::{
    CapsuleModuleEvent,
    clipboard::{ClipboardModule, ClipboardTab},
};
use crate::island::widgets::style;
use gpui::{
    AnyElement, ColorExt, Context, FontWeight, IntoElement, MotionDurationExt, StyledImage, div,
    ease_in_out, img, prelude::*, px, svg,
};
use gpui_component::input::Input;
use ui::theme::Theme;

pub const WIDTH: f32 = 460.0;
pub const ROW_HEIGHT: f32 = 54.0;
pub const ROW_GAP: f32 = 2.0;
pub const MAX_VISIBLE_ROWS: usize = 6;
const HEADER_HEIGHT: f32 = 48.0;
const TABS_HEIGHT: f32 = 36.0;
const FOOTER_HEIGHT: f32 = 28.0;
const LIST_PADDING: f32 = 8.0;
pub const EMPTY_HEIGHT: f32 = 96.0;
pub const BASE_HEIGHT: f32 =
    HEADER_HEIGHT + 1.0 + TABS_HEIGHT + 1.0 + LIST_PADDING * 2.0 + 1.0 + FOOTER_HEIGHT;
pub const MAX_HEIGHT: f32 =
    BASE_HEIGHT + MAX_VISIBLE_ROWS as f32 * ROW_HEIGHT + (MAX_VISIBLE_ROWS - 1) as f32 * ROW_GAP;

#[derive(Clone, Copy)]
enum ItemAction {
    Pin(usize),
    Remove(usize),
    Clear,
}

fn action(
    id: String,
    icon: &'static str,
    enabled: bool,
    highlighted: bool,
    theme: &Theme,
    cx: &mut Context<ClipboardModule>,
    action: ItemAction,
) -> gpui::Stateful<gpui::Div> {
    let hover = style::ghost_hover(theme);
    div()
        .id(id)
        .size(px(28.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .opacity(if enabled { 1.0 } else { 0.3 })
        .when(enabled, |s| {
            s.cursor_pointer()
                .hover_style(move |s| s.bg(hover))
                .on_click(cx.listener(move |module, _, _, cx| {
                    cx.stop_propagation();
                    match action {
                        ItemAction::Pin(index) => module.pin(index, cx),
                        ItemAction::Remove(index) => module.remove(index, cx),
                        ItemAction::Clear => module.clear(cx),
                    }
                }))
        })
        .child(svg().path(icon).size(px(14.0)).text_color(if highlighted {
            theme.primary()
        } else {
            theme.on_surface_variant()
        }))
}

pub(crate) fn render(
    module: &ClipboardModule,
    theme: &Theme,
    cx: &mut Context<ClipboardModule>,
) -> gpui::Stateful<gpui::Div> {
    let config = cx.global::<services::AppState>().config.get();
    let duration = std::time::Duration::from_millis(config.ui.animation_duration_ms as u64);

    let actions = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.0))
        .when(module.model.tab == ClipboardTab::History, |s| {
            s.child(action(
                "clipboard-clear".into(),
                "trash.svg",
                !module.busy && !module.model.items.is_empty(),
                false,
                theme,
                cx,
                ItemAction::Clear,
            ))
        })
        .child(
            div()
                .id("clipboard-close")
                .size(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .cursor_pointer()
                .hover_style(move |s| s.bg(style::ghost_hover(theme)))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(CapsuleModuleEvent::Close)))
                .child(
                    svg()
                        .path("close.svg")
                        .size(px(14.0))
                        .text_color(theme.on_surface_variant()),
                ),
        );

    let header = div()
        .w_full()
        .h(px(HEADER_HEIGHT))
        .px(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&module.search_input)
                    .cleanable(true)
                    .appearance(false)
                    .bordered(false)
                    .w_full()
                    .text_size(px(14.0))
                    .prefix(
                        svg()
                            .path("search.svg")
                            .size(px(15.0))
                            .text_color(theme.on_surface_variant()),
                    ),
            ),
        )
        .child(actions);

    let mut tabs = div()
        .w_full()
        .h(px(TABS_HEIGHT))
        .px(px(12.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.0));
    for (tab, id, label) in [
        (
            ClipboardTab::History,
            "clipboard-history-tab",
            "clipboard.history_tab",
        ),
        (
            ClipboardTab::Snippets,
            "clipboard-snippets-tab",
            "clipboard.snippets_tab",
        ),
    ] {
        let active = module.model.tab == tab;
        let tab_hover = if active {
            theme.primary_container()
        } else {
            style::row_hover(theme)
        };
        tabs = tabs.child(
            div()
                .id(id)
                .h(px(26.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .bg(if active {
                    theme.primary_container()
                } else {
                    gpui::transparent_black()
                })
                .hover_style(move |s| s.bg(tab_hover))
                .text_color(if active {
                    theme.on_primary_container()
                } else {
                    theme.foreground_muted()
                })
                .on_click(cx.listener(move |module, _, _, cx| module.switch_tab(tab, cx)))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .child(module.text(label, cx)),
                ),
        );
    }

    let mut list = div()
        .id("clipboard-gallery")
        .w_full()
        .flex_1()
        .min_h_0()
        .p(px(LIST_PADDING))
        .flex()
        .flex_col()
        .gap(px(ROW_GAP))
        .overflow_y_scroll()
        .track_scroll(&module.scroll);

    if module.model.filtered.is_empty() {
        list = list.items_center().justify_center().child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    svg()
                        .path("search.svg")
                        .size(px(16.0))
                        .text_color(theme.foreground_muted().opacity(0.6)),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.foreground_muted())
                        .child(module.text(
                            if module.loading {
                                "dashboard_new.loading"
                            } else if !module.model.query.is_empty() {
                                "clipboard.no_results"
                            } else if module.model.tab == ClipboardTab::History {
                                "clipboard.empty_history"
                            } else {
                                "clipboard.empty_snippets"
                            },
                            cx,
                        )),
                ),
        );
    }

    for (index, &source) in module.model.filtered.iter().enumerate() {
        let selected = index == module.model.selected;
        let bg = if selected {
            theme.primary_container()
        } else {
            gpui::transparent_black()
        };
        let hover_bg = if selected {
            theme.primary_container()
        } else {
            style::row_hover(theme)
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

        let (id, row_body): (String, AnyElement) = match module.model.tab {
            ClipboardTab::History => {
                let item = &module.model.items[source];
                let leading = if item.is_image {
                    div()
                        .size(px(38.0))
                        .flex_shrink_0()
                        .rounded(px(8.0))
                        .overflow_hidden()
                        .bg(style::subtle_surface(theme))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(module.images.get(&item.id), |s, image| {
                            s.child(
                                img(image.clone())
                                    .size(px(38.0))
                                    .aspect_ratio(1.0)
                                    .object_fit(gpui::ObjectFit::Cover),
                            )
                        })
                        .when(!module.images.contains_key(&item.id), |s| {
                            s.child(
                                svg()
                                    .path("wallpaper.svg")
                                    .size(px(16.0))
                                    .text_color(icon_fg),
                            )
                        })
                        .into_any_element()
                } else {
                    svg()
                        .path("file-text.svg")
                        .size(px(16.0))
                        .flex_shrink_0()
                        .text_color(icon_fg)
                        .into_any_element()
                };

                let title = if item.is_image {
                    if item.preview.is_empty() {
                        module.text("clipboard.image_item", cx)
                    } else {
                        item.preview.clone()
                    }
                } else if item.preview.is_empty() {
                    module.text("clipboard.empty_item", cx)
                } else {
                    item.preview
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                };

                let subtitle = if item.is_image {
                    Some(module.text("clipboard.image_item", cx))
                } else {
                    None
                };

                let body = div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(leading)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(title),
                            )
                            .when_some(subtitle, |s, sub| {
                                s.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(sub_fg)
                                        .text_ellipsis()
                                        .child(sub),
                                )
                            }),
                    )
                    .when(!item.is_image, |s| {
                        s.child(action(
                            format!("clipboard-pin-{}", item.id),
                            "pin.svg",
                            !module.busy,
                            module.pinned.contains(&item.id),
                            theme,
                            cx,
                            ItemAction::Pin(index),
                        ))
                    })
                    .into_any_element();

                (format!("clipboard-card-{}", item.id), body)
            }
            ClipboardTab::Snippets => {
                let snippet = &module.model.snippets[source];
                let preview = snippet
                    .content
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let body = div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        svg()
                            .path("pin.svg")
                            .size(px(15.0))
                            .flex_shrink_0()
                            .text_color(theme.primary()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(snippet.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(sub_fg)
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(preview),
                            ),
                    )
                    .child(action(
                        format!("clipboard-remove-{}", snippet.id),
                        "close.svg",
                        !module.busy,
                        false,
                        theme,
                        cx,
                        ItemAction::Remove(index),
                    ))
                    .into_any_element();

                (format!("clipboard-card-snippet-{}", snippet.id), body)
            }
        };

        list = list.child(
            div()
                .id(id)
                .w_full()
                .h(px(ROW_HEIGHT))
                .flex_shrink_0()
                .px(px(10.0))
                .rounded(px(12.0))
                .bg(bg)
                .flex()
                .items_center()
                .transitions(|t| t.bg(duration.with_easing(ease_in_out)))
                .when(!module.busy, |s| {
                    s.cursor_pointer()
                        .hover_style(move |s| s.bg(hover_bg))
                        .on_mouse_move(
                            cx.listener(move |module, _, _, cx| module.select(index, false, cx)),
                        )
                        .on_click(cx.listener(move |module, _, _, cx| module.copy(index, cx)))
                })
                .child(row_body),
        );
    }

    let footer = if let Some(error) = &module.error {
        error.clone()
    } else if module.busy {
        module.text("clipboard.working", cx)
    } else {
        module.text("clipboard.copy_hint", cx)
    };

    div()
        .id("clipboard-module")
        .size_full()
        .flex()
        .flex_col()
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .child(header)
        .child(style::hairline(theme))
        .child(tabs)
        .child(style::hairline(theme))
        .child(list)
        .child(style::hairline(theme))
        .child(
            div()
                .w_full()
                .h(px(FOOTER_HEIGHT))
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
                        .text_size(px(11.0))
                        .text_ellipsis()
                        .text_color(if module.error.is_some() {
                            theme.red()
                        } else {
                            theme.foreground_muted()
                        })
                        .child(footer),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.foreground_muted())
                        .child(module.model.filtered.len().to_string()),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_rows_fit_below_header_and_tabs_above_footer() {
        let base =
            HEADER_HEIGHT + 1.0 + TABS_HEIGHT + 1.0 + LIST_PADDING * 2.0 + 1.0 + FOOTER_HEIGHT;
        assert_eq!(base, BASE_HEIGHT);
        assert_eq!(
            MAX_HEIGHT - BASE_HEIGHT,
            MAX_VISIBLE_ROWS as f32 * ROW_HEIGHT + (MAX_VISIBLE_ROWS - 1) as f32 * ROW_GAP
        );
    }
}
