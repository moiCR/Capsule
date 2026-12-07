pub mod dbus;

use crate::{ConfigService, StateCell};
use dbus::MediaPlayer2PlayerProxy;
use futures::StreamExt;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, watch};
use zbus::Connection;
use zbus::zvariant::Value;

static REFRESH_NOTIFY: OnceLock<Notify> = OnceLock::new();
static PENDING_UI_SEEKS: OnceLock<std::sync::Mutex<Vec<(String, i64, Instant)>>> = OnceLock::new();

fn refresh_notify() -> &'static Notify {
    REFRESH_NOTIFY.get_or_init(Notify::new)
}

fn push_ui_seek(bus_name: &str, micros: i64) {
    let list = PENDING_UI_SEEKS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(mut guard) = list.lock() {
        guard.push((bus_name.to_string(), micros, Instant::now()));
    }
    refresh_notify().notify_one();
}

fn drain_ui_seeks() -> Vec<(String, i64, Instant)> {
    let Some(list) = PENDING_UI_SEEKS.get() else {
        return Vec::new();
    };
    match list.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(_) => Vec::new(),
    }
}

async fn get_session_conn() -> Option<Connection> {
    crate::dbus_util::get_shared_session_conn().await
}

#[derive(Debug, Clone)]
pub struct MediaTrack {
    pub bus_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: Option<String>,
    pub local_art_path: Option<String>,
    pub is_playing: bool,
    pub can_go_next: bool,
    pub can_go_previous: bool,
    pub player_name: String,
    pub has_media: bool,
    pub position_micros: Option<i64>,
    pub position_sampled_at: Option<Instant>,
    pub playback_rate: f64,
    pub position_epoch: u64,
    pub length_micros: Option<i64>,
}

impl Default for MediaTrack {
    fn default() -> Self {
        Self {
            bus_name: String::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            art_url: None,
            local_art_path: None,
            is_playing: false,
            can_go_next: false,
            can_go_previous: false,
            player_name: String::new(),
            has_media: false,
            position_micros: None,
            position_sampled_at: None,
            playback_rate: 1.0,
            position_epoch: 0,
            length_micros: None,
        }
    }
}

impl PartialEq for MediaTrack {
    fn eq(&self, other: &Self) -> bool {
        self.bus_name == other.bus_name
            && self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
            && self.art_url == other.art_url
            && self.local_art_path == other.local_art_path
            && self.is_playing == other.is_playing
            && self.can_go_next == other.can_go_next
            && self.can_go_previous == other.can_go_previous
            && self.player_name == other.player_name
            && self.has_media == other.has_media
            && self.position_micros == other.position_micros
            && self.playback_rate.to_bits() == other.playback_rate.to_bits()
            && self.position_epoch == other.position_epoch
            && self.length_micros == other.length_micros
    }
}

impl Eq for MediaTrack {}

impl MediaTrack {
    /// Returns the track's playback position at the current instant.
    pub fn current_position(&self) -> Duration {
        self.position_at(Instant::now())
    }

    /// Computes the extrapolated playback position at `now`, accounting for playback rate
    /// when playing and clamping against `length_micros` when available.
    pub fn position_at(&self, now: Instant) -> Duration {
        let base = self.position_micros.unwrap_or(0).max(0) as u64;
        let next = if self.is_playing {
            let elapsed = self
                .position_sampled_at
                .map(|t| now.saturating_duration_since(t))
                .unwrap_or(Duration::ZERO);
            let rate = if self.playback_rate.is_finite() && self.playback_rate > 0.0 {
                self.playback_rate
            } else {
                1.0
            };
            let delta = (elapsed.as_secs_f64() * 1_000_000.0 * rate).round() as u64;
            base.saturating_add(delta)
        } else {
            base
        };
        let clamped = self
            .length_micros
            .filter(|&len| len > 0)
            .map_or(next, |len| next.min(len as u64));
        Duration::from_micros(clamped)
    }
}

struct MprisInner {
    players: StateCell<Vec<MediaTrack>>,
}

#[derive(Clone)]
pub struct MprisService(Arc<MprisInner>);

impl MprisService {
    pub fn new(config: ConfigService) -> Self {
        let _guard = crate::tokio_handle().enter();
        let inner = Arc::new(MprisInner {
            players: StateCell::new(Vec::new()),
        });
        let inner_clone = inner.clone();

        crate::spawn_tokio(async move {
            run_mpris_listener(inner_clone, config).await;
        });

        Self(inner)
    }

    pub fn get_current_track(&self) -> MediaTrack {
        let apps = self.0.players.get();
        apps.first().cloned().unwrap_or_default()
    }

