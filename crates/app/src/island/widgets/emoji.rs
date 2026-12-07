use super::style;
use crate::island::module::{
    CapsuleModuleEvent,
    emoji::{
        EmojiModule,
        model::{COLUMNS, PAGE_SIZE, ROWS},
    },
};
use gpui::{ColorExt, Context, FontWeight, IntoElement, div, prelude::*, px, svg};
use gpui_component::input::Input;
use services::AppState;
use ui::theme::Theme;

const CELL_WIDTH: f32 = 54.0;
const CELL_HEIGHT: f32 = 48.0;
const CELL_GAP_X: f32 = 5.0;
const CELL_GAP_Y: f32 = 6.0;
const HEADER_HEIGHT: f32 = 48.0;
const CATEGORIES_HEIGHT: f32 = 38.0;
const FOOTER_HEIGHT: f32 = 36.0;
const GRID_PADDING_X: f32 = 16.0;
const GRID_PADDING_Y: f32 = 8.0;
const GRID_HEIGHT: f32 = ROWS as f32 * CELL_HEIGHT + (ROWS - 1) as f32 * CELL_GAP_Y;
pub const WIDTH: f32 =
    GRID_PADDING_X * 2.0 + COLUMNS as f32 * CELL_WIDTH + (COLUMNS - 1) as f32 * CELL_GAP_X;
pub const HEIGHT: f32 = HEADER_HEIGHT
    + 1.0
    + CATEGORIES_HEIGHT
    + 1.0
    + GRID_PADDING_Y * 2.0
    + GRID_HEIGHT
    + 1.0
    + FOOTER_HEIGHT;

const CATEGORIES: &[(Option<&str>, &str)] = &[
    (None, ""),
    (Some("people"), "😊"),
    (Some("animals"), "🐾"),
    (Some("nature"), "🌿"),
    (Some("food"), "🍔"),
    (Some("activity"), "⚽"),
    (Some("travel"), "✈️"),
    (Some("objects"), "💡"),
    (Some("symbols"), "🔣"),
    (Some("flags"), "🏁"),
];

