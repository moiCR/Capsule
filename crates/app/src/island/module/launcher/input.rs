use gpui::{Context, KeyDownEvent, Window};

use super::LauncherModule;
use crate::island::module::CapsuleModuleEvent;

impl LauncherModule {
    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let control = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;

        // When enter is pressed, launch the selected app / calculator result
        if key == "enter" || key == "return" {
            self.activate_selected(cx);
            cx.stop_propagation();
            return;
        }

        // When Alt+F4 is pressed, close launcher immediately
        if key == "f4" && event.keystroke.modifiers.alt {
            cx.emit(CapsuleModuleEvent::Close);
            cx.stop_propagation();
            return;
        }

        // When escape is pressed, clear search first, or close launcher if already empty
        if key == "escape" {
            if !self.query.is_empty() {
                self.search_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.apply_query(String::new(), cx);
                self.mouse_moved = false;
            } else {
                cx.emit(CapsuleModuleEvent::Close);
            }
            cx.stop_propagation();
            return;
        }

        // Grid navigation with vertical arrows
        if (key == "up" || key == "down") && !shift && !control {
            self.navigate(0, if key == "up" { -1 } else { 1 }, cx);
            cx.stop_propagation();
            return;
        }

        // Grid navigation with left/right arrows when input is empty
        if (key == "left" || key == "right") && !shift && !control && self.query.is_empty() {
            self.navigate(if key == "left" { -1 } else { 1 }, 0, cx);
            cx.stop_propagation();
            return;
        }

        if key == "tab" && !control {
            self.navigate(if shift { -1 } else { 1 }, 0, cx);
            cx.stop_propagation();
        }
    }
}