    pub fn get_all_players(&self) -> Arc<Vec<MediaTrack>> {
        self.0.players.get()
    }

    pub fn subscribe_players(&self) -> watch::Receiver<Arc<Vec<MediaTrack>>> {
        self.0.players.subscribe()
    }

    pub async fn fetch_all_players() -> Vec<MediaTrack> {
        let config = ConfigService::new();
        Self::fetch_all_players_with_config(&config).await
    }

    pub async fn fetch_all_players_with_config(config: &ConfigService) -> Vec<MediaTrack> {
        let allowed = config.get().mpris.players.clone();
        let empty = HashMap::new();
        let mut states = HashMap::new();
        crate::spawn_tokio(async move {
            poll_all_players_dbus(&allowed, &empty, &empty, &mut states).await
        })
        .await
        .unwrap_or_default()
    }

    pub async fn play_pause_bus(bus_name: &str) -> bool {
        let bus = bus_name.to_string();
        let ok = crate::spawn_tokio(async move { call_mpris_method(&bus, "PlayPause").await })
            .await
            .unwrap_or(false);
        if ok {
            refresh_notify().notify_one();
        }
        ok
    }

    pub async fn next_bus(bus_name: &str) -> bool {
        let bus = bus_name.to_string();
        let ok = crate::spawn_tokio(async move { call_mpris_method(&bus, "Next").await })
            .await
            .unwrap_or(false);
        if ok {
            refresh_notify().notify_one();
        }
        ok
    }

    pub async fn previous_bus(bus_name: &str) -> bool {
        let bus = bus_name.to_string();
        let ok = crate::spawn_tokio(async move { call_mpris_method(&bus, "Previous").await })
            .await
            .unwrap_or(false);
        if ok {
            refresh_notify().notify_one();
        }
        ok
    }

    pub async fn seek_to(bus_name: &str, position_seconds: f64) -> bool {
        let bus = bus_name.to_string();
        let ok = crate::spawn_tokio(async move {
            let target_micros = (position_seconds.max(0.0) * 1_000_000.0) as i64;

            if let Some(conn) = get_session_conn().await {
                let target = if bus.trim().is_empty() {
                    "org.mpris.MediaPlayer2.spotify"
                } else {
                    bus.as_str()
                };

                if let Ok(builder) = MediaPlayer2PlayerProxy::builder(&conn)
                    .cache_properties(zbus::proxy::CacheProperties::No)
                    .destination(target)
                {
                    if let Ok(Ok(proxy)) =
                        tokio::time::timeout(Duration::from_millis(500), builder.build()).await
                    {
                        // 1. Try SetPosition with track_id from Metadata
                        if let Ok(Ok(meta)) =
                            tokio::time::timeout(Duration::from_millis(300), proxy.metadata()).await
                        {
                            let track_id_opt = meta.get("mpris:trackid").and_then(extract_track_id);

                            if let Some(track_id_str) = track_id_opt {
                                if let Ok(obj_path) =
                                    zbus::zvariant::ObjectPath::try_from(track_id_str.as_str())
                                {
                                    if let Ok(Ok(())) = tokio::time::timeout(
                                        Duration::from_millis(300),
                                        proxy.set_position(obj_path, target_micros),
                                    )
                                    .await
                                    {
                                        crate::log_info!(
                                            "MPRIS",
                                            "Native D-Bus SetPosition succeeded on {}",
                                            target
                                        );
                                        return true;
                                    }
                                }
                            }
                        }

                        // 2. Try Seek(offset) as fallback if SetPosition wasn't supported
                        if let Some(curr_pos) = query_live_position(&conn, target).await {
                            let offset = target_micros - curr_pos;
                            if let Ok(Ok(())) =
                                tokio::time::timeout(Duration::from_millis(300), proxy.seek(offset))
                                    .await
                            {
                                crate::log_info!(
                                    "MPRIS",
                                    "Native D-Bus Seek fallback succeeded on {}",
                                    target
                                );
                                return true;
                            }
                        }
                    }
                }
            }

            // 3. Fallback to playerctl if installed
            let raw_player = bus
                .strip_prefix("org.mpris.MediaPlayer2.")
                .unwrap_or(&bus)
                .split('.')
                .next()
                .unwrap_or(&bus);

            let clean_player = raw_player.trim();
            let pos_str = format!("{:.2}", position_seconds.max(0.0));
            let mut cmd = tokio::process::Command::new("playerctl");
            if !clean_player.is_empty() && clean_player != "player" {
                cmd.args(["-p", clean_player, "position", &pos_str]);
            } else {
                cmd.args(["position", &pos_str]);
            }
            match tokio::time::timeout(Duration::from_millis(400), cmd.status()).await {
                Ok(Ok(st)) => st.success(),
                _ => false,
            }
        })
        .await
        .unwrap_or(false);
        if ok {
            let target_micros = (position_seconds.max(0.0) * 1_000_000.0) as i64;
            push_ui_seek(bus_name, target_micros);
        }
        ok
    }
}

