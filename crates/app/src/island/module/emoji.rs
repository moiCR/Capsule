pub(crate) mod model;

use super::{CapsuleModule, CapsuleModuleEvent};
use crate::island::widgets::emoji as widgets;
use gpui::{
    AnyWindowHandle, Context, Entity, EventEmitter, FocusHandle, Focusable as _, IntoElement,
    KeyDownEvent, Pixels, Render, Size, Subscription, Window, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use model::EmojiModel;
use services::{AppState, EmojiService};
use ui::theme::Theme;

pub(crate) struct EmojiModule {
    pub model: EmojiModel,
    pub search_input: Entity<InputState>,
    _search_sub: Subscription,
    input_focus: FocusHandle,
    window_handle: AnyWindowHandle,
    service: EmojiService,
    focus: FocusHandle,
    _theme: Subscription,
}

impl EmojiModule {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let service = EmojiService::new();
        let placeholder = cx
            .try_global::<AppState>()
            .map(|s| s.language.get("emoji.search_placeholder"))
            .unwrap_or_else(|| "Buscar emoji...".to_string());
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let input_focus = search_input.read(cx).focus_handle(cx);
        let search_sub = cx.subscribe(&search_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = state.read(cx).value().to_string();
                this.model.search(query);
                cx.notify();
            }
        });
        Self {
            model: EmojiModel::empty(),
            search_input,
            _search_sub: search_sub,
            input_focus,
            window_handle: window.window_handle(),
            service,
            focus: cx.focus_handle(),
            _theme: cx.observe_global::<Theme>(|_, cx| cx.notify()),
        }
    }

    pub fn set_window_handle(&mut self, handle: AnyWindowHandle) {
        self.window_handle = handle;
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.input_focus.clone()
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        crate::emoji_font::ensure_emoji_font_loaded(cx);
        if self.model.is_empty() {
            self.model.set_items(self.service.load_emojis());
        }
        let input = self.search_input.clone();
        let handle = self.window_handle;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                input.update(cx, |s, cx| {
                    s.set_value("", window, cx);
                    s.focus(window, cx);
                });
            });
        });
        self.model.reset();
        cx.notify();
    }

    pub fn category(&mut self, category: Option<&'static str>, cx: &mut Context<Self>) {
        self.model.set_category(category);
        cx.notify();
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.model.filtered.len() && self.model.selected != index {
            self.model.selected = index;
            cx.notify();
        }
    }

    pub fn navigate(&mut self, key: &str, cx: &mut Context<Self>) {
        let previous = self.model.selected;
        self.model.navigate(key);
        if previous != self.model.selected {
            cx.notify();
        }
    }

    pub fn copy_selected(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.model.selected_item() else {
            return;
        };
        let emoji = item.emoji.clone();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(emoji.clone()));
        let service = self.service.clone();
        services::spawn_blocking(move || service.copy_emoji(&emoji));
        cx.emit(CapsuleModuleEvent::Close);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;
        let control = modifiers.control || modifiers.platform;
        let shift = modifiers.shift;
        let query_empty = self.model.query.is_empty();

        if (key == "f4" && modifiers.alt) || key == "escape" {
            if key == "escape" && !query_empty {
                self.search_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.model.search(String::new());
                cx.notify();
            } else {
                cx.emit(CapsuleModuleEvent::Close);
            }
            cx.stop_propagation();
            return;
        }

        if key == "enter" {
            self.copy_selected(cx);
            cx.stop_propagation();
            return;
        }

        if (key == "up" || key == "down" || key == "pageup" || key == "pagedown")
            && !control
            && !shift
        {
            self.navigate(key, cx);
            cx.stop_propagation();
            return;
        }

        if (key == "left" || key == "right" || key == "home" || key == "end")
            && !control
            && !shift
            && query_empty
        {
            self.navigate(key, cx);
            cx.stop_propagation();
        }
    }
}

impl EventEmitter<CapsuleModuleEvent> for EmojiModule {}

impl CapsuleModule for EmojiModule {
    fn size(&self) -> Size<Pixels> {
        gpui::size(px(widgets::WIDTH), px(widgets::HEIGHT))
    }
}

impl Render for EmojiModule {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        widgets::render(self, cx)
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key_down))
    }
}
