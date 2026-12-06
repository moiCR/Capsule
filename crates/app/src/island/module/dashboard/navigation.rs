use gpui::{AnyWindowHandle, App, AppContext as _, Entity, Window};
use gpui_component::input::InputState;

pub(crate) struct Navigation {
    pub selected_ssid: Option<String>,
    pub password_input: Entity<InputState>,
    window_handle: AnyWindowHandle,
    pub error: Option<String>,
}

impl Navigation {
    pub fn new(placeholder: String, window: &mut Window, cx: &mut App) -> Self {
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(placeholder)
        });
        Self {
            selected_ssid: None,
            password_input,
            window_handle: window.window_handle(),
            error: None,
        }
    }

    pub fn set_window_handle(&mut self, handle: AnyWindowHandle) {
        self.window_handle = handle;
    }

    pub fn clear_password_deferred(&self, focus: bool, cx: &mut App) {
        let input = self.password_input.clone();
        let handle = self.window_handle;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                input.update(cx, |s, cx| {
                    s.set_value("", window, cx);
                    if focus {
                        s.focus(window, cx);
                    }
                });
            });
        });
    }

    pub fn reset(&mut self, cx: &mut App) {
        self.selected_ssid = None;
        self.clear_password_deferred(false, cx);
        self.error = None;
    }
}
