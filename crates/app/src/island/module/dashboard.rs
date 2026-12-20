mod actions;
mod input;
mod navigation;

use super::{CapsuleModule, CapsuleModuleEvent};
use crate::island::widgets::dashboard::{self as widgets};
use chrono::Local;
use gpui::{
    AnyWindowHandle, Context, EventEmitter, FocusHandle, MouseButton, Pixels, Render, Size,
    Subscription, Task, Window, div, prelude::*, px,
};
use gpui_component::input::InputEvent;
use navigation::Navigation;
use services::{
    AppState, BatteryStatus, MediaTrack, NetworkStatus, NotificationItem, NotificationStore,
    SniItem, SystemStatus,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use ui::{theme::Theme, tracker::DimensionTracker};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub network: NetworkStatus,
    pub audio: SystemStatus,
    pub battery: Option<BatteryStatus>,
    pub players: Vec<MediaTrack>,
    pub notifications: Vec<NotificationItem>,
    pub tray: Vec<SniItem>,
    pub dnd: bool,
    pub date: String,
    pub month: (i32, u32),
    pub duration: Duration,
    pub current_wallpaper: Option<PathBuf>,
}

impl Snapshot {
    fn read(cx: &gpui::App) -> Self {
        let state = cx.global::<AppState>();
        Self {
            network: state.network.get_status(),
            audio: state.system.get_status(),
            battery: state.power.get_battery(),
            players: (*state.mpris.get_all_players()).clone(),
            notifications: NotificationStore::global().get_all_notifications(),
            tray: state.sni_host.get_items(),
            dnd: NotificationStore::global().is_dnd_enabled(),
            date: format_date(state),
            month: state.calendar.get_view_date(),
            duration: Duration::from_millis(state.config.get().ui.animation_duration_ms as u64),
            current_wallpaper: state.wallpaper.get_current(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) enum DashboardSubView {
    #[default]
    Home,
    Wifi,
    Bluetooth,
    Audio,
    Calendar,
    Tray {
        bus: String,
        path: String,
    },
}

pub(crate) struct DashboardModule {
    pub navigation: Navigation,
    pub view: DashboardSubView,
    pub overlay_view: Option<DashboardSubView>,
    pub overlay_progress: f32,
    overlay_anim_start: Option<Instant>,
    overlay_closing: bool,
    overlay_task: Option<Task<()>>,
    pub wave_phase: f32,
    pub snapshot_at: Instant,
    active: bool,
    _media_animation: Option<Task<()>>,
    pub snapshot: Snapshot,
    pub player_bus: Option<String>,
    pub pending: bool,
    pub volume_bounds: DimensionTracker,
    pub brightness_bounds: DimensionTracker,
    pub brightness_preview: Option<u32>,
    pub seek_bounds: DimensionTracker,
    dragging_volume: bool,
    dragging_brightness: bool,
    dragging_seek: bool,
    focus: FocusHandle,
    _password_sub: Subscription,
    _refresh: Option<Task<()>>,
    network_scan_lease: Option<services::NetworkScanLease>,
    _theme: Subscription,
    action_task: Option<Task<()>>,
}

impl DashboardModule {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let snapshot = Snapshot::read(cx);
        let placeholder = cx
            .try_global::<AppState>()
            .map(|s| s.language.get("quick_settings.password_placeholder"))
            .unwrap_or_else(|| "Contraseña".to_string());
        let navigation = Navigation::new(placeholder, window, cx);
        let password_sub = cx.subscribe(
            &navigation.password_input,
            |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.dispatch(
                        crate::island::widgets::dashboard::DashboardAction::ConnectWifi,
                        cx,
                    );
                }
            },
        );
        Self {
            view: DashboardSubView::Home,
            overlay_view: None,
            overlay_progress: 0.0,
            overlay_anim_start: None,
            overlay_closing: false,
            overlay_task: None,
            wave_phase: 0.0,
            snapshot_at: Instant::now(),
            active: false,
            _media_animation: None,
            player_bus: retain_player(None, &snapshot.players),
            snapshot,
            navigation,
            pending: false,
            volume_bounds: DimensionTracker::new(),
            brightness_bounds: DimensionTracker::new(),
            brightness_preview: None,
            seek_bounds: DimensionTracker::new(),
            dragging_volume: false,
            dragging_brightness: false,
            dragging_seek: false,
            focus: cx.focus_handle(),
            _password_sub: password_sub,
            _refresh: None,
            network_scan_lease: None,
            _theme: cx.observe_global::<Theme>(|_, cx| cx.notify()),
            action_task: None,
        }
    }

