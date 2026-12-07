mod input;

use std::time::Duration;

use gpui::{
    AnyWindowHandle, ColorExt, Context, Entity, EventEmitter, FocusHandle, Focusable as _,
    IntoElement, Pixels, Render, ScrollHandle, Size, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use services::{AppState, Application, LauncherService};
use ui::theme::Theme;

use super::{CapsuleModule, CapsuleModuleEvent, CapsuleModuleId};
use crate::island::widgets::launcher::{
    EMPTY_HEIGHT, ERROR_HEIGHT, LIST_PADDING_Y, ROW_GAP, module_size, next_list_selection,
    render_app_row, render_calculator_row, render_search,
};

pub struct LauncherModule {
    service: LauncherService,
    pub search_input: Entity<InputState>,
    _search_sub: Subscription,
    input_focus: FocusHandle,
    window_handle: AnyWindowHandle,
    pub(crate) query: String,
    apps: Vec<Application>,
    calculator: Option<String>,
    selected: usize,
    pub(crate) mouse_moved: bool,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    launch_error: Option<String>,
    launched: bool,
    _theme_subscription: Subscription,
    _watch_task: gpui::Task<()>,
}

impl LauncherModule {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let service = cx.global::<AppState>().launcher.clone();
        let apps = service.search("");
        let mut watch_receiver = service.subscribe();
        let watch_task = cx.spawn(async move |this, cx| {
            while let Ok(()) = watch_receiver.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.apps = this.service.search(&this.query);
                    cx.notify();
                });
            }
        });

        let placeholder = cx
            .try_global::<AppState>()
            .map(|s| s.language.get("launcher.search_placeholder"))
            .unwrap_or_else(|| "Buscar aplicaciones...".to_string());
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let input_focus = search_input.read(cx).focus_handle(cx);
        let search_sub = cx.subscribe(&search_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = state.read(cx).value().to_string();
                this.apply_query(query, cx);
            }
        });

        Self {
            service,
            search_input,
            _search_sub: search_sub,
            input_focus,
            window_handle: window.window_handle(),
            query: String::new(),
            apps,
            calculator: None,
            selected: 0,
            mouse_moved: false,
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            launch_error: None,
            launched: false,
            _theme_subscription: cx.observe_global::<Theme>(|_, cx| cx.notify()),
            _watch_task: watch_task,
        }
    }

    pub(crate) fn set_window_handle(&mut self, handle: AnyWindowHandle) {
        self.window_handle = handle;
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.input_focus.clone()
    }

    fn clear_search_deferred(&self, focus: bool, cx: &mut Context<Self>) {
        let input = self.search_input.clone();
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

    pub(super) fn apply_query(&mut self, query: String, cx: &mut Context<Self>) {
        let prev_size = self.size();
        self.calculator = services::launcher::calculator::evaluate(&query);
        self.apps = self.service.search(&query);
        self.query = query;
        self.selected = 0;
        self.launch_error = None;
        self.launched = false;
        self.scroll.scroll_to_item(0);
        if self.size() != prev_size {
            cx.emit(CapsuleModuleEvent::SizeChanged(CapsuleModuleId::Launcher));
        }
        cx.notify();
    }

    pub(crate) fn reset_search(&mut self, cx: &mut Context<Self>) {
        self.launched = false;
        self.clear_search_deferred(true, cx);
        self.apply_query(String::new(), cx);
        self.mouse_moved = false;

        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            if service.refresh().await.is_ok() {
                let _ = this.update(cx, |this, cx| {
                    if this.query.is_empty() {
                        this.apps = this.service.search("");
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn count(&self) -> usize {
        self.apps.len() + usize::from(self.calculator.is_some())
    }

    pub(crate) fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.count() && self.selected != index {
            self.selected = index;
            self.scroll.scroll_to_item(index);
            cx.notify();
        }
    }

    pub(super) fn navigate(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.mouse_moved = false;
        let next = next_list_selection(self.selected, self.count(), delta);
        self.select(next, cx);
    }

    pub(crate) fn activate_selected(&mut self, cx: &mut Context<Self>) {
        if self.launched || self.query.trim().is_empty() {
            return;
        }
        if self.selected == 0
            && let Some(result) = &self.calculator
        {
            self.launched = true;
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(result.clone()));
            cx.emit(CapsuleModuleEvent::Close);
            return;
        }
        let index = self
            .selected
            .saturating_sub(usize::from(self.calculator.is_some()));
        let Some(app) = self.apps.get(index).cloned() else {
            return;
        };
        if let Err(e) = app.launch() {
            services::log_error!("Launcher", "Failed to launch application: {:?}", e);
            let prev_size = self.size();
            self.launch_error = Some(
                cx.global::<AppState>()
                    .language
                    .get("launcher.launch_failed"),
            );
            if self.size() != prev_size {
                cx.emit(CapsuleModuleEvent::SizeChanged(CapsuleModuleId::Launcher));
            }
            cx.notify();
            return;
        }
        self.launched = true;
        cx.emit(CapsuleModuleEvent::Close);
    }
}

impl CapsuleModule for LauncherModule {
    fn size(&self) -> Size<Pixels> {
        module_size(
            !self.query.trim().is_empty(),
            self.count(),
            self.launch_error.is_some(),
        )
    }
}

impl EventEmitter<CapsuleModuleEvent> for LauncherModule {}

impl Render for LauncherModule {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>().clone();
        let state = cx.global::<AppState>();
        let duration = Duration::from_millis(state.config.get().ui.animation_duration_ms as u64);
        let no_apps = state.language.get("launcher.no_apps");
        let query_active = !self.query.trim().is_empty();

        let mut root = div()
            .id("launcher-module")
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme.font_family())
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_move(cx.listener(|this, _, _, _| {
                this.mouse_moved = true;
            }))
            .child(render_search(&self.search_input, &theme, cx));

        if query_active {
            let count = self.count();
            root = root.child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .flex_shrink_0()
                    .bg(theme.outline_variant().opacity(0.22)),
            );

            if count == 0 {
                root = root.child(
                    div()
                        .w_full()
                        .h(px(EMPTY_HEIGHT + LIST_PADDING_Y * 2.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(theme.foreground_muted())
                        .child(no_apps),
                );
            } else {
                let mut list = div()
                    .id("launcher-list")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .px(px(8.0))
                    .py(px(LIST_PADDING_Y))
                    .gap(px(ROW_GAP))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll);

                for index in 0..count {
                    if index == 0
                        && let Some(result) = &self.calculator
                    {
                        list = list.child(render_calculator_row(
                            result,
                            self.selected == index,
                            duration,
                            &theme,
                            cx,
                        ));
                    } else {
                        let app_index = index - usize::from(self.calculator.is_some());
                        list = list.child(render_app_row(
                            &self.apps[app_index],
                            index,
                            self.selected == index,
                            duration,
                            &theme,
                            cx,
                        ));
                    }
                }
                root = root.child(list);
            }

            if let Some(error) = &self.launch_error {
                root = root.child(
                    div()
                        .w_full()
                        .h(px(ERROR_HEIGHT))
                        .px(px(16.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .text_size(px(11.0))
                        .text_color(theme.red())
                        .child(error.clone()),
                );
            }
        }

        root
    }
}
