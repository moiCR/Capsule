use crate::island::module::shelf::ShelfModule;
use crate::island::widgets::style;
use gpui::{
    ColorExt, Context, ExternalDragPayload, FileDragPaths, FontWeight, IntoElement, Pixels, Point,
    Render, Window, div, img, prelude::*, px, svg,
};
use services::{AppState, ShelfItem};
use ui::theme::Theme;

pub const COLUMNS: usize = 3;
pub const WIDTH: f32 = 650.0;
pub const CARD_HEIGHT: f32 = 84.0;
pub const GAP: f32 = 8.0;
pub const MAX_HEIGHT: f32 = 258.0;
const BASE_HEIGHT: f32 = 82.0;
const CARD_WIDTH: f32 = (WIDTH - 24.0 - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;

pub fn height(count: usize) -> f32 {
    let rows = count.div_ceil(COLUMNS).min(2);
    BASE_HEIGHT
        + if rows == 0 {
            80.0
        } else {
            rows as f32 * CARD_HEIGHT + rows.saturating_sub(1) as f32 * GAP
        }
}

pub fn next_selection(current: usize, count: usize, key: &str) -> usize {
    if count == 0 {
        return 0;
    }
    let current = current.min(count - 1);
    match key {
        "left" => current.saturating_sub(1),
        "right" => (current + 1).min(count - 1),
        "up" => current.saturating_sub(COLUMNS),
        "down" => (current + COLUMNS).min(count - 1),
        "home" => 0,
        "end" => count - 1,
        _ => current,
    }
}

#[derive(Clone)]
pub(in crate::island) struct DraggedFile {
    pub(in crate::island) path: std::path::PathBuf,
    is_dir: bool,
}
impl Render for DraggedFile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(36.0))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(if self.is_dir {
                        "folder.svg"
                    } else {
                        "file-text.svg"
                    })
                    .size(px(24.0))
                    .text_color(cx.global::<Theme>().foreground()),
            )
    }
}