    pub(crate) fn set_window_handle(&mut self, handle: AnyWindowHandle) {
        self.navigation.set_window_handle(handle);
    }

    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active != active {
            self.active = active;
            if active {
                let state = cx.global::<AppState>().clone();
                self.network_scan_lease = Some(state.network.acquire_scan_lease());
                self.refresh_snapshot(cx);

                let (trigger_tx, mut trigger_rx) = tokio::sync::mpsc::channel::<()>(1);
                services::spawn_tokio(async move {
                    let mut net_rx = state.network.subscribe();
                    let mut sys_rx = state.system.subscribe_status();
                    let mut pwr_rx = state.power.subscribe_battery();
                    let mut mpris_rx = state.mpris.subscribe_players();
                    let mut tray_rx = state.sni_host.subscribe_items();
                    let mut notif_rx = NotificationStore::global().subscribe();
                    let mut cfg_rx = state.config.subscribe();
                    let mut fallback = tokio::time::interval(Duration::from_secs(1));
                    fallback.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                    fallback.reset();

                    loop {
                        tokio::select! {
                            _ = trigger_tx.closed() => break,
                            res = net_rx.changed() => { if res.is_err() { break; } }
                            res = sys_rx.changed() => { if res.is_err() { break; } }
                            res = pwr_rx.changed() => { if res.is_err() { break; } }
                            res = mpris_rx.changed() => { if res.is_err() { break; } }
                            res = tray_rx.changed() => { if res.is_err() { break; } }
                            res = notif_rx.changed() => { if res.is_err() { break; } }
                            change = cfg_rx.recv() => {
                                if matches!(change, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                    cfg_rx = state.config.subscribe();
                                }
                            }
                            _ = fallback.tick() => {}
                        }
                        if trigger_tx.try_send(()).is_err() && trigger_tx.is_closed() {
                            break;
                        }
                    }
                });

                self._refresh = Some(cx.spawn(async move |this, cx| {
                    while trigger_rx.recv().await.is_some() {
                        if this
                            .update(cx, |module: &mut Self, cx| module.refresh_snapshot(cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                }));
            } else {
                self.network_scan_lease = None;
                self._refresh = None;
                self._media_animation = None;
                self.overlay_task = None;
            }
        }
    }

    pub(super) fn refresh_snapshot(&mut self, cx: &mut Context<Self>) {
        let next = Snapshot::read(cx);
        if next != self.snapshot {
            let size_changed = snapshot_size_changed(&self.snapshot, &next);
            self.player_bus = retain_player(self.player_bus.as_deref(), &next.players);
            if self
                .navigation
                .selected_ssid
                .as_ref()
                .is_some_and(|ssid| *ssid == next.network.wifi_ssid)
            {
                self.navigation.reset(cx);
            }
            self.snapshot = next;
            self.snapshot_at = Instant::now();
            if size_changed {
                cx.emit(CapsuleModuleEvent::SizeChanged(
                    super::CapsuleModuleId::Dashboard,
                ));
            }
            cx.notify();
        }
        if !self.player().is_some_and(|player| player.is_playing) {
            self._media_animation = None;
        } else if self.active && self._media_animation.is_none() {
            let epoch = Instant::now();
            let compositor = cx.global::<AppState>().compositor.clone();
            self._media_animation = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(
                            compositor
                                .get_frame_duration()
                                .max(Duration::from_millis(16)),
                        )
                        .await;
                    let running = this.update(cx, |module: &mut Self, cx| {
                        if !module.active
                            || !module.player().is_some_and(|player| player.is_playing)
                        {
                            return false;
                        }
                        module.wave_phase = epoch.elapsed().as_secs_f32() * 3.0;
                        cx.notify();
                        true
                    });
                    if !matches!(running, Ok(true)) {
                        break;
                    }
                }
            }));
        }
    }

    pub(crate) fn open_subview(&mut self, view: DashboardSubView, cx: &mut Context<Self>) {
        if view == DashboardSubView::Home {
            self.close_subview(cx);
            return;
        }
        if self.view == view && !self.overlay_closing {
            self.close_subview(cx);
            return;
        }
        self.view = view.clone();
        self.overlay_view = Some(view);
        self.overlay_closing = false;
        let reduced_motion = cx
            .try_global::<AppState>()
            .is_some_and(|s| s.config.get().ui.reduced_motion);
        if reduced_motion {
            self.overlay_progress = 1.0;
            self.overlay_anim_start = None;
            self.overlay_task = None;
            cx.notify();
            return;
        }
        self.overlay_progress = 0.0;
        self.overlay_anim_start = Some(Instant::now());
        self.spawn_overlay_animation(cx);
        cx.notify();
    }

    pub(crate) fn close_subview(&mut self, cx: &mut Context<Self>) {
        if self.view == DashboardSubView::Home && self.overlay_view.is_none() {
            return;
        }
        self.view = DashboardSubView::Home;
        self.navigation.reset(cx);
        let reduced_motion = cx
            .try_global::<AppState>()
            .is_some_and(|s| s.config.get().ui.reduced_motion);
        if reduced_motion {
            self.overlay_view = None;
            self.overlay_progress = 0.0;
            self.overlay_anim_start = None;
            self.overlay_closing = false;
            self.overlay_task = None;
            cx.notify();
            return;
        }
        self.overlay_closing = true;
        self.overlay_anim_start = Some(Instant::now());
        self.spawn_overlay_animation(cx);
        cx.notify();
    }

    fn advance_overlay(&mut self, now: Instant) -> bool {
        let Some(start) = self.overlay_anim_start else {
            return false;
        };
        let (progress, done) = step_overlay_progress(start, now, self.overlay_closing);
        self.overlay_progress = progress;
        if done {
            self.overlay_anim_start = None;
            if self.overlay_closing {
                self.overlay_view = None;
                self.overlay_closing = false;
            }
            return false;
        }
        true
    }

    fn spawn_overlay_animation(&mut self, cx: &mut Context<Self>) {
        let frame = cx
            .try_global::<AppState>()
            .map(|s| s.compositor.get_frame_duration())
            .unwrap_or(Duration::from_millis(16))
            .max(Duration::from_millis(16));
        self.overlay_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(frame).await;
                let running = this.update(cx, |module: &mut Self, cx| {
                    let active = module.advance_overlay(Instant::now());
                    if !active {
                        module.overlay_task = None;
                    }
                    cx.notify();
                    active
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        }));
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.view = DashboardSubView::Home;
        self.overlay_view = None;
        self.overlay_progress = 0.0;
        self.overlay_anim_start = None;
        self.overlay_closing = false;
        self.overlay_task = None;
        self.navigation.reset(cx);
        self.refresh_snapshot(cx);
        self.dragging_volume = false;
        self.dragging_brightness = false;
        self.brightness_preview = None;
        self.dragging_seek = false;
        cx.notify();
    }
    pub fn text(&self, key: &str, cx: &gpui::App) -> String {
        cx.global::<AppState>().language.get(key)
    }
    pub fn player(&self) -> Option<&MediaTrack> {
        self.player_bus
            .as_ref()
            .and_then(|bus| self.snapshot.players.iter().find(|p| p.bus_name == *bus))
    }
}

