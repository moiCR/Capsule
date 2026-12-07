mod app_tile;
mod search;

pub use app_tile::{render_app_row, render_calculator_row};
pub use search::render_search;

use gpui::{Pixels, Size, px, size};

pub const WIDTH: f32 = 440.0;
pub const COMPACT_HEIGHT: f32 = 52.0;
pub const ROW_HEIGHT: f32 = 44.0;
pub const ROW_GAP: f32 = 2.0;
pub const MAX_VISIBLE_ROWS: usize = 6;
pub const LIST_PADDING_Y: f32 = 8.0;
pub const EMPTY_HEIGHT: f32 = 48.0;
pub const ERROR_HEIGHT: f32 = 24.0;
pub const MAX_HEIGHT: f32 = COMPACT_HEIGHT
    + 1.0
    + LIST_PADDING_Y * 2.0
    + MAX_VISIBLE_ROWS as f32 * ROW_HEIGHT
    + (MAX_VISIBLE_ROWS - 1) as f32 * ROW_GAP
    + ERROR_HEIGHT;

pub fn module_size(query_active: bool, result_count: usize, has_error: bool) -> Size<Pixels> {
    if !query_active {
        return size(px(WIDTH), px(COMPACT_HEIGHT));
    }
    let visible_rows = result_count.min(MAX_VISIBLE_ROWS);
    let body = if visible_rows == 0 {
        EMPTY_HEIGHT
    } else {
        visible_rows as f32 * ROW_HEIGHT + visible_rows.saturating_sub(1) as f32 * ROW_GAP
    };
    let error_extra = if has_error { ERROR_HEIGHT } else { 0.0 };
    size(
        px(WIDTH),
        px(COMPACT_HEIGHT + 1.0 + LIST_PADDING_Y * 2.0 + body + error_extra),
    )
}

pub fn next_list_selection(current: usize, count: usize, delta: i32) -> usize {
    if count == 0 {
        return 0;
    }
    let candidate = current as i64 + delta as i64;
    candidate.clamp(0, count as i64 - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_navigation_clamps_bounds() {
        assert_eq!(next_list_selection(0, 0, 1), 0);
        assert_eq!(next_list_selection(0, 5, -1), 0);
        assert_eq!(next_list_selection(2, 5, 1), 3);
        assert_eq!(next_list_selection(4, 5, 1), 4);
    }

    #[test]
    fn module_size_stays_compact_when_idle_and_caps_at_six_rows() {
        assert_eq!(module_size(false, 20, false), size(px(WIDTH), px(52.0)));
        assert_eq!(
            module_size(true, 0, false),
            size(px(WIDTH), px(52.0 + 1.0 + 16.0 + EMPTY_HEIGHT))
        );
        let three_rows = module_size(true, 3, false);
        assert_eq!(
            three_rows,
            size(px(WIDTH), px(52.0 + 1.0 + 16.0 + 3.0 * 44.0 + 2.0 * 2.0))
        );
        let capped = module_size(true, 25, true);
        assert_eq!(capped, size(px(WIDTH), px(MAX_HEIGHT)));
    }
}
