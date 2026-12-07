use std::sync::atomic::{AtomicBool, Ordering};

static EMOJI_FONT_CHECKED: AtomicBool = AtomicBool::new(false);

/// Registers the bundled `NotoColorEmoji.ttf` only if `"Noto Color Emoji"` is not
/// already provided by the host system, avoiding unnecessary heap/page residency.
pub fn ensure_emoji_font_loaded(cx: &mut gpui::App) {
    if EMOJI_FONT_CHECKED.swap(true, Ordering::AcqRel) {
        return;
    }

    let has_system_noto_emoji = cx
        .text_system()
        .all_font_names()
        .iter()
        .any(|name| name.eq_ignore_ascii_case("Noto Color Emoji"));
    if has_system_noto_emoji {
        return;
    }

    if let Some(font) = assets::load_emoji_font() {
        if let Err(err) = cx.text_system().add_fonts(vec![font]) {
            eprintln!("Failed to load fallback emoji font: {err}");
        }
    }
}