fn format_date(state: &AppState) -> String {
    use chrono::Datelike;
    let now = Local::now();
    let months = state.language.get_list("datetime.months");
    let month = months
        .get(now.month0() as usize)
        .cloned()
        .unwrap_or_else(|| now.month().to_string());
    let days = state.language.get_list("datetime.days");
    let weekday = days
        .get(now.weekday().num_days_from_monday() as usize)
        .cloned()
        .unwrap_or_else(|| now.weekday().to_string());
    let date = state
        .language
        .get("datetime.header_date_format")
        .replace("{weekday}", &weekday)
        .replace("{day}", &now.day().to_string())
        .replace("{month}", &month);
    format!(
        "{date} · {}",
        now.format(state.config.get().ui.clock_format())
    )
}

pub(crate) fn retain_player(current: Option<&str>, players: &[MediaTrack]) -> Option<String> {
    players
        .iter()
        .find(|p| Some(p.bus_name.as_str()) == current)
        .or_else(|| players.iter().find(|p| p.is_playing))
        .or_else(|| players.first())
        .map(|p| p.bus_name.clone())
}
pub(crate) fn step_overlay_progress(start: Instant, now: Instant, closing: bool) -> (f32, bool) {
    let duration = Duration::from_millis(180);
    let raw = (now.duration_since(start).as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - raw).powi(3);
    let progress = if closing {
        (1.0 - eased).clamp(0.0, 1.0)
    } else {
        eased.clamp(0.0, 1.0)
    };
    (progress, raw >= 1.0)
}
pub(crate) fn slider_fraction(x: f32, left: f32, width: f32) -> Option<f32> {
    (width > 0.0).then(|| ((x - left) / width).clamp(0.0, 1.0))
}
fn snapshot_size_changed(prev: &Snapshot, next: &Snapshot) -> bool {
    next.tray.is_empty() != prev.tray.is_empty()
        || next.notifications.is_empty() != prev.notifications.is_empty()
}
impl EventEmitter<CapsuleModuleEvent> for DashboardModule {}
impl CapsuleModule for DashboardModule {
    fn size(&self) -> Size<Pixels> {
        widgets::module_size(
            !self.snapshot.tray.is_empty(),
            !self.snapshot.notifications.is_empty(),
        )
    }
}
impl Render for DashboardModule {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>().clone();
        let size = self.size();
        let progress = if self.overlay_view.is_some() {
            self.overlay_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut root = div()
            .id("dashboard-root")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key_down))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if this.dragging_volume {
                    this.volume_at(event.position.x.into(), cx);
                }
                if this.dragging_brightness {
                    this.brightness_at(event.position.x.into(), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseUpEvent, _, cx| {
                    this.dragging_volume = false;
                    this.finish_brightness(cx);
                    if this.dragging_seek {
                        this.dragging_seek = false;
                        this.seek_at(event.position.x.into(), cx);
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseUpEvent, _, cx| {
                    this.dragging_volume = false;
                    this.finish_brightness(cx);
                    if this.dragging_seek {
                        this.dragging_seek = false;
                        this.seek_at(event.position.x.into(), cx);
                    }
                }),
            )
            .relative()
            .flex()
            .w(size.width)
            .h(size.height)
            .font_family(theme.font_family())
            .text_size(px(14.0))
            .text_color(theme.foreground());

        let ui = &cx.global::<AppState>().config.get().ui;
        let blur_enabled =
            !ui.reduced_motion && ui.content_transition == services::ContentTransition::FadeScale;
        let home_u = (progress / 0.38).clamp(0.0, 1.0);
        let home_opacity = 1.0 - (home_u * home_u * (3.0 - 2.0 * home_u));
        let home_blur = if blur_enabled { home_u * 8.0 } else { 0.0 };
        let sub_u = ((progress - 0.32) / 0.68).clamp(0.0, 1.0);
        let sub_opacity = 1.0 - (1.0 - sub_u).powi(3);
        let sub_blur = if blur_enabled {
            (1.0 - sub_u) * 8.0
        } else {
            0.0
        };

        if home_opacity > 0.005 {
            root = root.child(
                div()
                    .id("island-dash-home-wrap")
                    .absolute()
                    .inset_0()
                    .top(px((-progress * 8.0).round()))
                    .opacity(home_opacity)
                    .when(home_blur >= 1.2, |s| s.blur(px(home_blur)))
                    .when(progress > 0.0, |s| {
                        s.capture_any_mouse_down(|_, _, cx| cx.stop_propagation())
                    })
                    .child(widgets::home::render(self, &theme, cx)),
            );
        }

        if let Some(subview) = self.overlay_view.clone() {
            let offset_y = ((1.0 - sub_opacity) * 10.0).round();
            let content = widgets::details::render_subview(self, &subview, &theme, cx);
            let overlay = div()
                .id("island-dash-subview")
                .absolute()
                .inset_0()
                .top(px(offset_y))
                .opacity(sub_opacity)
                .when(sub_blur >= 1.2 && sub_opacity > 0.005, |s| {
                    s.blur(px(sub_blur))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(content);
            root = root.child(overlay);
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_survives_reordering_and_falls_back_when_player_disappears() {
        let a = MediaTrack {
            bus_name: "a".into(),
            ..Default::default()
        };
        let b = MediaTrack {
            bus_name: "b".into(),
            is_playing: true,
            ..Default::default()
        };
        assert_eq!(retain_player(Some("a"), &[b.clone(), a]), Some("a".into()));
        assert_eq!(retain_player(Some("a"), &[b]), Some("b".into()));
        assert_eq!(retain_player(Some("a"), &[]), None);
    }
    #[test]
    fn slider_uses_actual_bounds_and_clamps_pointer() {
        assert_eq!(slider_fraction(40.0, 50.0, 100.0), Some(0.0));
        assert_eq!(slider_fraction(100.0, 50.0, 100.0), Some(0.5));
        assert_eq!(slider_fraction(200.0, 50.0, 100.0), Some(1.0));
        assert_eq!(slider_fraction(100.0, 50.0, 0.0), None);
    }
    #[test]
    fn overlay_progress_eases_open_and_close() {
        let start = Instant::now();
        let (mid, done) = step_overlay_progress(start, start + Duration::from_millis(90), false);
        assert!(mid > 0.5 && mid < 1.0);
        assert!(!done);
        assert_eq!(
            step_overlay_progress(start, start + Duration::from_millis(180), false),
            (1.0, true)
        );
        let (mid_close, done_close) =
            step_overlay_progress(start, start + Duration::from_millis(90), true);
        assert!(mid_close > 0.0 && mid_close < 0.5);
        assert!(!done_close);
        assert_eq!(
            step_overlay_progress(start, start + Duration::from_millis(180), true),
            (0.0, true)
        );
    }
}