async fn run_playerctl_fallback(requested_bus: &str, method: &str) -> bool {
    let raw_player = requested_bus
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(requested_bus)
        .split('.')
        .next()
        .unwrap_or(requested_bus);

    let clean_player = raw_player.trim();
    let action = match method {
        "PlayPause" => "play-pause",
        "Next" => "next",
        "Previous" => "previous",
        _ => "play-pause",
    };

    crate::log_info!(
        "MPRIS",
        "Executing playerctl fallback: playerctl -p {} {}",
        clean_player,
        action
    );

    let mut cmd = tokio::process::Command::new("playerctl");
    if !clean_player.is_empty() && clean_player != "player" {
        cmd.args(["-p", clean_player, action]);
    } else {
        cmd.arg(action);
    }

    match tokio::time::timeout(Duration::from_millis(300), cmd.status()).await {
        Ok(Ok(st)) => {
            crate::log_info!("MPRIS", "playerctl completed with status: {:?}", st);
            st.success()
        }
        Ok(Err(e)) => {
            crate::log_warn!("MPRIS", "playerctl execution error: {e}");
            false
        }
        Err(_) => {
            crate::log_warn!("MPRIS", "playerctl execution timed out after 300ms!");
            false
        }
    }
}

async fn call_mpris_method(requested_bus: &str, method: &str) -> bool {
    crate::log_info!(
        "MPRIS",
        "call_mpris_method requested: bus='{}', method='{}'",
        requested_bus,
        method
    );

    if let Some(conn) = get_session_conn().await {
        let target = if requested_bus.trim().is_empty() {
            "org.mpris.MediaPlayer2.spotify"
        } else {
            requested_bus
        };

        let direct_fut = conn.call_method(
            Some(target),
            "/org/mpris/MediaPlayer2",
            Some("org.mpris.MediaPlayer2.Player"),
            method,
            &(),
        );

        if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_millis(400), direct_fut).await {
            crate::log_info!(
                "MPRIS",
                "Direct D-Bus call '{}' on '{}' succeeded in <400ms",
                method,
                target
            );
            return true;
        }

        if target.to_lowercase().contains("spotify") && target != "org.mpris.MediaPlayer2.spotify" {
            let spot_fut = conn.call_method(
                Some("org.mpris.MediaPlayer2.spotify"),
                "/org/mpris/MediaPlayer2",
                Some("org.mpris.MediaPlayer2.Player"),
                method,
                &(),
            );
            if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_millis(400), spot_fut).await {
                crate::log_info!(
                    "MPRIS",
                    "Fallback D-Bus call on 'org.mpris.MediaPlayer2.spotify' succeeded"
                );
                return true;
            }
        }
    }

    run_playerctl_fallback(requested_bus, method).await
}

impl Default for MprisService {
    fn default() -> Self {
        Self::new(ConfigService::new())
    }
}

