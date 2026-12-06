use gpui::{Context, KeyDownEvent, Window};

use super::{DashboardModule, DashboardSubView};
use crate::bar::shared_panel::SharedPanelEvent;

impl DashboardModule {
    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.view != DashboardSubView::Home {
                self.close_subview(cx);
            } else {
                cx.emit(SharedPanelEvent::Close);
            }
            cx.stop_propagation();
            return;
        }

        if (key == "enter" || key == "return") && self.selected_ssid.is_some() {
            self.submit_wifi_password(Some(window), cx);
            cx.stop_propagation();
        }
    }

    pub fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.handle_key_down(event, window, cx);
    }
}
