use std::time::Duration;

use chrono::Local;
use gpui::{
    Context, EventEmitter, IntoElement, Pixels, Render, Size, Subscription, Task, Window, div,
    prelude::*, px,
};
use services::AppState;
use ui::theme::Theme;

use super::{CapsuleModule, CapsuleModuleEvent, CapsuleModuleId};
use crate::island::widgets::default::{
    GAP, PADDING, StatusSnapshot, WorkspaceKey, module_size, render_clock, render_status,
    render_workspaces, workspace_keys,
};

pub struct DefaultModule {
    time: String,
    keys: [WorkspaceKey; 6],
    special: bool,
    status: StatusSnapshot,
    height: f32,
    animation_duration: Duration,
    _theme_subscription: Subscription,
    _refresh_task: Task<()>,
    _workspace_task: Task<()>,
    workspace_service_task: tokio::task::JoinHandle<()>,
}

impl DefaultModule {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<AppState>();
        let compositor = state.compositor.clone();
        let initial = compositor.get_workspace();
        let config = state.config.get();
        let status = StatusSnapshot::new(&state.network.get_status(), state.power.get_battery());
        let height = config.ui.idle_height;
        let animation_duration = Duration::from_millis(config.ui.animation_duration_ms as u64);
        let mut changes = compositor.on_change_workspace();
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let workspace_service_task = services::spawn_tokio(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut last_current = compositor.get_workspace();
            let mut last_workspaces = compositor.get_workspaces();
            let _ = sender.send((last_current.clone(), last_workspaces.clone()));

            loop {
                let mut should_send = false;
                tokio::select! {
                    change = changes.recv() => {
                        match change {
                            Ok(ws) => {
                                last_current = ws;
                                last_workspaces = compositor.get_workspaces();
                                should_send = true;
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                last_current = compositor.get_workspace();
                                last_workspaces = compositor.get_workspaces();
                                should_send = true;
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                                tokio::time::sleep(Duration::from_millis(500)).await;
                                changes = compositor.on_change_workspace();
                                last_current = compositor.get_workspace();
                                last_workspaces = compositor.get_workspaces();
                                should_send = true;
                            }
                        }
                    }
                    _ = interval.tick() => {
                        let current = compositor.get_workspace();
                        let workspaces = compositor.get_workspaces();
                        if current != last_current || workspaces != last_workspaces {
                            last_current = current;
                            last_workspaces = workspaces;
                            should_send = true;
                        }
                    }
                }

                if should_send
                    && sender
                        .send((last_current.clone(), last_workspaces.clone()))
                        .is_err()
                {
                    break;
                }
            }
        });

        let workspace_task = cx.spawn(async move |this, cx| {
            while let Some((current, workspaces)) = receiver.recv().await {
                let keys = workspace_keys(&current, &workspaces);
                if this
                    .update(cx, |module: &mut Self, cx| {
                        if module.keys != keys || module.special != current.is_special {
                            module.keys = keys;
                            module.special = current.is_special;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        let (trigger_tx, mut trigger_rx) = tokio::sync::mpsc::channel::<()>(1);
        let service_state = state.clone();
        services::spawn_tokio(async move {
            let mut net_rx = service_state.network.subscribe();
            let mut pwr_rx = service_state.power.subscribe_battery();
            let mut cfg_rx = service_state.config.subscribe();
            let mut last_time = Local::now()
                .format(service_state.config.get().ui.clock_format())
                .to_string();
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            interval.reset();

            loop {
                let mut should_send = true;
                tokio::select! {
                    _ = trigger_tx.closed() => break,
                    res = net_rx.changed() => { if res.is_err() { break; } }
                    res = pwr_rx.changed() => { if res.is_err() { break; } }
                    change = cfg_rx.recv() => {
                        if matches!(change, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                            cfg_rx = service_state.config.subscribe();
                        }
                    }
                    _ = interval.tick() => {
                        let now_time = Local::now()
                            .format(service_state.config.get().ui.clock_format())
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

        let refresh_task = cx.spawn(async move |this, cx| {
            while trigger_rx.recv().await.is_some() {
                if this
                    .update(cx, |module: &mut Self, cx| {
                        let state = cx.global::<AppState>();
                        let current_ws = state.compositor.get_workspace();
                        let status = StatusSnapshot::new(
                            &state.network.get_status(),
                            state.power.get_battery(),
                        );
                        let config = state.config.get();
                        let height = config.ui.idle_height;
                        let duration =
                            Duration::from_millis(config.ui.animation_duration_ms as u64);
                        let time = Local::now().format(config.ui.clock_format()).to_string();
                        let resized = module.height != height;
                        let mut changed = resized
                            || module.animation_duration != duration
                            || module.status != status
                            || module.time != time;
                        let active_number = if current_ws.is_special {
                            0
                        } else {
                            current_ws.num.max(1)
                        };
                        let active_matches = module.keys.iter().enumerate().any(|(i, k)| {
                            k.active
                                && (i as i32 + 1 == active_number || (i == 5 && active_number > 6))
                        });
                        if (!current_ws.is_special && !active_matches)
                            || module.special != current_ws.is_special
                        {
                            for (index, key) in module.keys.iter_mut().enumerate() {
                                let number = index as i32 + 1;
                                key.active = !current_ws.is_special
                                    && (current_ws.num.max(1) == number
                                        || (index == 5 && current_ws.num > 6));
                                if key.active {
                                    key.id = Some(current_ws.id);
                                }
                            }
                            module.special = current_ws.is_special;
                            changed = true;
                        }
                        module.height = height;
                        module.animation_duration = duration;
                        module.time = time;
                        module.status = status;
                        if resized {
                            cx.emit(CapsuleModuleEvent::SizeChanged(CapsuleModuleId::Default));
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        let time = Local::now()
            .format(state.config.get().ui.clock_format())
            .to_string();
        let theme_subscription = cx.observe_global::<Theme>(|_, cx| cx.notify());
        Self {
            _theme_subscription: theme_subscription,
            time,
            keys: workspace_keys(&initial, &[]),
            special: initial.is_special,
            status,
            height,
            animation_duration,
            _refresh_task: refresh_task,
            _workspace_task: workspace_task,
            workspace_service_task,
        }
    }
}

impl Drop for DefaultModule {
    fn drop(&mut self) {
        self.workspace_service_task.abort();
    }
}

impl CapsuleModule for DefaultModule {
    fn size(&self) -> Size<Pixels> {
        module_size(self.height)
    }
}

impl EventEmitter<CapsuleModuleEvent> for DefaultModule {}

impl Render for DefaultModule {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>().clone();
        div()
            .id("default-module")
            .size_full()
            .flex()
            .items_center()
            .font_family(theme.font_family())
            .px(px(PADDING))
            .gap(px(GAP))
            .child(render_workspaces(
                &self.keys,
                self.special,
                self.animation_duration,
                &theme,
                cx,
            ))
            .child(
                div()
                    .id("expand-default")
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(CapsuleModuleEvent::Open(CapsuleModuleId::DefaultExpanded));
                    }))
                    .child(render_clock(&self.time, &theme)),
            )
            .child(render_status(&self.status, &theme))
    }
}
