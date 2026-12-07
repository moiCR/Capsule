pub(crate) mod appearance;
pub(crate) mod clipboard;
pub(crate) mod dashboard;
pub(crate) mod default;
pub(crate) mod default_expanded;
pub(crate) mod emoji;
pub(crate) mod launcher;
pub(crate) mod lyrics;
pub(crate) mod notification;
pub(crate) mod polkit;
pub(crate) mod record;
pub(crate) mod shelf;
pub(crate) mod shelf_drop;

use std::time::{Duration, Instant};

use gpui::{AnyView, AppContext, Context, Entity, Pixels, Size, Subscription};

use crate::island::{
    Capsule, CapsuleLocation, animator::Animator, module::launcher::LauncherModule,
};

use self::{dashboard::DashboardModule, default::DefaultModule};

pub struct CapsuleModuleManager {
    current: CapsuleModuleId,
    default: Entity<DefaultModule>,
    pub(super) default_expanded: Entity<default_expanded::DefaultExpandedModule>,
    launcher: Entity<LauncherModule>,
    pub(super) lyrics: Entity<lyrics::LyricsModule>,
    pub(super) dashboard: Entity<DashboardModule>,
    pub(super) appearance: Entity<appearance::AppearanceModule>,
    pub(super) clipboard: Entity<clipboard::ClipboardModule>,
    pub(super) emoji: Entity<emoji::EmojiModule>,
    pub(super) shelf: Entity<shelf::ShelfModule>,
    pub(super) shelf_drop: Entity<shelf_drop::ShelfDropModule>,
    pub(super) record: Entity<record::RecordModule>,
    pub(super) notification: Entity<notification::NotificationModule>,
    pub(super) polkit: Entity<polkit::PolkitModule>,
}

impl CapsuleModuleManager {
    pub fn new(window: &mut gpui::Window, cx: &mut gpui::App) -> Self {
        Self {
            current: CapsuleModuleId::Default,
            default: cx.new(DefaultModule::new),
            default_expanded: cx.new(default_expanded::DefaultExpandedModule::new),
            launcher: cx.new(|cx| LauncherModule::new(window, cx)),
            lyrics: cx.new(lyrics::LyricsModule::new),
            dashboard: cx.new(|cx| DashboardModule::new(window, cx)),
            appearance: cx.new(appearance::AppearanceModule::new),
            clipboard: cx.new(|cx| clipboard::ClipboardModule::new(window, cx)),
            emoji: cx.new(|cx| emoji::EmojiModule::new(window, cx)),
            shelf: cx.new(shelf::ShelfModule::new),
            shelf_drop: cx.new(shelf_drop::ShelfDropModule::new),
            record: cx.new(record::RecordModule::new),
            notification: cx.new(notification::NotificationModule::new),
            polkit: cx.new(|cx| polkit::PolkitModule::new(window, cx)),
        }
    }

    pub(super) fn set_window_handle(&self, handle: gpui::AnyWindowHandle, cx: &mut gpui::App) {
        self.launcher.update(cx, |m, _| m.set_window_handle(handle));
        self.dashboard
            .update(cx, |m, _| m.set_window_handle(handle));
        self.clipboard
            .update(cx, |m, _| m.set_window_handle(handle));
        self.emoji.update(cx, |m, _| m.set_window_handle(handle));
        self.polkit.update(cx, |m, _| m.set_window_handle(handle));
    }

    pub fn open(&mut self, id: CapsuleModuleId) {
        self.current = id;
    }

    pub fn close(&mut self) {
        self.current = CapsuleModuleId::Default;
    }

