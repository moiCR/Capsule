use super::{Settings, SettingsTab};
use gpui::{Context, KeyDownEvent, Window};

impl Settings {
    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let is_searching = self.is_searching(window, cx);

        if ctrl && key == "f" {
            self.search_input.update(cx, |s, cx| s.focus(window, cx));
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if key == "escape" {
            if is_searching && !self.search_input.read(cx).value().is_empty() {
                self.search_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.scroll_handle.scroll_to_item(0);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if is_searching {
                window.focus(&self.focus_handle, cx);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            self.request_close(cx);
            cx.stop_propagation();
            return;
        }

        if is_searching {
            return;
        }

        if key == "tab" {
            let next_tab = match self.active_tab {
                SettingsTab::Appearance => SettingsTab::Island,
                SettingsTab::Island => SettingsTab::Bar,
                SettingsTab::Bar => SettingsTab::Apps,
                SettingsTab::Apps => SettingsTab::Media,
                SettingsTab::Media => SettingsTab::LockScreen,
                SettingsTab::LockScreen => SettingsTab::System,
                SettingsTab::System => SettingsTab::Record,
                SettingsTab::Record => SettingsTab::Appearance,
            };
            self.set_tab(next_tab, cx);
            cx.stop_propagation();
            return;
        }

        if let Some((_, view)) = self.views.iter_mut().find(|(t, _)| *t == self.active_tab) {
            if view.handle_key_down(event, window, cx) {
                cx.stop_propagation();
            }
        }
    }
}
