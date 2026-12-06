use std::{path::PathBuf, time::Duration};

use chrono::{Datelike, Local};
use gpui::{
    Context, EventEmitter, FocusHandle, IntoElement, Pixels, Render, Size, Subscription, Task,
    Window, prelude::*,
};
use services::{AppState, MediaTrack, NotificationStore};
use ui::theme::Theme;

use super::{CapsuleModule, CapsuleModuleEvent};
use crate::island::widgets::{
    default::{StatusSnapshot, WorkspaceKey, workspace_keys},
    default_expanded as widgets,
};

#[derive(PartialEq)]
pub(crate) struct Snapshot {
    pub time: String,
    pub date: String,
    pub application: String,
    pub icon: Option<PathBuf>,
    pub keys: [WorkspaceKey; 6],
    pub special: bool,
    pub status: StatusSnapshot,
    pub track: Option<MediaTrack>,
    pub notifications: usize,
    pub dnd: bool,
}

impl Snapshot {
    fn read(state: &AppState, application: Option<&str>) -> Self {
        let workspace = state.compositor.get_workspace();
        let apps = state.launcher.get_apps();
        let app = application.and_then(|name| {
            apps.iter().find(|app| {
                app.id
                    .trim_end_matches(".desktop")
                    .eq_ignore_ascii_case(name)
                    || app.name.eq_ignore_ascii_case(name)
                    || app
                        .icon_name
                        .as_deref()
                        .is_some_and(|icon| icon.eq_ignore_ascii_case(name))
            })
        });
        let players = state.mpris.get_all_players();
        let track = players
            .iter()
            .find(|track| track.has_media && track.is_playing)
            .or_else(|| players.iter().find(|track| track.has_media))
            .cloned();
        let now = Local::now();
        let days = state.language.get_list("datetime.days");
        let months = state.language.get_list("datetime.months");
        let short = |value: Option<&String>| {
            value
                .map(|text| text.chars().take(3).collect::<String>())
                .unwrap_or_default()
        };
        let date = format!(
            "{}, {} {}",
            short(days.get(now.weekday().num_days_from_monday() as usize)),
            short(months.get(now.month0() as usize)),
            now.day()
        );
        Self {
            time: now.format(state.config.get().ui.clock_format()).to_string(),
            date,
            application: app
                .map(|app| app.name.clone())
                .or_else(|| application.map(str::to_owned))
                .unwrap_or_else(|| workspace.name.clone()),
            icon: app.and_then(|app| app.icon_path.clone()),
            keys: workspace_keys(&workspace, &state.compositor.get_workspaces()),
            special: workspace.is_special,
            status: StatusSnapshot::new(&state.network.get_status(), state.power.get_battery()),
            track,
            notifications: NotificationStore::global().get_all_notifications().len(),
            dnd: NotificationStore::global().is_dnd_enabled(),
        }
    }
}

pub(crate) struct DefaultExpandedModule {
    pub snapshot: Snapshot,
    pub audio_levels: [f32; 12],
    audio_worker: Option<tokio::task::JoinHandle<()>>,
    audio_updates: Option<Task<()>>,
    focus: FocusHandle,
    refresh: Option<Task<()>>,
    _theme: Subscription,
}