    pub fn subscribe(&self, cx: &mut Context<Capsule>) -> Vec<Subscription> {
        vec![
            cx.subscribe(&self.default_expanded, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.notification, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.polkit, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.shelf_drop, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.shelf, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.record, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.clipboard, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.emoji, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.appearance, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.dashboard, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx)
            }),
            cx.subscribe(&self.default, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx);
            }),
            cx.subscribe(&self.launcher, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx);
            }),
            cx.subscribe(&self.lyrics, |capsule, _, event, cx| {
                capsule.handle_module_event(event, cx);
            }),
        ]
    }

    pub fn static_maximum_size(cx: &gpui::App) -> Size<Pixels> {
        let idle_height = cx
            .global::<services::AppState>()
            .config
            .get()
            .ui
            .idle_height;
        let default = super::widgets::default::module_size(idle_height);
        let expanded = gpui::size(
            gpui::px(super::widgets::default_expanded::WIDTH),
            gpui::px(super::widgets::default_expanded::HEIGHT),
        );
        let launcher = gpui::size(
            gpui::px(super::widgets::launcher::WIDTH),
            gpui::px(super::widgets::launcher::MAX_HEIGHT),
        );
        let lyrics = gpui::size(
            gpui::px(super::widgets::lyrics::MAX_WIDTH),
            gpui::px(idle_height.max(40.0)),
        );
        let shelf = gpui::size(
            gpui::px(super::widgets::shelf::WIDTH),
            gpui::px(super::widgets::shelf::MAX_HEIGHT),
        );
        let record = gpui::size(
            gpui::px(super::widgets::record::WIDTH),
            gpui::px(super::widgets::record::MAX_HEIGHT),
        );
        let dashboard = super::widgets::dashboard::module_size(true);
        let notification = gpui::size(
            gpui::px(super::widgets::notification::WIDTH),
            gpui::px(super::widgets::notification::HISTORY_HEIGHT),
        );
        let polkit = gpui::size(
            gpui::px(super::widgets::polkit::WIDTH),
            gpui::px(super::widgets::polkit::HEIGHT + 17.0 + 44.0),
        );
        let appearance = gpui::size(
            gpui::px(super::widgets::appearance::WIDTH),
            gpui::px(super::widgets::appearance::HEIGHT),
        );
        let clipboard = gpui::size(
            gpui::px(super::widgets::clipboard::WIDTH),
            gpui::px(super::widgets::clipboard::MAX_HEIGHT),
        );
        let emoji = gpui::size(
            gpui::px(super::widgets::emoji::WIDTH),
            gpui::px(super::widgets::emoji::HEIGHT),
        );
        Size {
            width: default
                .width
                .max(expanded.width)
                .max(launcher.width)
                .max(lyrics.width)
                .max(dashboard.width)
                .max(appearance.width)
                .max(clipboard.width)
                .max(emoji.width)
                .max(shelf.width)
                .max(record.width)
                .max(polkit.width)
                .max(notification.width),
            height: default
                .height
                .max(expanded.height)
                .max(launcher.height)
                .max(lyrics.height)
                .max(dashboard.height)
                .max(appearance.height)
                .max(clipboard.height)
                .max(emoji.height)
                .max(shelf.height)
                .max(record.height)
                .max(polkit.height)
                .max(notification.height),
        }
    }

    pub(super) fn launcher_focus_handle(&self, cx: &impl AppContext) -> gpui::FocusHandle {
        self.launcher
            .read_with(cx, |module, _| module.focus_handle())
    }

    pub(super) fn dashboard_focus_handle(&self, cx: &impl AppContext) -> gpui::FocusHandle {
        self.dashboard
            .read_with(cx, |module, _| module.focus_handle())
    }

    pub fn current_id(&self) -> CapsuleModuleId {
        self.current
    }

    pub fn current(&self) -> AnyView {
        match self.current {
            CapsuleModuleId::Default => self.default.clone().into(),
            CapsuleModuleId::DefaultExpanded => self.default_expanded.clone().into(),
            CapsuleModuleId::Lyrics => self.lyrics.clone().into(),
            CapsuleModuleId::Launcher => self.launcher.clone().into(),
            CapsuleModuleId::Dashboard => self.dashboard.clone().into(),
            CapsuleModuleId::Clipboard => self.clipboard.clone().into(),
            CapsuleModuleId::Emoji => self.emoji.clone().into(),
            CapsuleModuleId::Shelf => self.shelf.clone().into(),
            CapsuleModuleId::ShelfDrop => self.shelf_drop.clone().into(),
            CapsuleModuleId::Record => self.record.clone().into(),
            CapsuleModuleId::Polkit => self.polkit.clone().into(),
            CapsuleModuleId::Notification => self.notification.clone().into(),
            CapsuleModuleId::Themes => self.appearance.clone().into(),
        }
    }

    pub fn current_size(&self, cx: &impl AppContext) -> Size<Pixels> {
        match self.current {
            CapsuleModuleId::Default => self.default.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::DefaultExpanded => self
                .default_expanded
                .read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Lyrics => self.lyrics.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Launcher => self.launcher.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Dashboard => self.dashboard.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Clipboard => self.clipboard.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Emoji => self.emoji.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Shelf => self.shelf.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::ShelfDrop => self.shelf_drop.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Record => self.record.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Polkit => self.polkit.read_with(cx, |module, _| module.size()),
            CapsuleModuleId::Notification => {
                self.notification.read_with(cx, |module, _| module.size())
            }
            CapsuleModuleId::Themes => self.appearance.read_with(cx, |module, _| module.size()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsuleModuleId {
    Default,
    DefaultExpanded,
    Lyrics,
    Launcher,
    Dashboard,
    Themes,
    Clipboard,
    Emoji,
    Shelf,
    ShelfDrop,
    Record,
    Polkit,
    Notification,
}

pub enum CapsuleModuleEvent {
    NotificationChanged,
    LyricsChanged,
    ShelfDropFinished {
        return_to: CapsuleModuleId,
        epoch: u64,
    },
    ToggleSatellite(super::satellite::SatelliteId),
    Close,
    CloseSatelliteId(super::satellite::SatelliteId),
    SatelliteBounds(super::satellite::SatelliteId, gpui::Bounds<Pixels>),
    Open(CapsuleModuleId),
    SizeChanged(CapsuleModuleId),
}

pub trait CapsuleModule {
    fn size(&self) -> Size<Pixels>;
}

impl Capsule {
    pub(crate) fn with_module_manager(
        module_manager: CapsuleModuleManager,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subscriptions = module_manager.subscribe(cx);
        let orbit = cx.new(super::orbit::Orbit::new);
        subscriptions.push(cx.subscribe(&orbit, |capsule, _, _, cx| capsule.orbit_changed(cx)));
        let satellite = super::satellite::Satellite::new();
        subscriptions.push(cx.observe_global::<ui::theme::Theme>(|_, cx| cx.notify()));
        let size = module_manager.current_size(cx);

        let ipc_task = Self::start_ipc(cx);
        let mut config_changes = cx.global::<services::AppState>().config.subscribe();
        let config_task = cx.spawn(async move |this, cx| {
            loop {
                match config_changes.recv().await {
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
                if this
                    .update(cx, |capsule, cx| {
                        let ui = cx.global::<services::AppState>().config.get().ui.clone();
                        capsule.sync_motion_config(&ui, cx);
                        capsule.orbit_changed(cx);
                        let current = capsule.module_manager.current_id();
                        capsule.handle_module_event(&CapsuleModuleEvent::SizeChanged(current), cx);
                        capsule.update_location(cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        let ui_config = cx.global::<services::AppState>().config.get().ui.clone();
        orbit.update(cx, |orbit, _| {
            orbit.set_motion_options(
                ui_config.stagger_animation,
                ui_config.squash_stretch,
                ui_config.reduced_motion,
            );
            orbit.configure(
                ui_config.orbits,
                ui_config.capsule_animation,
                Duration::from_millis(ui_config.animation_duration_ms as u64),
            );
        });
        let mut satellite = satellite;
        satellite.set_animation(ui_config.capsule_animation);
        satellite.set_stagger(ui_config.stagger_animation);
        satellite.set_reduced_motion(ui_config.reduced_motion);

        let mut capsule = Self {
            location: match ui_config.capsule_location {
                services::CapsuleLocation::Top => CapsuleLocation::TOP,
                services::CapsuleLocation::Bottom => CapsuleLocation::BOTTOM,
            },
            window_state: super::window_state::WindowState::new(window),
            module_manager,
            animator: Animator::new(
                size,
                Duration::from_millis(ui_config.animation_duration_ms as u64),
            )
            .with_animation(ui_config.capsule_animation)
            .with_content_transition(ui_config.content_transition)
            .with_spring_bounciness(ui_config.spring_bounciness)
            .with_squash_stretch(ui_config.squash_stretch)
            .with_reduced_motion(ui_config.reduced_motion),
            outgoing_content: None,
            orbit,
            animation_frame_pending: false,
            satellite,
            satellite_animation_task: None,
            _subscriptions: subscriptions,
            _ipc_task: ipc_task,
            _config_task: config_task,
        };
        capsule.apply_window_geometry(window, cx);
        capsule
    }

    fn sync_motion_config(&mut self, ui: &services::UiConfig, cx: &mut Context<Self>) {
        let duration = Duration::from_millis(ui.animation_duration_ms as u64);
        self.animator.set_duration(duration);
        self.animator.set_animation(ui.capsule_animation);
        self.animator.set_content_transition(ui.content_transition);
        self.animator.set_spring_bounciness(ui.spring_bounciness);
        self.animator.set_squash_stretch(ui.squash_stretch);
        self.animator.set_reduced_motion(ui.reduced_motion);
        self.satellite.set_animation(ui.capsule_animation);
        self.satellite.set_stagger(ui.stagger_animation);
        self.satellite.set_reduced_motion(ui.reduced_motion);
        self.orbit.update(cx, |orbit, _| {
            orbit.set_motion_options(ui.stagger_animation, ui.squash_stretch, ui.reduced_motion);
            orbit.configure(ui.orbits, ui.capsule_animation, duration);
        });
    }

    fn idle_module_id(&self, cx: &gpui::App) -> CapsuleModuleId {
        if self.module_manager.lyrics.read(cx).is_active() {
            CapsuleModuleId::Lyrics
        } else {
            CapsuleModuleId::Default
        }
    }

    pub(crate) fn handle_module_event(
        &mut self,
        event: &CapsuleModuleEvent,
        cx: &mut Context<Self>,
    ) {
        let previous_module = self.module_manager.current_id();
        if matches!(event, CapsuleModuleEvent::LyricsChanged) {
            let active = self.module_manager.lyrics.read(cx).is_active();
            if previous_module == CapsuleModuleId::Default && active {
                self.handle_module_event(&CapsuleModuleEvent::Open(CapsuleModuleId::Lyrics), cx);
            } else if previous_module == CapsuleModuleId::Lyrics && !active {
                self.handle_module_event(&CapsuleModuleEvent::Open(CapsuleModuleId::Default), cx);
            }
            return;
        }
        if matches!(event, CapsuleModuleEvent::NotificationChanged) {
            let notification = self.module_manager.notification.read(cx);
            let popup_active =
                previous_module == CapsuleModuleId::Notification && !notification.history;
            let show = notification.latest.is_some()
                && (previous_module == CapsuleModuleId::Default
                    || previous_module == CapsuleModuleId::Lyrics
                    || popup_active);
            let close = notification.latest.is_none() && popup_active;
            if show {
                self.module_manager
                    .notification
                    .update(cx, |module, cx| module.open(false, cx));
                self.handle_module_event(
                    &CapsuleModuleEvent::Open(CapsuleModuleId::Notification),
                    cx,
                );
            } else if close {
                self.handle_module_event(&CapsuleModuleEvent::Close, cx);
            }
            return;
        }
        if self.module_manager.polkit.read(cx).has_request() {
            match event {
                CapsuleModuleEvent::Open(id) if *id != CapsuleModuleId::Polkit => return,
                CapsuleModuleEvent::Close => {
                    self.close_expanded_orb(cx);
                    self.module_manager
                        .polkit
                        .update(cx, |module, cx| module.cancel(cx));
                    return;
                }
                _ => {}
            }
        }
        let outgoing = matches!(
            event,
            CapsuleModuleEvent::Open(_) | CapsuleModuleEvent::Close
        )
        .then(|| super::OutgoingContent {
            view: self.module_manager.current(),
            size: self.animator.size(),
            scale: self.animator.content_scale(),
            opacity: if self.outgoing_content.is_some() {
                self.animator.content_progress()
            } else {
                1.0
            },
        });
        match event {
            CapsuleModuleEvent::NotificationChanged => return,
            CapsuleModuleEvent::ShelfDropFinished { return_to, epoch } => {
                if previous_module == CapsuleModuleId::ShelfDrop
                    && self.module_manager.shelf_drop.read(cx).epoch() == *epoch
                {
                    self.handle_module_event(&CapsuleModuleEvent::Open(*return_to), cx);
                }
                return;
            }
            CapsuleModuleEvent::SatelliteBounds(id, bounds) => {
                if self.satellite.contains(id) {
                    let previous = self
                        .window_state
                        .satellite_bounds
                        .iter_mut()
                        .find(|(key, _)| key == id);
                    let changed = match previous {
                        Some((_, previous)) if previous == bounds => false,
                        Some((_, previous)) => {
                            *previous = *bounds;
                            true
                        }
                        None => {
                            self.window_state
                                .satellite_bounds
                                .push((id.clone(), *bounds));
                            true
                        }
                    };
                    if changed {
                        self.sync_window(cx);
                    }
                }
                return;
            }
            CapsuleModuleEvent::CloseSatelliteId(id) => {
                self.close_satellite(id.clone(), cx);
                return;
            }
            CapsuleModuleEvent::ToggleSatellite(id) => {
                self.toggle_satellite(id.clone(), cx);
                return;
            }
            CapsuleModuleEvent::Open(id) => {
                self.close_expanded_orb(cx);
                if *id == CapsuleModuleId::ShelfDrop {
                    if self.module_manager.shelf_drop.read(cx).return_to() != Some(previous_module)
                    {
                        self.module_manager
                            .shelf_drop
                            .update(cx, |module, _| module.cancel());
                        return;
                    }
                } else {
                    self.module_manager
                        .shelf_drop
                        .update(cx, |module, _| module.cancel());
                }
                self.set_satellite_open(false, cx);
                if *id == CapsuleModuleId::Launcher && self.module_manager.current_id() != *id {
                    self.module_manager
                        .launcher
                        .update(cx, |module, cx| module.reset_search(cx));
                }
                if *id == CapsuleModuleId::Dashboard && self.module_manager.current_id() != *id {
                    self.module_manager
                        .dashboard
                        .update(cx, |module, cx| module.reset(cx));
                }
                if *id == CapsuleModuleId::Themes {
                    self.module_manager
                        .appearance
                        .update(cx, |module, cx| module.open(cx));
                }
                if *id == CapsuleModuleId::Clipboard && self.module_manager.current_id() != *id {
                    self.module_manager
                        .clipboard
                        .update(cx, |module, cx| module.open(cx));
                }
                if *id == CapsuleModuleId::Emoji && self.module_manager.current_id() != *id {
                    self.module_manager
                        .emoji
                        .update(cx, |module, cx| module.open(cx));
                }
                if *id == CapsuleModuleId::Shelf && self.module_manager.current_id() != *id {
                    self.module_manager
                        .shelf
                        .update(cx, |module, cx| module.open(cx));
                }
                if *id == CapsuleModuleId::Record && self.module_manager.current_id() != *id {
                    self.module_manager
                        .record
                        .update(cx, |module, cx| module.open(cx));
                }
                self.module_manager.open(*id);
            }
            CapsuleModuleEvent::Close => {
                self.close_expanded_orb(cx);
                self.module_manager
                    .shelf_drop
                    .update(cx, |module, _| module.cancel());
                self.set_satellite_open(false, cx);
                self.module_manager.open(self.idle_module_id(cx));
            }
            CapsuleModuleEvent::LyricsChanged => return,
            CapsuleModuleEvent::SizeChanged(id) => {
                if self.module_manager.current_id() != *id {
                    return;
                }
            }
        }

        let target = self.module_manager.current_size(cx);
        let ui_config = cx.global::<services::AppState>().config.get().ui.clone();
        self.animator.set_duration(Duration::from_millis(
            ui_config.animation_duration_ms as u64,
        ));
        self.animator.set_animation(ui_config.capsule_animation);
        self.animator
            .set_content_transition(ui_config.content_transition);
        self.animator
            .set_spring_bounciness(ui_config.spring_bounciness);
        self.animator.set_squash_stretch(ui_config.squash_stretch);
        self.animator.set_reduced_motion(ui_config.reduced_motion);
        let now = Instant::now();
        if previous_module != self.module_manager.current_id() {
            self.outgoing_content = outgoing.filter(|outgoing| {
                outgoing.view.entity_id() != self.module_manager.current().entity_id()
            });
            self.animator.reveal_content(now);
        }
        self.animator.transition_to(target, now);
        let animating = self.animator.advance(Instant::now());
        if self.animator.content_progress() >= 1.0 {
            self.outgoing_content = None;
        }
        self.sync_window(cx);
        self.start_animation(animating, cx);
        cx.notify();
    }

    pub(super) fn start_animation(&mut self, running: bool, cx: &mut Context<Self>) {
        if !self.animation_frame_pending && running {
            let entity = cx.entity().downgrade();
            let queued = self.window_state.handle.update(cx, |_, window, _| {
                Self::queue_animation_frame(window, entity);
            });
            self.animation_frame_pending = queued.is_ok();
        }
    }

    pub(super) fn queue_animation_frame(window: &gpui::Window, entity: gpui::WeakEntity<Self>) {
        window.on_next_frame(move |window, cx| {
            let _ = entity.update(cx, |capsule, cx| {
                if window.window_handle() != capsule.window_state.handle {
                    return;
                }
                let previous_size = capsule.animator.size();
                let now = Instant::now();
                let orbits_were_running = capsule.orbit.read(cx).animating();
                let orbits_running = capsule.orbit.update(cx, |orbit, _| orbit.advance(now));
                let running = capsule.animator.advance(now) || orbits_running;
                if capsule.animator.content_progress() >= 1.0 {
                    capsule.outgoing_content = None;
                }
                capsule.animation_frame_pending = running;
                if previous_size != capsule.animator.size() || orbits_were_running {
                    capsule.apply_window_geometry(window, cx);
                }
                cx.notify();
                if running {
                    Self::queue_animation_frame(window, cx.entity().downgrade());
                }
            });
        });
    }
}