async fn next_stream_msg(stream: &mut Option<zbus::MessageStream>) -> Option<zbus::Message> {
    match stream.as_mut() {
        Some(s) => match s.next().await {
            Some(Ok(msg)) => Some(msg),
            _ => {
                *stream = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

async fn setup_mpris_streams() -> (Option<zbus::MessageStream>, Option<zbus::MessageStream>) {
    let Some(conn) = get_session_conn().await else {
        return (None, None);
    };

    let seek_stream = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.mpris.MediaPlayer2.Player")
        .ok()
        .and_then(|b| b.member("Seeked").ok())
        .map(|b| b.build());
    let seek_stream = match seek_stream {
        Some(rule) => zbus::MessageStream::for_match_rule(rule, &conn, Some(32))
            .await
            .ok(),
        None => None,
    };

    let props_stream = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus.Properties")
        .ok()
        .and_then(|b| b.member("PropertiesChanged").ok())
        .and_then(|b| b.path("/org/mpris/MediaPlayer2").ok())
        .map(|b| b.build());
    let props_stream = match props_stream {
        Some(rule) => zbus::MessageStream::for_match_rule(rule, &conn, Some(64))
            .await
            .ok(),
        None => None,
    };

    (seek_stream, props_stream)
}

#[derive(Debug, Clone)]
struct PlayerPositionState {
    track_key: String,
    last_live_pos: Option<i64>,
    anchor_micros: i64,
    anchor_at: Instant,
    epoch: u64,
    was_playing: bool,
    last_applied_seek_epoch: u64,
}

impl PlayerPositionState {
    fn new(
        track_key: String,
        live_pos: Option<i64>,
        sampled_at: Instant,
        is_playing: bool,
        latest_seek: Option<(i64, Instant, u64)>,
    ) -> Self {
        let (anchor_micros, anchor_at, seek_epoch) = match latest_seek {
            Some((seek_pos, seek_at, ep)) => (seek_pos.max(0), seek_at, ep),
            None => (live_pos.unwrap_or(0).max(0), sampled_at, 0),
        };
        Self {
            track_key,
            last_live_pos: live_pos,
            anchor_micros,
            anchor_at,
            epoch: 1,
            was_playing: is_playing,
            last_applied_seek_epoch: seek_epoch,
        }
    }

    fn extrapolated_at(&self, now: Instant, playback_rate: f64, length_micros: Option<i64>) -> i64 {
        let base = self.anchor_micros.max(0) as u64;
        let next = if self.was_playing {
            let elapsed = now.saturating_duration_since(self.anchor_at);
            let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
                playback_rate
            } else {
                1.0
            };
            let delta = (elapsed.as_secs_f64() * 1_000_000.0 * rate).round() as u64;
            base.saturating_add(delta)
        } else {
            base
        };
        let clamped = length_micros
            .filter(|&len| len > 0)
            .map_or(next, |len| next.min(len as u64));
        clamped.min(i64::MAX as u64) as i64
    }

    fn reconcile(
        &mut self,
        track_key: &str,
        live_pos: Option<i64>,
        sampled_at: Instant,
        is_playing: bool,
        playback_rate: f64,
        length_micros: Option<i64>,
        latest_seek: Option<(i64, Instant, u64)>,
    ) -> (i64, Instant, u64) {
        let new_seek = latest_seek.filter(|(_, _, ep)| *ep > self.last_applied_seek_epoch);

        if self.track_key != track_key {
            self.track_key = track_key.to_string();
            self.last_live_pos = live_pos;
            self.was_playing = is_playing;
            self.epoch = self.epoch.wrapping_add(1);
            if let Some((seek_pos, seek_at, ep)) = new_seek {
                self.anchor_micros = seek_pos.max(0);
                self.anchor_at = seek_at;
                self.last_applied_seek_epoch = ep;
            } else {
                self.anchor_micros = live_pos.unwrap_or(0).max(0);
                self.anchor_at = sampled_at;
            }
            return (self.anchor_micros, self.anchor_at, self.epoch);
        }

        if let Some((seek_pos, seek_at, ep)) = new_seek {
            self.anchor_micros = seek_pos.max(0);
            self.anchor_at = seek_at;
            self.last_applied_seek_epoch = ep;
            self.last_live_pos = live_pos;
            self.was_playing = is_playing;
            self.epoch = self.epoch.wrapping_add(1);
            return (self.anchor_micros, self.anchor_at, self.epoch);
        }

        let live_changed = live_pos.is_some()
            && live_pos != self.last_live_pos
            && !(live_pos == Some(0)
                && self.last_live_pos.is_none()
                && self.last_applied_seek_epoch > 0);

        if live_changed {
            self.anchor_micros = live_pos.unwrap_or(0).max(0);
            self.anchor_at = sampled_at;
            self.last_live_pos = live_pos;
            if !self.was_playing && is_playing {
                self.epoch = self.epoch.wrapping_add(1);
            }
            self.was_playing = is_playing;
        } else {
            if live_pos.is_some() && self.last_live_pos.is_none() {
                self.last_live_pos = live_pos;
            }
            if self.was_playing && !is_playing {
                self.anchor_micros = self.extrapolated_at(sampled_at, playback_rate, length_micros);
                self.anchor_at = sampled_at;
                self.was_playing = false;
                self.epoch = self.epoch.wrapping_add(1);
            } else if !self.was_playing && is_playing {
                self.anchor_at = sampled_at;
                self.was_playing = true;
                self.epoch = self.epoch.wrapping_add(1);
            }
        }

        (self.anchor_micros, self.anchor_at, self.epoch)
    }
}

fn decode_seek_payload(msg: &zbus::Message) -> Option<i64> {
    if let Ok(pos) = msg.body().deserialize::<i64>() {
        return Some(pos);
    }
    if let Ok(pos) = msg.body().deserialize::<i32>() {
        return Some(pos as i64);
    }
    msg.body().deserialize::<u64>().ok().map(|p| p as i64)
}

async fn query_live_position(connection: &Connection, mpris_name: &str) -> Option<i64> {
    let reply = tokio::time::timeout(
        Duration::from_millis(300),
        connection.call_method(
            Some(mpris_name),
            "/org/mpris/MediaPlayer2",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.mpris.MediaPlayer2.Player", "Position"),
        ),
    )
    .await
    .ok()?
    .ok()?;
    let val = reply
        .body()
        .deserialize::<zbus::zvariant::OwnedValue>()
        .ok()?;
    extract_i64_value(&val)
}

async fn run_mpris_listener(inner: Arc<MprisInner>, config: ConfigService) {
    let (mut seek_stream, mut props_stream) = setup_mpris_streams().await;
    let mut seek_epoch: u64 = 0;
    let mut recent_seeks: HashMap<String, (i64, Instant, u64)> = HashMap::new();
    let mut ui_seeks: HashMap<String, (i64, Instant, u64)> = HashMap::new();
    let mut position_states: HashMap<String, PlayerPositionState> = HashMap::new();

    loop {
        let now = Instant::now();
        recent_seeks
            .retain(|_, (_, at, _)| now.saturating_duration_since(*at) < Duration::from_secs(10));
        ui_seeks
            .retain(|_, (_, at, _)| now.saturating_duration_since(*at) < Duration::from_secs(10));
        for (bus, micros, at) in drain_ui_seeks() {
            seek_epoch = seek_epoch.wrapping_add(1);
            ui_seeks.insert(bus, (micros, at, seek_epoch));
        }

        let allowed = config.get().mpris.players.clone();
        let current_players =
            poll_all_players_dbus(&allowed, &recent_seeks, &ui_seeks, &mut position_states).await;
        let is_playing = current_players.iter().any(|p| p.is_playing);
        inner.players.set(current_players);

        let delay = if is_playing {
            Duration::from_millis(500)
        } else {
            Duration::from_millis(1500)
        };

        tokio::select! {
            msg = next_stream_msg(&mut seek_stream) => {
                if let Some(msg) = msg {
                    if let (Some(pos), Some(sender)) = (
                        decode_seek_payload(&msg),
                        msg.header().sender().map(|s| s.as_str().to_string()),
                    ) {
                        seek_epoch = seek_epoch.wrapping_add(1);
                        recent_seeks.insert(sender, (pos, Instant::now(), seek_epoch));
                    }
                }
            }
            msg = next_stream_msg(&mut props_stream) => {
                if let Some(msg) = msg
                    && let Ok((iface, changed, _)) = msg.body().deserialize::<(
                        String,
                        HashMap<String, zbus::zvariant::OwnedValue>,
                        Vec<String>,
                    )>()
                    && iface == "org.mpris.MediaPlayer2.Player"
                    && let Some(pos) = changed.get("Position").and_then(|v| extract_i64_value(v))
                    && let Some(sender) = msg.header().sender().map(|s| s.as_str().to_string())
                {
                    seek_epoch = seek_epoch.wrapping_add(1);
                    recent_seeks.insert(sender, (pos, Instant::now(), seek_epoch));
                }
            }
            _ = refresh_notify().notified() => {}
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

async fn resolve_name_owner(connection: &Connection, name: &str) -> Option<String> {
    let reply = tokio::time::timeout(
        Duration::from_millis(150),
        connection.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetNameOwner",
            &(name,),
        ),
    )
    .await
    .ok()?
    .ok()?;
    reply.body().deserialize::<String>().ok()
}

async fn poll_single_player(
    connection: &Connection,
    mpris_name: String,
    recent_seeks: &HashMap<String, (i64, Instant, u64)>,
    ui_seeks: &HashMap<String, (i64, Instant, u64)>,
    prior_state: Option<PlayerPositionState>,
) -> Option<(String, MediaTrack, PlayerPositionState)> {
    let builder = MediaPlayer2PlayerProxy::builder(connection)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .destination(mpris_name.as_str())
        .ok()?;
    let proxy = tokio::time::timeout(Duration::from_millis(800), builder.build())
        .await
        .ok()?
        .ok()?;

    let status = tokio::time::timeout(Duration::from_millis(500), proxy.playback_status())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let is_playing = status == "Playing";

    let metadata = tokio::time::timeout(Duration::from_millis(500), proxy.metadata())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let (title, artist, album, art_url, length_micros) = parse_metadata(&metadata);

    let can_go_next = tokio::time::timeout(Duration::from_millis(300), proxy.can_go_next())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or(true);

    let can_go_previous = tokio::time::timeout(Duration::from_millis(300), proxy.can_go_previous())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or(true);

    let playback_rate = tokio::time::timeout(Duration::from_millis(250), proxy.rate())
        .await
        .ok()
        .and_then(|r| r.ok())
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.0);

    let has_media = !title.is_empty() && title != "Silence";

    let clean_name = {
        let raw_name = mpris_name
            .trim_start_matches("org.mpris.MediaPlayer2.")
            .split('.')
            .next()
            .unwrap_or("Player");

        match raw_name.to_lowercase().as_str() {
            "spotify" => "Spotify".to_string(),
            "fastpotify" => "Fastpotify".to_string(),
            "firefox" => "Firefox".to_string(),
            "chromium" => "Chromium".to_string(),
            "chrome" => "Chrome".to_string(),
            "vlc" => "VLC".to_string(),
            "mpv" => "mpv".to_string(),
            "rhythmbox" => "Rhythmbox".to_string(),
            "cider" => "Cider".to_string(),
            "amberol" => "Amberol".to_string(),
            _ => raw_name.to_string(),
        }
    };

    let local_art_path = if let Some(url) = &art_url {
        resolve_art_url(url).await
    } else {
        None
    };

    // Query live Position last right before sampling the monotonic clock.
    let live_pos = query_live_position(connection, &mpris_name).await;
    let sampled_at = Instant::now();

    let final_bus_name = if mpris_name.to_lowercase().contains("spotify") {
        "org.mpris.MediaPlayer2.spotify".to_string()
    } else {
        mpris_name.clone()
    };

    let dbus_seek = if !recent_seeks.is_empty() {
        resolve_name_owner(connection, &mpris_name)
            .await
            .and_then(|owner| recent_seeks.get(&owner).copied())
    } else {
        None
    };
    let ui_seek = ui_seeks
        .get(&mpris_name)
        .or_else(|| ui_seeks.get(&final_bus_name))
        .copied();
    let latest_seek = match (dbus_seek, ui_seek) {
        (Some(d), Some(u)) => Some(if u.2 >= d.2 { u } else { d }),
        (Some(d), None) => Some(d),
        (None, Some(u)) => Some(u),
        (None, None) => None,
    };

    let track_key = format!("{} - {}", title, artist);
    let mut state = prior_state.unwrap_or_else(|| {
        PlayerPositionState::new(
            track_key.clone(),
            live_pos,
            sampled_at,
            is_playing,
            latest_seek,
        )
    });
    let (anchor_micros, anchor_at, position_epoch) = state.reconcile(
        &track_key,
        live_pos,
        sampled_at,
        is_playing,
        playback_rate,
        length_micros,
        latest_seek,
    );

    let track = MediaTrack {
        bus_name: final_bus_name,
        title,
        artist,
        album,
        art_url,
        local_art_path,
        is_playing,
        can_go_next,
        can_go_previous,
        player_name: clean_name,
        has_media,
        position_micros: Some(anchor_micros),
        position_sampled_at: Some(anchor_at),
        playback_rate,
        position_epoch,
        length_micros,
    };
    Some((mpris_name, track, state))
}

fn is_allowed_player(dbus_name: &str, allowed: &[String]) -> bool {
    let lower_bus = dbus_name.to_lowercase();
    let clean_id = lower_bus
        .strip_prefix("org.mpris.mediaplayer2.")
        .unwrap_or(&lower_bus);

    allowed.iter().any(|allowed_item| {
        let item_lower = allowed_item.trim().to_lowercase();
        if item_lower.is_empty() {
            return false;
        }
        let clean_item = item_lower
            .strip_prefix("org.mpris.mediaplayer2.")
            .unwrap_or(&item_lower);

        clean_id.contains(clean_item) || lower_bus.contains(&item_lower)
    })
}

async fn poll_all_players_dbus(
    allowed_players: &[String],
    recent_seeks: &HashMap<String, (i64, Instant, u64)>,
    ui_seeks: &HashMap<String, (i64, Instant, u64)>,
    position_states: &mut HashMap<String, PlayerPositionState>,
) -> Vec<MediaTrack> {
    let connection = match get_session_conn().await {
        Some(conn) => conn,
        None => return Vec::new(),
    };

    let list_call = connection.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "ListNames",
        &(),
    );

    let reply = match tokio::time::timeout(Duration::from_millis(2000), list_call)
        .await
        .ok()
        .and_then(|r| r.ok())
    {
        Some(rep) => rep,
        None => return Vec::new(),
    };

    let names: Vec<String> = match reply.body().deserialize().ok() {
        Some(n) => n,
        None => return Vec::new(),
    };

    let mpris_names: Vec<String> = names
        .into_iter()
        .filter(|name| {
            let n = name.to_lowercase();
            n.starts_with("org.mpris.mediaplayer2.")
                && !n.ends_with(".playerctld")
                && is_allowed_player(&n, allowed_players)
        })
        .collect();

    let futures = mpris_names.into_iter().map(|name| {
        let prior = position_states.remove(&name);
        poll_single_player(&connection, name, recent_seeks, ui_seeks, prior)
    });

    let results = futures::future::join_all(futures).await;
    let mut players = Vec::new();
    for (raw_name, track, state) in results.into_iter().flatten() {
        position_states.insert(raw_name, state);
        players.push(track);
    }

    players.sort_by_key(|p| !p.is_playing);
    players
}

async fn resolve_art_url(url: &str) -> Option<String> {
    if url.starts_with("file://") {
        let path = reqwest::Url::parse(url).ok()?.to_file_path().ok()?;
        return path.is_file().then(|| path.to_string_lossy().into_owned());
    }
    if Path::new(url).is_absolute() {
        return Path::new(url).is_file().then(|| url.to_string());
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    let cache_path = format!("/tmp/capsule_art_{}.jpg", &hash[..16]);
    if Path::new(&cache_path).is_file() {
        return Some(cache_path);
    }
    let client = crate::infra::http::shared_client();
    let bytes = client
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    if !crate::infra::cache::is_valid_image_bytes(&bytes) {
        return None;
    }
    let pending_path = format!("{cache_path}.pending");
    tokio::fs::write(&pending_path, bytes).await.ok()?;
    tokio::fs::rename(&pending_path, &cache_path).await.ok()?;
    Some(cache_path)
}

fn extract_track_id(v: &Value<'static>) -> Option<String> {
    match v {
        Value::ObjectPath(p) => Some(p.as_str().to_string()),
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => v
            .downcast_ref::<zbus::zvariant::ObjectPath>()
            .ok()
            .map(|p| p.as_str().to_string())
            .or_else(|| extract_string(v)),
    }
}

fn extract_string(v: &Value<'static>) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => v
            .downcast_ref::<String>()
            .ok()
            .map(|s| s.to_string())
            .or_else(|| v.downcast_ref::<&str>().ok().map(|s| s.to_string())),
    }
}

fn parse_metadata(
    meta: &HashMap<String, Value<'static>>,
) -> (String, String, String, Option<String>, Option<i64>) {
    let title = meta
        .get("xesam:title")
        .and_then(extract_string)
        .unwrap_or_else(|| "Silence".to_string());

    let artist = meta
        .get("xesam:artist")
        .and_then(|v| match v {
            Value::Array(arr) => {
                let artists: Vec<String> = arr.iter().filter_map(extract_string).collect();
                if artists.is_empty() {
                    None
                } else {
                    Some(artists.join(", "))
                }
            }
            _ => extract_string(v),
        })
        .unwrap_or_else(|| "No media playing".to_string());

    let album = meta
        .get("xesam:album")
        .and_then(extract_string)
        .unwrap_or_default();

    let art_url = meta.get("mpris:artUrl").and_then(extract_string);

    let length_micros = meta.get("mpris:length").and_then(extract_i64);

    (title, artist, album, art_url, length_micros)
}

fn extract_i64_value(v: &Value<'_>) -> Option<i64> {
    match v {
        Value::I64(i) => Some(*i),
        Value::U64(u) => Some(*u as i64),
        Value::I32(i) => Some(*i as i64),
        Value::U32(u) => Some(*u as i64),
        _ => v
            .downcast_ref::<i64>()
            .ok()
            .or_else(|| v.downcast_ref::<u64>().ok().map(|u| u as i64)),
    }
}

fn extract_i64(v: &Value<'static>) -> Option<i64> {
    extract_i64_value(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_artwork_accepts_encoded_file_urls_and_absolute_paths() {
        let directory =
            std::env::temp_dir().join(format!("capsule-art-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("artwork fixture directory");
        let path = directory.join("cover with spaces.png");
        image::RgbaImage::new(2, 2)
            .save(&path)
            .expect("artwork fixture");
        let url = reqwest::Url::from_file_path(&path).expect("file URL");
        assert!(url.as_str().contains("%20"));
        let expected = Some(path.to_string_lossy().into_owned());
        assert_eq!(resolve_art_url(url.as_str()).await, expected);
        assert_eq!(resolve_art_url(&path.to_string_lossy()).await, expected);
        std::fs::remove_dir_all(directory).expect("clean artwork fixtures");
        assert_eq!(resolve_art_url(url.as_str()).await, None);
    }

    #[test]
    fn test_is_allowed_player() {
        let allowed = vec!["spotify".to_string(), "fastpotify".to_string()];
        assert!(is_allowed_player(
            "org.mpris.MediaPlayer2.spotify",
            &allowed
        ));
        assert!(is_allowed_player(
            "org.mpris.MediaPlayer2.spotify.instance_1",
            &allowed
        ));
        assert!(is_allowed_player(
            "org.mpris.MediaPlayer2.Fastpotify",
            &allowed
        ));
        assert!(!is_allowed_player(
            "org.mpris.MediaPlayer2.firefox.instance_1",
            &allowed
        ));
        assert!(!is_allowed_player(
            "org.mpris.MediaPlayer2.chromium",
            &allowed
        ));
    }

    #[test]
    fn current_position_extrapolates_with_rate_and_clamps() {
        let sampled_at = Instant::now();
        let mut track = MediaTrack {
            is_playing: true,
            position_micros: Some(10_000_000),
            position_sampled_at: Some(sampled_at),
            playback_rate: 1.5,
            length_micros: Some(15_000_000),
            ..Default::default()
        };
        assert_eq!(
            track.position_at(sampled_at + Duration::from_secs(2)),
            Duration::from_secs(13)
        );
        assert_eq!(
            track.position_at(sampled_at + Duration::from_secs(10)),
            Duration::from_secs(15)
        );

        track.is_playing = false;
        assert_eq!(
            track.position_at(sampled_at + Duration::from_secs(5)),
            Duration::from_secs(10)
        );
    }

    #[test]
    fn media_track_equality_ignores_sampled_at_but_tracks_seek_epoch() {
        let t1 = Instant::now();
        let t2 = t1 + Duration::from_millis(500);
        let a = MediaTrack {
            position_micros: Some(5_000_000),
            position_sampled_at: Some(t1),
            position_epoch: 1,
            ..Default::default()
        };
        let mut b = MediaTrack {
            position_sampled_at: Some(t2),
            ..a.clone()
        };
        assert_eq!(a, b);
        b.position_epoch = 2;
        assert_ne!(a, b);
    }

    #[test]
    fn stale_zero_player_preserves_seek_anchor_and_pause_resume() {
        let t0 = Instant::now();
        let mut state = PlayerPositionState::new("Song - Artist".into(), Some(0), t0, true, None);
        assert_eq!(
            state.reconcile("Song - Artist", Some(0), t0, true, 1.0, None, None),
            (0, t0, 1)
        );

        // Player emits Seeked(90s) while its Position property keeps reporting 0.
        let seek_at = t0 + Duration::from_secs(3);
        let (pos, at, ep1) = state.reconcile(
            "Song - Artist",
            Some(0),
            seek_at,
            true,
            1.0,
            Some(200_000_000),
            Some((90_000_000, seek_at, 1)),
        );
        assert_eq!(pos, 90_000_000);
        assert_eq!(at, seek_at);
        assert!(ep1 > 1);

        // Subsequent polls still returning live_pos = Some(0) keep the 90s anchor intact.
        let later = seek_at + Duration::from_secs(5);
        assert_eq!(
            state.reconcile(
                "Song - Artist",
                Some(0),
                later,
                true,
                1.0,
                Some(200_000_000),
                None,
            ),
            (90_000_000, seek_at, ep1)
        );

        // Pausing freezes the extrapolated 95s position cleanly; resuming restarts from 95s.
        let (paused_pos, paused_at, ep2) = state.reconcile(
            "Song - Artist",
            Some(0),
            later,
            false,
            1.0,
            Some(200_000_000),
            None,
        );
        assert_eq!(paused_pos, 95_000_000);
        assert_eq!(paused_at, later);
        assert!(ep2 > ep1);

        let resumed_at = later + Duration::from_secs(4);
        let (res_pos, res_at, ep3) = state.reconcile(
            "Song - Artist",
            Some(0),
            resumed_at,
            true,
            1.0,
            Some(200_000_000),
            None,
        );
        assert_eq!(res_pos, 95_000_000);
        assert_eq!(res_at, resumed_at);
        assert!(ep3 > ep2);
    }

    #[test]
    fn advancing_player_and_track_change_update_anchor() {
        let t0 = Instant::now();
        let mut state =
            PlayerPositionState::new("Track A - Artist".into(), Some(1_000_000), t0, true, None);
        let t1 = t0 + Duration::from_secs(1);
        assert_eq!(
            state.reconcile(
                "Track A - Artist",
                Some(2_000_000),
                t1,
                true,
                1.0,
                None,
                None
            ),
            (2_000_000, t1, 1)
        );

        let t2 = t1 + Duration::from_secs(1);
        let (new_pos, new_at, new_ep) =
            state.reconcile("Track B - Artist", Some(0), t2, true, 1.0, None, None);
        assert_eq!(new_pos, 0);
        assert_eq!(new_at, t2);
        assert_eq!(new_ep, 2);
    }
}