fn card(
    item: &ShelfItem,
    index: usize,
    module: &ShelfModule,
    theme: &Theme,
    cx: &mut Context<ShelfModule>,
) -> impl IntoElement {
    let selected = index == module.selected;
    let radius = cx
        .global::<AppState>()
        .config
        .get()
        .ui
        .cards_round
        .clamp(0.0, 18.0);
    let remove_id = item.id.clone();
    let payload = DraggedFile {
        path: item.path.clone(),
        is_dir: item.is_dir,
    };
    let preview = if let Some(image) = module.previews.get(&item.id) {
        img(image.clone())
            .w(px(60.0))
            .h(px(60.0))
            .aspect_ratio(1.0)
            .rounded(px((radius - 2.0).max(0.0)))
            .object_fit(gpui::ObjectFit::Cover)
            .into_any_element()
    } else if let Some(path) = &item.icon_path {
        img(path.clone())
            .size(px(40.0))
            .aspect_ratio(1.0)
            .object_fit(gpui::ObjectFit::Contain)
            .into_any_element()
    } else {
        svg()
            .path(if item.is_dir {
                "folder.svg"
            } else {
                "file-text.svg"
            })
            .size(px(36.0))
            .text_color(theme.foreground_muted())
            .into_any_element()
    };
    let description = if item.is_dir {
        cx.global::<AppState>().language.get("shelf.folder")
    } else {
        item.formatted_size()
    };
    div()
        .id(format!("shelf-file-{}", item.id))
        .relative()
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .flex_shrink_0()
        .p(px(10.0))
        .rounded(px(12.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .bg(if selected {
            theme.primary_container()
        } else {
            style::subtle_surface(theme)
        })
        .hover_style(move |s| s.bg(style::row_hover(theme)))
        .cursor_grab()
        .on_hover(cx.listener(move |module, &hovered, _, cx| {
            if hovered && module.mouse_moved {
                module.select(index, cx);
            }
        }))
        .when(!module.busy, |s| {
            s.on_click(cx.listener(move |module, _, _, cx| {
                module.select(index, cx);
                module.copy(false, cx);
            }))
        })
        .on_drag(payload, |file: &DraggedFile, _: Point<Pixels>, _, cx| {
            let file = file.clone();
            cx.new(|_| file)
        })
        .immediate_external_drag_payload(|file: &DraggedFile, _, _| {
            Some(ExternalDragPayload::Files(FileDragPaths::new([(
                file.path.clone(),
                file.is_dir,
            )])))
        })
        .child(
            div()
                .size(px(60.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(preview),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_ellipsis()
                        .child(item.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.foreground_muted())
                        .text_ellipsis()
                        .child(description),
                ),
        )
        .child(
            div().absolute().top(px(4.0)).right(px(4.0)).child(
                div()
                    .id(format!("shelf-remove-{}", item.id))
                    .size(px(22.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover_style(move |s| s.bg(style::ghost_hover(theme)))
                    .on_click(cx.listener(move |module, _, _, cx| {
                        cx.stop_propagation();
                        module.remove(remove_id.clone(), cx);
                    }))
                    .child(
                        svg()
                            .path("close.svg")
                            .size(px(11.0))
                            .text_color(theme.on_surface_variant()),
                    ),
            ),
        )
}

pub fn render(module: &ShelfModule, cx: &mut Context<ShelfModule>) -> gpui::Stateful<gpui::Div> {
    let theme = cx.global::<Theme>().clone();
    let language = &cx.global::<AppState>().language;
    let count = language
        .get("shelf.items_count")
        .replace("{count}", &module.items.len().to_string());
    let footer = language.get(if module.error {
        "shelf.action_error"
    } else if module.busy {
        "shelf.working"
    } else if module.copied {
        "shelf.copied_hint"
    } else {
        "shelf.navigate_hint"
    });
    let empty = language.get("shelf.empty_title");
    let title = language.get("shelf.title");
    let mut gallery = div()
        .id("shelf-gallery")
        .w_full()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .overflow_y_scroll()
        .track_scroll(&module.scroll);
    for (row_index, items) in module.items.chunks(COLUMNS).enumerate() {
        let mut row = div()
            .id(("shelf-row", row_index))
            .w_full()
            .h(px(CARD_HEIGHT))
            .flex_shrink_0()
            .flex()
            .gap(px(GAP));
        for (column, item) in items.iter().enumerate() {
            row = row.child(card(item, row_index * COLUMNS + column, module, &theme, cx));
        }
        gallery = gallery.child(row);
    }
    let hover = style::ghost_hover(&theme);
    let body = if module.items.is_empty() {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_dashed()
            .border_color(theme.outline_variant().opacity(0.35))
            .child(
                svg()
                    .path("plus.svg")
                    .size(px(18.0))
                    .text_color(theme.foreground_muted().opacity(0.7)),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.foreground_muted())
                    .child(empty),
            )
            .into_any_element()
    } else {
        gallery.into_any_element()
    };

    div()
        .id("shelf-module")
        .size_full()
        .flex()
        .flex_col()
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .on_mouse_move(cx.listener(|module, _, _, _| module.mouse_moved = true))
        .child(
            div()
                .w_full()
                .h(px(40.0))
                .px(px(14.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.foreground_muted())
                                .child(format!("· {count}")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .when(!module.items.is_empty(), |s| {
                            s.child(
                                div()
                                    .id("shelf-copy-all")
                                    .size(px(28.0))
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover_style(move |h| h.bg(hover))
                                    .on_click(cx.listener(|module, _, _, cx| module.copy(true, cx)))
                                    .child(
                                        svg()
                                            .path("pin.svg")
                                            .size(px(14.0))
                                            .text_color(theme.on_surface_variant()),
                                    ),
                            )
                            .child(
                                div()
                                    .id("shelf-clear")
                                    .size(px(28.0))
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover_style(move |h| h.bg(hover))
                                    .on_click(cx.listener(|module, _, _, cx| module.clear(cx)))
                                    .child(
                                        svg()
                                            .path("trash.svg")
                                            .size(px(14.0))
                                            .text_color(theme.on_surface_variant()),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .id("shelf-close")
                                .size(px(28.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover_style(move |h| h.bg(hover))
                                .on_click(cx.listener(|module, _, _, cx| module.close(cx)))
                                .child(
                                    svg()
                                        .path("close.svg")
                                        .size(px(14.0))
                                        .text_color(theme.on_surface_variant()),
                                ),
                        ),
                ),
        )
        .child(style::hairline(&theme))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .flex()
                .child(body),
        )
        .child(style::hairline(&theme))
        .child(
            div()
                .w_full()
                .h(px(24.0))
                .px(px(14.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .text_size(px(11.0))
                .text_ellipsis()
                .text_color(if module.error {
                    theme.red()
                } else {
                    theme.foreground_muted()
                })
                .child(footer),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_handles_partial_last_rows() {
        assert_eq!(next_selection(0, 0, "down"), 0);
        assert_eq!(next_selection(3, 6, "down"), 5);
        assert_eq!(next_selection(5, 6, "up"), 2);
        assert_eq!(next_selection(0, 6, "left"), 0);
        assert_eq!(next_selection(2, 6, "end"), 5);
    }
    #[test]
    fn shelf_height_is_bounded_and_matches_content() {
        assert_eq!(height(0), 162.0);
        assert_eq!(height(1), 166.0);
        assert_eq!(height(3), height(1));
        assert_eq!(height(4), MAX_HEIGHT);
        assert_eq!(height(100), MAX_HEIGHT);
    }
}
