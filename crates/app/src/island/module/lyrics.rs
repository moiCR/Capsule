use std::time::{Duration, Instant};

use gpui::{
    Context, EventEmitter, IntoElement, Pixels, Render, Size, Subscription, Task, Window, div,
};
use services::AppState;
use ui::theme::Theme;

use super::{CapsuleModule, CapsuleModuleEvent, CapsuleModuleId};
use crate::island::widgets::lyrics as widgets;

const LINE_ANIM_DURATION: Duration = Duration::from_millis(200);

pub struct LyricsModule {
    current_line: Option<String>,
    active: bool,
    height: f32,
    width: f32,
    anim_progress: f32,
    anim_start: Option<Instant>,
    anim_task: Option<Task<()>>,
    text_system: gpui::WindowTextSystem,
    _watch_task: Task<()>,
    worker_handle: tokio::task::JoinHandle<()>,
    _theme: Subscription,
}

impl LyricsModule {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<AppState>().clone();
        let initial_height = state.config.get().ui.idle_height;
        let mpris = state.mpris.clone();
        let lyrics = state.lyrics.clone();
        let config = state.config.clone();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Option<String>, f32)>();

        let worker_handle = services::spawn_tokio(async move {
            let mut players_rx = mpris.subscribe_players();
            let mut config_rx = config.subscribe();
            let mut last_track_key = String::new();
            let mut last_raw_pos: u64 = 0;
            let mut last_pos_at = Instant::now();
            let mut last_sent: Option<(Option<String>, u32)> = None;

            loop {
                let cfg = config.get();
                let show_lyrics = cfg.mpris.show_lyrics;
                let idle_height = cfg.ui.idle_height;
                let active_track = if show_lyrics {
                    players_rx
                        .borrow()
                        .iter()
                        .find(|p| p.is_playing && p.has_media)
                        .cloned()
                } else {
                    None
                };

                let mut next_line: Option<String> = None;
                let mut should_poll = false;

                if let Some(track) = active_track {
                    let track_key = format!("{} - {}", track.title, track.artist);
                    let raw_pos = track.position_micros.unwrap_or(0).max(0) as u64;
                    if last_track_key != track_key || raw_pos != last_raw_pos {
                        last_track_key = track_key;
                        last_raw_pos = raw_pos;
                        last_pos_at = Instant::now();
                    }
                    let estimated_pos =
                        Duration::from_micros(raw_pos + last_pos_at.elapsed().as_micros() as u64);

                    match lyrics.get_cached_lyrics(&track.title, &track.artist) {
                        Some(Some(track_lyrics)) if !track_lyrics.synced_lines.is_empty() => {
                            should_poll = true;
                            if let Some(line) = track_lyrics.get_current_line(estimated_pos) {
                                next_line = Some(line.to_string());
                            }
                        }
                        Some(_) => {}
                        None => {
                            should_poll = true;
                            let album = (!track.album.is_empty()).then(|| track.album.clone());
                            let duration_secs =
                                track.length_micros.map(|m| (m.max(0) as u64) / 1_000_000);
                            lyrics.fetch_lyrics_in_background(
                                track.title.clone(),
                                track.artist.clone(),
                                album,
                                duration_secs,
                            );
                        }
                    }
                } else {
                    last_track_key.clear();
                    last_raw_pos = 0;
                }

                let state_key = (next_line.clone(), idle_height.to_bits());
                if last_sent.as_ref() != Some(&state_key) {
                    last_sent = Some(state_key);
                    if tx.send((next_line, idle_height)).is_err() {
                        break;
                    }
                }

                if should_poll {
                    tokio::select! {
                        res = players_rx.changed() => {
                            if res.is_err() { break; }
                        }
                        change = config_rx.recv() => {
                            if matches!(change, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                config_rx = config.subscribe();
                            }
                        }
                        _ = tokio::time::sleep(Duration::from_millis(150)) => {}
                    }
                } else {
                    tokio::select! {
                        res = players_rx.changed() => {
                            if res.is_err() { break; }
                        }
                        change = config_rx.recv() => {
                            if matches!(change, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                config_rx = config.subscribe();
                            }
                        }
                    }
                }
            }
        });

        let watch_task = cx.spawn(async move |this, cx| {
            while let Some((line, idle_height)) = rx.recv().await {
                if this
                    .update(cx, |module: &mut Self, cx| {
                        module.apply_update(line, idle_height, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        Self {
            current_line: None,
            active: false,
            height: initial_height,
            width: widgets::MIN_WIDTH,
            anim_progress: 1.0,
            anim_start: None,
            anim_task: None,
            text_system: gpui::WindowTextSystem::new(cx.text_system().clone()),
            _watch_task: watch_task,
            worker_handle,
            _theme: cx.observe_global::<Theme>(|module, cx| {
                let font = cx.global::<Theme>().font_family();
                if let Some(line) = module.current_line.clone() {
                    let prev_size = module.size();
                    module.width = widgets::measure_width(&line, &font, &module.text_system);
                    if module.active && module.size() != prev_size {
                        cx.emit(CapsuleModuleEvent::SizeChanged(CapsuleModuleId::Lyrics));
                    }
                }
                cx.notify();
            }),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    fn apply_update(&mut self, line: Option<String>, idle_height: f32, cx: &mut Context<Self>) {
        let prev_active = self.active;
        let prev_size = self.size();
        let line_changed = self.current_line != line;

        self.height = idle_height;
        self.active = line.is_some();
        if let Some(ref text) = line {
            let font = cx.global::<Theme>().font_family();
            self.width = widgets::measure_width(text, &font, &self.text_system);
        }
        self.current_line = line;

        if line_changed && self.active {
            let reduced_motion = cx.global::<AppState>().config.get().ui.reduced_motion;
            if reduced_motion {
                self.anim_progress = 1.0;
                self.anim_start = None;
                self.anim_task = None;
            } else {
                self.anim_progress = 0.0;
                self.anim_start = Some(Instant::now());
                self.spawn_line_animation(cx);
            }
        } else if !self.active {
            self.anim_task = None;
            self.anim_start = None;
            self.anim_progress = 1.0;
        }

        if prev_active != self.active {
            cx.emit(CapsuleModuleEvent::LyricsChanged);
        } else if self.active && self.size() != prev_size {
            cx.emit(CapsuleModuleEvent::SizeChanged(CapsuleModuleId::Lyrics));
        }

        if line_changed || prev_active != self.active || self.size() != prev_size {
            cx.notify();
        }
    }

    fn spawn_line_animation(&mut self, cx: &mut Context<Self>) {
        self.anim_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let mut done = true;
                let updated = this.update(cx, |module, cx| {
                    if let Some(start) = module.anim_start {
                        let raw = (start.elapsed().as_secs_f32()
                            / LINE_ANIM_DURATION.as_secs_f32())
                        .clamp(0.0, 1.0);
                        module.anim_progress = raw;
                        if raw >= 1.0 {
                            module.anim_start = None;
                            module.anim_task = None;
                        } else {
                            done = false;
                        }
                        cx.notify();
                    }
                });
                if updated.is_err() || done {
                    break;
                }
            }
        }));
    }
}

impl Drop for LyricsModule {
    fn drop(&mut self) {
        self.worker_handle.abort();
    }
}

impl CapsuleModule for LyricsModule {
    fn size(&self) -> Size<Pixels> {
        widgets::module_size(self.width, self.height)
    }
}

impl EventEmitter<CapsuleModuleEvent> for LyricsModule {}

impl Render for LyricsModule {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ref line) = self.current_line else {
            return div().into_any_element();
        };
        let theme = cx.global::<Theme>().clone();
        widgets::render(line, self.anim_progress, &theme, cx).into_any_element()
    }
}