pub fn render(module: &EmojiModule, cx: &mut Context<EmojiModule>) -> gpui::Stateful<gpui::Div> {
    let theme = cx.global::<Theme>().clone();
    let language = &cx.global::<AppState>().language;
    let empty = language.get("emoji.no_emojis");
    let close_hover = style::ghost_hover(&theme);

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
        .child(
            div()
                .id("emoji-close")
                .size(px(28.0))
                .flex_shrink_0()
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover_style(move |s| s.bg(close_hover))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(CapsuleModuleEvent::Close)))
                .child(
                    svg()
                        .path("close.svg")
                        .size(px(14.0))
                        .text_color(theme.on_surface_variant()),
                ),
        );

    let categories = div()
        .w_full()
        .h(px(CATEGORIES_HEIGHT))
        .px(px(10.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.0))
        .children(
            CATEGORIES
                .iter()
                .enumerate()
                .map(|(index, &(category, label))| {
                    let selected = module.model.category == category;
                    let hover = if selected {
                        theme.primary_container()
                    } else {
                        style::row_hover(&theme)
                    };
                    let content = if category.is_none() {
                        svg()
                            .path("sparkles.svg")
                            .size(px(15.0))
                            .text_color(if selected {
                                theme.primary()
                            } else {
                                theme.on_surface_variant()
                            })
                            .into_any_element()
                    } else {
                        div()
                            .font_family("Noto Color Emoji")
                            .text_size(px(16.0))
                            .line_height(px(20.0))
                            .child(label)
                            .into_any_element()
                    };
                    div()
                        .id(("emoji-category", index))
                        .flex_1()
                        .min_w_0()
                        .h(px(28.0))
                        .rounded(px(8.0))
                        .bg(if selected {
                            theme.primary_container()
                        } else {
                            gpui::transparent_black()
                        })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover_style(move |s| s.bg(hover))
                        .on_click(
                            cx.listener(move |module, _, _, cx| module.category(category, cx)),
                        )
                        .child(content)
                }),
        );

    let page_start = module.model.page() * PAGE_SIZE;
    let mut grid = div()
        .w_full()
        .h(px(GRID_HEIGHT + GRID_PADDING_Y * 2.0))
        .px(px(GRID_PADDING_X))
        .py(px(GRID_PADDING_Y))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(CELL_GAP_Y));

    if module.model.filtered.is_empty() {
        grid = grid
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("search.svg")
                    .size(px(24.0))
                    .text_color(theme.foreground_muted().opacity(0.6)),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme.foreground_muted())
                    .child(empty),
            );
    } else {
        let page_end = (page_start + PAGE_SIZE).min(module.model.filtered.len());
        let items = module
            .model
            .filtered
            .get(page_start..page_end)
            .unwrap_or(&[]);
        for (row_index, row_items) in items.chunks(COLUMNS).enumerate() {
            let mut row = div()
                .h(px(CELL_HEIGHT))
                .flex_shrink_0()
                .flex()
                .gap(px(CELL_GAP_X));
            for (column, item) in row_items.iter().enumerate() {
                let index = page_start + row_index * COLUMNS + column;
                let selected = module.model.selected == index;
                let hover = if selected {
                    theme.primary_container()
                } else {
                    style::row_hover(&theme)
                };
                row = row.child(
                    div()
                        .id(("emoji-cell", index))
                        .w(px(CELL_WIDTH))
                        .h(px(CELL_HEIGHT))
                        .flex_shrink_0()
                        .rounded(px(10.0))
                        .bg(if selected {
                            theme.primary_container()
                        } else {
                            gpui::transparent_black()
                        })
                        .cursor_pointer()
                        .hover_style(move |s| s.bg(hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_mouse_move(
                            cx.listener(move |module, _, _, cx| module.select(index, cx)),
                        )
                        .on_click(cx.listener(move |module, _, _, cx| {
                            module.select(index, cx);
                            module.copy_selected(cx);
                        }))
                        .child(
                            div()
                                .font_family("Noto Color Emoji")
                                .text_size(px(23.0))
                                .line_height(px(28.0))
                                .child(item.emoji.clone()),
                        ),
                );
            }
            grid = grid.child(row);
        }
    }

    let page_hover = style::ghost_hover(&theme);
    let footer = div()
        .w_full()
        .h(px(FOOTER_HEIGHT))
        .px(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when_some(module.model.selected_item(), |element, item| {
                    element
                        .child(
                            div()
                                .font_family("Noto Color Emoji")
                                .text_size(px(18.0))
                                .line_height(px(22.0))
                                .child(item.emoji.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_ellipsis()
                                .text_color(theme.foreground_muted())
                                .child(item.name.clone()),
                        )
                }),
        )
        .child(
            div()
                .id("emoji-page-previous")
                .size(px(26.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover_style(move |s| s.bg(page_hover))
                .on_click(cx.listener(|module, _, _, cx| module.navigate("pageup", cx)))
                .child(
                    svg()
                        .path("chevron-left.svg")
                        .size(px(13.0))
                        .text_color(theme.on_surface_variant()),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.foreground_muted())
                .child(format!(
                    "{}/{}",
                    module.model.page() + 1,
                    module.model.pages()
                )),
        )
        .child(
            div()
                .id("emoji-page-next")
                .size(px(26.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover_style(move |s| s.bg(page_hover))
                .on_click(cx.listener(|module, _, _, cx| module.navigate("pagedown", cx)))
                .child(
                    svg()
                        .path("chevron-right.svg")
                        .size(px(13.0))
                        .text_color(theme.on_surface_variant()),
                ),
        );

    div()
        .id("emoji-module")
        .size_full()
        .flex()
        .flex_col()
        .font_family(theme.font_family())
        .text_color(theme.foreground())
        .child(header)
        .child(style::hairline(&theme))
        .child(categories)
        .child(style::hairline(&theme))
        .child(grid)
        .child(style::hairline(&theme))
        .child(footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_fit_five_complete_rows_with_search_categories_and_footer() {
        assert_eq!(
            WIDTH,
            GRID_PADDING_X * 2.0 + COLUMNS as f32 * CELL_WIDTH + (COLUMNS - 1) as f32 * CELL_GAP_X
        );
        assert_eq!(
            HEIGHT,
            HEADER_HEIGHT
                + 1.0
                + CATEGORIES_HEIGHT
                + 1.0
                + GRID_PADDING_Y * 2.0
                + GRID_HEIGHT
                + 1.0
                + FOOTER_HEIGHT
        );
    }
}
