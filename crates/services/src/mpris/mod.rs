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

fn refresh_notify() -> &'static Notify {
    REFRESH_NOTIFY.get_or_init(Notify::new)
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
        crate::spawn_tokio(async move { poll_all_players_dbus(&allowed, &empty).await })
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
                        if let Ok(Ok(curr_pos)) =
                            tokio::time::timeout(Duration::from_millis(300), proxy.position()).await
                        {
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
            refresh_notify().notify_one();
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

async fn run_mpris_listener(inner: Arc<MprisInner>, config: ConfigService) {
    let (mut seek_stream, mut props_stream) = setup_mpris_streams().await;
    let mut seek_epoch: u64 = 0;
    let mut recent_seeks: HashMap<String, (i64, Instant, u64)> = HashMap::new();

    loop {
        let now = Instant::now();
        recent_seeks.retain(|_, (_, at, _)| {
            now.saturating_duration_since(*at) < Duration::from_millis(1500)
        });

        let allowed = config.get().mpris.players.clone();
        let current_players = poll_all_players_dbus(&allowed, &recent_seeks).await;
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
                    seek_epoch = seek_epoch.wrapping_add(1);
                    if let (Ok(pos), Some(sender)) = (
                        msg.body().deserialize::<i64>(),
                        msg.header().sender().map(|s| s.as_str().to_string()),
                    ) {
                        recent_seeks.insert(sender, (pos, Instant::now(), seek_epoch));
                    }
                }
            }
            _ = next_stream_msg(&mut props_stream) => {}
            _ = refresh_notify().notified() => {
                seek_epoch = seek_epoch.wrapping_add(1);
            }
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
) -> Option<MediaTrack> {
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

    // Query live Position last (with CacheProperties::No) right before sampling the monotonic clock.
    let live_pos = tokio::time::timeout(Duration::from_millis(300), proxy.position())
        .await
        .ok()
        .and_then(|r| r.ok());
    let sampled_at = Instant::now();

    let recent_seek = if !recent_seeks.is_empty() {
        resolve_name_owner(connection, &mpris_name)
            .await
            .and_then(|owner| recent_seeks.get(&owner).copied())
            .filter(|(_, at, _)| {
                sampled_at.saturating_duration_since(*at) < Duration::from_millis(1000)
            })
    } else {
        None
    };

    let (position_micros, position_sampled_at, position_epoch) = match (live_pos, recent_seek) {
        (Some(pos), Some((_, _, epoch))) => (Some(pos), Some(sampled_at), epoch),
        (Some(pos), None) => (Some(pos), Some(sampled_at), 0),
        (None, Some((seek_pos, seek_at, epoch))) => (Some(seek_pos), Some(seek_at), epoch),
        (None, None) => (None, None, 0),
    };

    let final_bus_name = if mpris_name.to_lowercase().contains("spotify") {
        "org.mpris.MediaPlayer2.spotify".to_string()
    } else {
        mpris_name
    };

    Some(MediaTrack {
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
        position_micros,
        position_sampled_at,
        playback_rate,
        position_epoch,
        length_micros,
    })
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

    let futures = mpris_names
        .into_iter()
        .map(|name| poll_single_player(&connection, name, recent_seeks));

    let results = futures::future::join_all(futures).await;
    let mut players: Vec<MediaTrack> = results.into_iter().flatten().collect();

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

fn extract_i64(v: &Value<'static>) -> Option<i64> {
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
}
