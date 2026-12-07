pub mod ipc_handler;
pub mod popups;
pub mod shared_panel;
pub mod style;
pub mod widgets;
pub mod window_state;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use chrono::Local;
use gpui::prelude::*;
use gpui::{
    AnyWindowHandle, ColorExt, Context, FocusHandle, IntoElement, Pixels, Render, Subscription,
    Task, Window, div, px,
};
use services::{AppState, BarWidgetId, WorkspaceInfo};
use ui::theme::Theme;

fn bar_uses_resources(state: &AppState) -> bool {
    let cfg = state.config.get();
    let bar = &cfg.ui.bar;
    bar.left.contains(&BarWidgetId::Resources)
        || bar.center.contains(&BarWidgetId::Resources)
        || bar.right.contains(&BarWidgetId::Resources)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarLocation {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl BarLocation {
    pub fn is_horizontal(&self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

pub struct Bar {
    pub window_state: window_state::WindowState,
    pub location: BarLocation,
    pub height: Pixels,
    pub current_workspace: WorkspaceInfo,
    pub workspaces: Vec<WorkspaceInfo>,
    pub clock_center: Rc<Cell<Pixels>>,
    pub status_center: Rc<Cell<Pixels>>,
    pub shared_panel: shared_panel::SharedPanelManager,
    pub launcher: gpui::Entity<popups::launcher::BarLauncher>,
    pub polkit: gpui::Entity<popups::polkit::BarPolkit>,
    pub focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
    _reactive_task: Option<Task<()>>,
    _usage_lease: Option<services::UsageLease>,
    _config_task: Option<Task<()>>,
    _workspace_task: Option<Task<()>>,
    _polkit_task: Option<Task<()>>,
    _notification_task: Option<Task<()>>,
}

impl Bar {
    pub fn sync_usage_lease(&mut self, cx: &gpui::App) {
        let Some(state) = cx.try_global::<AppState>() else {
            self._usage_lease = None;
            return;
        };
        if bar_uses_resources(state) {
            if self._usage_lease.is_none() {
                self._usage_lease = Some(state.system.acquire_usage_lease());
            }
        } else {
            self._usage_lease = None;
        }
    }

    pub fn new(
        location: BarLocation,
        window_handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let sub = cx.observe_global::<Theme>(|_, cx| cx.notify());

        let (cur_ws, all_ws) = if let Some(state) = cx.try_global::<AppState>() {
            (
                state.compositor.get_workspace(),
                state.compositor.get_workspaces(),
            )
        } else {
            (WorkspaceInfo::default(), Vec::new())
        };

        let usage_lease = cx
            .try_global::<AppState>()
            .filter(|state| bar_uses_resources(state))
            .map(|state| state.system.acquire_usage_lease());

        let reactive_task = if let Some(state) = cx.try_global::<AppState>().cloned() {
            let (trigger_tx, mut trigger_rx) = tokio::sync::mpsc::channel::<()>(1);
            services::spawn_tokio(async move {
                let mut sys_rx = state.system.subscribe_status();
                let mut usage_rx = state.system.subscribe_usage();
                let mut net_rx = state.network.subscribe();
                let mut pwr_rx = state.power.subscribe_battery();
                let mut mpris_rx = state.mpris.subscribe_players();
                let mut tray_rx = state.sni_host.subscribe_items();
                let mut weather_rx = state.weather.subscribe();
                let mut win_rx = state.compositor.subscribe_active_window();
                let mut kbd_rx = state.compositor.subscribe_keyboard_layout();
                let mut rec_rx = state.record.subscribe_status_watch();
                let mut last_time = Local::now()
                    .format(state.config.get().ui.clock_format())
                    .to_string();
                let mut clock_tick = tokio::time::interval(Duration::from_secs(1));
                clock_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                clock_tick.reset();

                loop {
                    let mut should_send = true;
                    tokio::select! {
                        _ = trigger_tx.closed() => break,
                        res = sys_rx.changed() => { if res.is_err() { break; } }
                        res = usage_rx.changed() => { if res.is_err() { break; } }
                        res = net_rx.changed() => { if res.is_err() { break; } }
                        res = pwr_rx.changed() => { if res.is_err() { break; } }
                        res = mpris_rx.changed() => { if res.is_err() { break; } }
                        res = tray_rx.changed() => { if res.is_err() { break; } }
                        res = weather_rx.changed() => { if res.is_err() { break; } }
                        res = win_rx.changed() => { if res.is_err() { break; } }
                        res = kbd_rx.changed() => { if res.is_err() { break; } }
                        res = rec_rx.changed() => { if res.is_err() { break; } }
                        _ = clock_tick.tick() => {
                            let now_time = Local::now()
                                .format(state.config.get().ui.clock_format())
                                .to_string();
                            if now_time != last_time {
                                last_time = now_time;
                            } else {
                                should_send = false;
                            }
                        }
                    }
                    if should_send && trigger_tx.try_send(()).is_err() && trigger_tx.is_closed() {
                        break;
                    }
                }
            });
            Some(cx.spawn(async move |this, cx| {
                while trigger_rx.recv().await.is_some() {
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }))
        } else {
            Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }))
        };

        let config_task = if cx.has_global::<AppState>() {
            let mut rx = cx.global::<AppState>().config.subscribe();
            Some(cx.spawn(async move |this, cx| {
                while rx.recv().await.is_ok() {
                    if this
                        .update(cx, |bar, cx| {
                            bar.sync_usage_lease(cx);
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }))
        } else {
            None
        };

        let workspace_task = if cx.has_global::<AppState>() {
            let compositor = cx.global::<AppState>().compositor.clone();
            let mut ws_changes = compositor.on_change_workspace();
            Some(cx.spawn(async move |this, cx| {
                while let Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) =
                    ws_changes.recv().await
                {
                    let cur = compositor.get_workspace();
                    let all = compositor.get_workspaces();
                    if this
                        .update(cx, |bar, cx| {
                            bar.current_workspace = cur;
                            bar.workspaces = all;
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }))
        } else {
            None
        };

        let polkit_task = if cx.has_global::<AppState>() {
            let service = cx.global::<AppState>().polkit.clone();
            let bar_window = window_handle.downcast::<Bar>();
            Some(cx.spawn(async move |_this, cx| {
                loop {
                    service.wait_for_change().await;
                    if let Some(bar_window) = bar_window {
                        cx.update(|app| {
                            let _ = bar_window.update(app, |bar, window, cx| {
                                bar.check_polkit_requests(window, cx);
                            });
                        });
                    }
                }
            }))
        } else {
            None
        };

        let mut notif_rx = services::NotificationStore::global().subscribe();
        let bar_window = window_handle.downcast::<Bar>();
        let notification_task = Some(cx.spawn(async move |_this, cx| {
            while notif_rx.changed().await.is_ok() {
                if let Some(bar_window) = bar_window {
                    cx.update(|app| {
                        let _ = bar_window.update(app, |bar, window, cx| {
                            bar.handle_notification_store_change(window, cx);
                        });
                    });
                }
            }
        }));

        let focus_handle = cx.focus_handle();
        let launcher = cx.new(|cx| popups::launcher::BarLauncher::new(window, cx));
        let polkit = cx.new(|cx| popups::polkit::BarPolkit::new(window, cx));
        let shared_panel = shared_panel::SharedPanelManager::new(window, cx);

        let mut subscriptions = vec![sub];
        subscriptions.extend(shared_panel.subscribe(cx));
        subscriptions.push(
            cx.subscribe(&launcher, |bar, _, event: &popups::PopupEvent, cx| {
                bar.handle_popup_event(*event, cx);
            }),
        );
        subscriptions.push(
            cx.subscribe(&polkit, |bar, _, event: &popups::PopupEvent, cx| {
                bar.handle_popup_event(*event, cx);
            }),
        );

        let bar_window = window_handle.downcast::<Bar>();
        cx.defer(move |cx| {
            if let Some(bar_window) = bar_window {
                let _ = bar_window.update(cx, |bar, window, cx| {
                    bar.sync_window_state(window, cx);
                    bar.check_polkit_requests(window, cx);
                });
            }
        });

        Self {
            window_state: window_state::WindowState::new(window_handle, px(style::BAR_HEIGHT)),
            location,
            height: px(style::BAR_HEIGHT),
            current_workspace: cur_ws,
            workspaces: all_ws,
            clock_center: Rc::new(Cell::new(px(0.0))),
            status_center: Rc::new(Cell::new(px(0.0))),
            shared_panel,
            launcher,
            polkit,
            focus_handle,
            _subscriptions: subscriptions,
            _reactive_task: reactive_task,
            _usage_lease: usage_lease,
            _config_task: config_task,
            _workspace_task: workspace_task,
            _polkit_task: polkit_task,
            _notification_task: notification_task,
        }
    }

    pub fn sync_window_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_state.sync_window(
            &self.shared_panel,
            &self.launcher,
            &self.polkit,
            &self.focus_handle,
            window,
            cx,
        );
    }

    pub fn queue_animation_frame(&self, window: &Window, cx: &Context<Self>) {
        window_state::WindowState::queue_animation_frame(
            window,
            cx.entity().downgrade(),
            &self.window_state.animation_frame_pending,
        );
    }

    pub fn queue_animation_frame_checked(&self, window: &Window, cx: &Context<Self>) {
        window_state::WindowState::queue_animation_frame_checked(
            window,
            cx.entity().downgrade(),
            &self.window_state.animation_frame_pending,
        );
    }

    pub fn open_shared_panel(
        &mut self,
        module: shared_panel::SharedPanelModule,
        anchor_x: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.launcher.read(cx).is_open() {
            self.launcher.update(cx, |l, cx| l.close(cx));
        }
        self.shared_panel.open(module, anchor_x, window, cx);
        self.sync_window_state(window, cx);
        self.queue_animation_frame(window, cx);
        cx.notify();
    }

    pub fn close_shared_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shared_panel.request_close(cx);
        self.sync_window_state(window, cx);
        self.queue_animation_frame(window, cx);
        cx.notify();
    }

    pub fn toggle_shared_panel(
        &mut self,
        module: shared_panel::SharedPanelModule,
        anchor_x: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shared_panel.is_open() && self.shared_panel.active_module == Some(module) {
            self.close_shared_panel(window, cx);
        } else {
            self.open_shared_panel(module, anchor_x, window, cx);
        }
    }

    pub fn open_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shared_panel.is_open() {
            self.close_shared_panel(window, cx);
        }
        self.launcher.update(cx, |l, cx| l.open(cx));
        self.sync_window_state(window, cx);
        self.queue_animation_frame(window, cx);
        cx.notify();
    }

    pub fn close_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.launcher.update(cx, |l, cx| l.close(cx));
        self.sync_window_state(window, cx);
        self.queue_animation_frame(window, cx);
        cx.notify();
    }

    pub fn toggle_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.launcher.read(cx).is_open() {
            self.close_launcher(window, cx);
        } else {
            self.open_launcher(window, cx);
        }
    }

    pub fn check_polkit_requests(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_request = self.polkit.read(cx).request.is_some();
        let has_new = self.polkit.update(cx, |p, cx| p.process_requests(cx));
        if has_new || (!had_request && self.polkit.read(cx).request.is_some()) {
            if self.shared_panel.is_open() {
                self.close_shared_panel(window, cx);
            }
            if self.launcher.read(cx).is_open() {
                self.close_launcher(window, cx);
            }
            self.polkit.update(cx, |p, cx| p.open(cx));
            self.sync_window_state(window, cx);
            self.queue_animation_frame(window, cx);
            cx.notify();
        }
    }

    pub fn close_polkit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.polkit.update(cx, |p, cx| p.close(cx));
        self.sync_window_state(window, cx);
        self.queue_animation_frame(window, cx);
        cx.notify();
    }

    pub fn toggle_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.clock_center.get() > px(0.0) {
            self.clock_center.get()
        } else {
            self.window_state.screen_width / 2.0
        };
        self.toggle_shared_panel(
            shared_panel::SharedPanelModule::Calendar,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn show_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.clock_center.get() > px(0.0) {
            self.clock_center.get()
        } else {
            self.window_state.screen_width / 2.0
        };
        self.open_shared_panel(
            shared_panel::SharedPanelModule::Calendar,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn toggle_dashboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.status_center.get() > px(0.0) {
            self.status_center.get()
        } else {
            self.window_state.screen_width - px(240.0)
        };
        self.toggle_shared_panel(
            shared_panel::SharedPanelModule::Dashboard,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn show_dashboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.status_center.get() > px(0.0) {
            self.status_center.get()
        } else {
            self.window_state.screen_width - px(240.0)
        };
        self.open_shared_panel(
            shared_panel::SharedPanelModule::Dashboard,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn toggle_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = self.window_state.screen_width / 2.0;
        self.toggle_shared_panel(
            shared_panel::SharedPanelModule::Clipboard,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn show_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = self.window_state.screen_width / 2.0;
        self.open_shared_panel(
            shared_panel::SharedPanelModule::Clipboard,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn toggle_emoji(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = self.window_state.screen_width / 2.0;
        self.toggle_shared_panel(shared_panel::SharedPanelModule::Emoji, anchor_x, window, cx);
    }

    pub fn show_emoji(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = self.window_state.screen_width / 2.0;
        self.open_shared_panel(shared_panel::SharedPanelModule::Emoji, anchor_x, window, cx);
    }

    pub fn toggle_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.status_center.get() > px(0.0) {
            self.status_center.get()
        } else {
            self.window_state.screen_width - px(200.0)
        };
        self.toggle_shared_panel(
            shared_panel::SharedPanelModule::Record,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn show_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor_x = if self.status_center.get() > px(0.0) {
            self.status_center.get()
        } else {
            self.window_state.screen_width - px(200.0)
        };
        self.open_shared_panel(
            shared_panel::SharedPanelModule::Record,
            anchor_x,
            window,
            cx,
        );
    }

    pub fn handle_shared_panel_event(
        &mut self,
        event: shared_panel::SharedPanelEvent,
        cx: &mut Context<Self>,
    ) {
        let bar_window = self.window_state.handle.downcast::<Bar>();
        if let Some(bar_window) = bar_window {
            cx.defer(move |app| {
                let _ = bar_window.update(app, |bar, window, cx| match event {
                    shared_panel::SharedPanelEvent::Close => {
                        bar.close_shared_panel(window, cx);
                    }
                    shared_panel::SharedPanelEvent::Open { id, anchor_x } => {
                        let default_anchor = bar.window_state.screen_width / 2.0;
                        let target = anchor_x.unwrap_or(default_anchor);
                        bar.open_shared_panel(id, target, window, cx);
                    }
                    shared_panel::SharedPanelEvent::SyncWindow
                    | shared_panel::SharedPanelEvent::SizeChanged(_)
                    | shared_panel::SharedPanelEvent::NotificationChanged => {
                        bar.sync_window_state(window, cx);
                        bar.queue_animation_frame(window, cx);
                    }
                });
            });
        }
    }

    pub fn handle_popup_event(&mut self, event: popups::PopupEvent, cx: &mut Context<Self>) {
        let bar_window = self.window_state.handle.downcast::<Bar>();
        if let Some(bar_window) = bar_window {
            cx.defer(move |app| {
                let _ = bar_window.update(app, |bar, window, cx| match event {
                    popups::PopupEvent::Open | popups::PopupEvent::Close => {
                        bar.sync_window_state(window, cx);
                        bar.queue_animation_frame(window, cx);
                    }
                    popups::PopupEvent::SyncWindow => {
                        bar.sync_window_state(window, cx);
                    }
                    popups::PopupEvent::RequestAnimationFrame => {
                        bar.queue_animation_frame(window, cx);
                    }
                });
            });
        }
    }

    fn handle_notification_store_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = services::NotificationStore::global();
        let latest = store.get_latest_active_notification();
        if let Some(item) = latest {
            let item_id = item.id;
            let current_module = self.shared_panel.active_module;
            let is_popup = matches!(
                current_module,
                Some(shared_panel::SharedPanelModule::NotificationPopup(_))
            );
            if (!self.shared_panel.is_open() || is_popup)
                && current_module
                    != Some(shared_panel::SharedPanelModule::NotificationPopup(item_id))
            {
                let anchor_x = if self.status_center.get() > px(0.0) {
                    self.status_center.get()
                } else {
                    self.window_state.screen_width - px(220.0)
                };
                self.open_shared_panel(
                    shared_panel::SharedPanelModule::NotificationPopup(item_id),
                    anchor_x,
                    window,
                    cx,
                );
            }
        } else if let Some(shared_panel::SharedPanelModule::NotificationPopup(_)) =
            self.shared_panel.active_module
        {
            self.close_shared_panel(window, cx);
        }
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>().clone();
        let is_horizontal = self.location.is_horizontal();

        let bar_config = if let Some(state) = cx.try_global::<AppState>() {
            state.config.get().ui.bar.clone()
        } else {
            services::BarConfig::default()
        };

        let border_color = style::border(&theme).opacity(0.35);

        let mut bar = div()
            .id("capsule-bar")
            .relative()
            .font_family(theme.font_family())
            .text_color(style::text(&theme))
            .bg(style::background(&theme))
            .flex()
            .items_center();

        if is_horizontal {
            bar = bar
                .w_full()
                .h(self.height)
                .px(px(style::BAR_PADDING_H))
                .py(px(style::BAR_PADDING_V));

            if self.location == BarLocation::Bottom {
                bar = bar.border_t_1().border_color(border_color);
            }
        } else {
            bar = bar
                .h_full()
                .w(self.height)
                .flex_col()
                .px(px(style::BAR_PADDING_V))
                .py(px(style::BAR_PADDING_H));

            match self.location {
                BarLocation::Left => {
                    bar = bar
                        .border_r_1()
                        .border_color(style::border(&theme).opacity(0.4));
                }
                BarLocation::Right => {
                    bar = bar
                        .border_l_1()
                        .border_color(style::border(&theme).opacity(0.4));
                }
                _ => {}
            }
        }

        let total_widgets =
            bar_config.left.len() + bar_config.center.len() + bar_config.right.len();
        let max_zone = bar_config
            .left
            .len()
            .max(bar_config.center.len())
            .max(bar_config.right.len());
        let bar_gap = if max_zone >= 6 || total_widgets >= 12 {
            3.0
        } else if max_zone >= 4 || total_widgets >= 8 {
            5.0
        } else {
            style::GAP
        };

        let mut left = div().id("bar-left").flex().items_center().gap(px(bar_gap));
        if !is_horizontal {
            left = left.flex_col();
        }
        for &widget_id in &bar_config.left {
            left = left.child(widgets::render_widget(
                widget_id,
                &self.current_workspace,
                &self.workspaces,
                &self.clock_center,
                &self.status_center,
                &theme,
                cx,
            ));
        }

        let mut center = div()
            .id("bar-center")
            .flex()
            .items_center()
            .gap(px(bar_gap));
        if !is_horizontal {
            center = center.flex_col();
        }
        for &widget_id in &bar_config.center {
            center = center.child(widgets::render_widget(
                widget_id,
                &self.current_workspace,
                &self.workspaces,
                &self.clock_center,
                &self.status_center,
                &theme,
                cx,
            ));
        }

        let mut right = div().id("bar-right").flex().items_center().gap(px(bar_gap));
        if !is_horizontal {
            right = right.flex_col();
        }
        for &widget_id in &bar_config.right {
            right = right.child(widgets::render_widget(
                widget_id,
                &self.current_workspace,
                &self.workspaces,
                &self.clock_center,
                &self.status_center,
                &theme,
                cx,
            ));
        }

        if is_horizontal {
            bar = bar
                .child(
                    div()
                        .id("bar-left-container")
                        .w(px(0.0))
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_start()
                        .child(left),
                )
                .child(
                    div()
                        .id("bar-center-container")
                        .flex_shrink_0()
                        .h_full()
                        .px(px(bar_gap))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(center),
                )
                .child(
                    div()
                        .id("bar-right-container")
                        .w(px(0.0))
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(right),
                );
        } else {
            bar = bar
                .child(
                    div()
                        .id("bar-left-container")
                        .h(px(0.0))
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_start()
                        .child(left),
                )
                .child(
                    div()
                        .id("bar-center-container")
                        .flex_shrink_0()
                        .w_full()
                        .py(px(bar_gap))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(center),
                )
                .child(
                    div()
                        .id("bar-right-container")
                        .h(px(0.0))
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_end()
                        .child(right),
                );
        }

        let viewport = window.viewport_size();
        let ear_radius = if bar_config.convex && is_horizontal {
            px(shared_panel::view::CONVEX_EAR_RADIUS)
        } else {
            px(0.0)
        };
        let border_start = ear_radius;
        let border_end = (viewport.width - ear_radius).max(border_start);

        if self.location == BarLocation::Top {
            bar = bar.child(shared_panel::view::render_bottom_border(
                self.shared_panel.animator.as_ref(),
                border_start,
                border_end,
                border_color,
            ));
        }

        let mut root = div()
            .id("capsule-bar-root")
            .size_full()
            .relative()
            .font_family(theme.font_family())
            .text_color(style::text(&theme))
            .track_focus(&self.focus_handle)
            .key_context("capsule-bar")
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if !this.focus_handle.is_focused(window) {
                    return;
                }
                if this.polkit.read(cx).is_open() {
                    this.polkit
                        .update(cx, |p, cx| p.handle_key_down(event, window, cx));
                    this.sync_window_state(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if this.launcher.read(cx).is_open() {
                    this.launcher
                        .update(cx, |l, cx| l.handle_key_down(event, window, cx));
                    this.sync_window_state(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if this.shared_panel.is_open() {
                    this.shared_panel.handle_key_down(event, window, cx);
                    this.sync_window_state(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(bar);

        if bar_config.convex && is_horizontal {
            let is_bottom = self.location == BarLocation::Bottom;
            let (left_ear, right_ear) = shared_panel::view::render_convex_ears(
                self.shared_panel.animator.as_ref(),
                viewport.width,
                self.height,
                is_bottom,
                &theme,
            );
            root = root.child(left_ear).child(right_ear);
        }

        if let Some(ref anim) = self.shared_panel.animator
            && let Some(current_view) = self.shared_panel.current()
        {
            let entity = cx.entity().downgrade();
            let (backdrop, panel) = shared_panel::view::render_panel_container(
                anim,
                self.height,
                current_view,
                &theme,
                move |_, window, cx| {
                    if let Some(strong) = entity.upgrade() {
                        strong.update(cx, |bar, cx| {
                            bar.close_shared_panel(window, cx);
                        });
                    }
                },
            );
            root = root.child(backdrop).child(panel);
        }

        if self.launcher.read(cx).is_visible() {
            root = root.child(self.launcher.clone());
        }

        if self.polkit.read(cx).is_visible() {
            root = root.child(self.polkit.clone());
        }

        root
    }
}