impl DefaultExpandedModule {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            snapshot: Snapshot::read(cx.global::<AppState>(), None),
            audio_levels: [0.0; 12],
            audio_worker: None,
            audio_updates: None,
            focus: cx.focus_handle(),
            refresh: None,
            _theme: cx.observe_global::<Theme>(|_, cx| cx.notify()),
        }
    }

    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if !active {
            self.refresh = None;
            self.stop_visualizer();
        } else if self.refresh.is_none() {
            self.snapshot = Snapshot::read(cx.global::<AppState>(), None);
            let state = cx.global::<AppState>().clone();
            let (trigger_tx, mut trigger_rx) = tokio::sync::mpsc::channel::<()>(1);
            let worker_state = state.clone();
            services::spawn_tokio(async move {
                let mut win_rx = worker_state.compositor.subscribe_active_window();
                let mut mpris_rx = worker_state.mpris.subscribe_players();
                let mut net_rx = worker_state.network.subscribe();
                let mut pwr_rx = worker_state.power.subscribe_battery();
                let mut notif_rx = NotificationStore::global().subscribe();
                let mut cfg_rx = worker_state.config.subscribe();
                let mut last_time = Local::now()
                    .format(worker_state.config.get().ui.clock_format())
                    .to_string();
                let mut fallback = tokio::time::interval(Duration::from_secs(1));
                fallback.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                fallback.reset();

                // Emit initial snapshot resolution including focused application.
                let _ = trigger_tx.try_send(());

                loop {
                    let mut should_send = true;
                    tokio::select! {
                        _ = trigger_tx.closed() => break,
                        res = win_rx.changed() => { if res.is_err() { break; } }
                        res = mpris_rx.changed() => { if res.is_err() { break; } }
                        res = net_rx.changed() => { if res.is_err() { break; } }
                        res = pwr_rx.changed() => { if res.is_err() { break; } }
                        res = notif_rx.changed() => { if res.is_err() { break; } }
                        change = cfg_rx.recv() => {
                            if matches!(change, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                cfg_rx = worker_state.config.subscribe();
                            }
                        }
                        _ = fallback.tick() => {
                            let now_time = Local::now()
                                .format(worker_state.config.get().ui.clock_format())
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

            self.refresh = Some(cx.spawn(async move |this, cx| {
                while trigger_rx.recv().await.is_some() {
                    let compositor = state.compositor.clone();
                    let application =
                        services::spawn_tokio(
                            async move { compositor.focused_application().await },
                        )
                        .await
                        .ok()
                        .flatten();
                    if this
                        .update(cx, |module, cx| {
                            let next = Snapshot::read(&state, application.as_deref());
                            if next != module.snapshot {
                                module.snapshot = next;
                                cx.notify();
                            }
                            module.sync_visualizer(cx);
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }));
            cx.notify();
        }
    }

    fn stop_visualizer(&mut self) {
        if let Some(worker) = self.audio_worker.take() {
            worker.abort();
        }
        self.audio_updates = None;
        self.audio_levels = [0.0; 12];
    }

    fn sync_visualizer(&mut self, cx: &mut Context<Self>) {
        if !self
            .snapshot
            .track
            .as_ref()
            .is_some_and(|track| track.is_playing)
        {
            if self.audio_worker.is_some() {
                self.stop_visualizer();
                cx.notify();
            }
            return;
        }
        if self.audio_worker.is_some() {
            return;
        }
        let (sender, mut receiver) = tokio::sync::watch::channel([0.0; 12]);
        self.audio_worker = Some(services::spawn_tokio(
            services::SystemService::monitor_audio_levels(sender),
        ));
        self.audio_updates = Some(cx.spawn(async move |this, cx| {
            while receiver.changed().await.is_ok() {
                let levels = *receiver.borrow_and_update();
                if this
                    .update(cx, |module, cx| {
                        if module.audio_levels != levels {
                            module.audio_levels = levels;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub fn toggle_playback(&self) {
        if let Some(track) = &self.snapshot.track {
            let bus = track.bus_name.clone();
            services::spawn_tokio(async move {
                services::MprisService::play_pause_bus(&bus).await;
            });
        }
    }
}

impl Drop for DefaultExpandedModule {
    fn drop(&mut self) {
        self.stop_visualizer();
    }
}

impl EventEmitter<CapsuleModuleEvent> for DefaultExpandedModule {}
impl CapsuleModule for DefaultExpandedModule {
    fn size(&self) -> Size<Pixels> {
        gpui::size(gpui::px(widgets::WIDTH), gpui::px(widgets::HEIGHT))
    }
}
impl Render for DefaultExpandedModule {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        widgets::render(self, cx)
            .track_focus(&self.focus)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus, cx);
                }),
            )
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => cx.emit(CapsuleModuleEvent::Close),
                    "space" => this.toggle_playback(),
                    _ => {}
                }
            }))
    }
}
