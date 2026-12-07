use crate::infra::cache::BoundedCache;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const LYRICS_CACHE_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub timestamp: Duration,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackLyrics {
    pub track_title: String,
    pub artist_name: String,
    pub synced_lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
}

impl TrackLyrics {
    pub fn get_current_line(&self, position: Duration) -> Option<&str> {
        if self.synced_lines.is_empty() {
            return None;
        }

        let idx = self
            .synced_lines
            .partition_point(|l| l.timestamp <= position);
        if idx > 0 {
            let line = &self.synced_lines[idx - 1];
            if line.text.is_empty() {
                None
            } else {
                Some(&line.text)
            }
        } else {
            None
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct LrclibResponse {
    pub id: Option<u64>,
    pub track_name: Option<String>,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: Option<bool>,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

#[derive(Clone)]
pub struct LyricsService {
    cache: Arc<Mutex<BoundedCache<String, Option<TrackLyrics>>>>,
    fetching: Arc<Mutex<HashSet<String>>>,
}

impl LyricsService {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(BoundedCache::new(LYRICS_CACHE_CAPACITY))),
            fetching: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn get_cached_lyrics(&self, title: &str, artist: &str) -> Option<Option<TrackLyrics>> {
        let clean_title = clean_track_title(title);
        let clean_artist = clean_artist_name(artist);
        let key = format!(
            "{} - {}",
            clean_title.to_lowercase(),
            clean_artist.to_lowercase()
        );
        let raw_key = format!("{} - {}", title.to_lowercase(), artist.to_lowercase());

        if let Ok(mut guard) = self.cache.lock() {
            if let Some(res) = guard.get(&key) {
                return Some(res.clone());
            }
            if let Some(res) = guard.get(&raw_key) {
                return Some(res.clone());
            }
        }
        None
    }

    pub fn fetch_lyrics_in_background(
        &self,
        title: String,
        artist: String,
        album: Option<String>,
        duration_secs: Option<u64>,
    ) {
        if title.is_empty() || title == "Silence" {
            return;
        }

        let clean_title = clean_track_title(&title);
        let clean_artist = clean_artist_name(&artist);
        let key = format!(
            "{} - {}",
            clean_title.to_lowercase(),
            clean_artist.to_lowercase()
        );
        let raw_key = format!("{} - {}", title.to_lowercase(), artist.to_lowercase());

        if let Ok(mut guard) = self.cache.lock() {
            if guard.get(&key).is_some() || guard.get(&raw_key).is_some() {
                return;
            }
        }

        if let Ok(mut guard) = self.fetching.lock() {
            if guard.contains(&key) {
                return;
            }
            guard.insert(key.clone());
        }

        let cache = self.cache.clone();
        let fetching = self.fetching.clone();

        crate::spawn_tokio(async move {
            let client = crate::infra::http::shared_client();
            let result = fetch_lrclib(
                client,
                &clean_title,
                &clean_artist,
                album.as_deref(),
                duration_secs,
            )
            .await;

            if let Ok(mut guard) = cache.lock() {
                guard.insert(key.clone(), result.clone());
                if raw_key != key {
                    guard.insert(raw_key, result);
                }
            }

            if let Ok(mut guard) = fetching.lock() {
                guard.remove(&key);
            }
        });
    }

    pub async fn get_lyrics_for_track(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<u64>,
    ) -> Option<TrackLyrics> {
        if let Some(cached) = self.get_cached_lyrics(title, artist) {
            return cached;
        }

        self.fetch_lyrics_in_background(
            title.to_string(),
            artist.to_string(),
            album.map(|s| s.to_string()),
            duration_secs,
        );

        None
    }
}

impl Default for LyricsService {
    fn default() -> Self {
        Self::new()
    }
}

pub fn clean_track_title(title: &str) -> String {
    static NOISE_BRACKETS: OnceLock<Option<Regex>> = OnceLock::new();
    static MULTISPACE: OnceLock<Option<Regex>> = OnceLock::new();

    let noise_re = NOISE_BRACKETS.get_or_init(|| {
        Regex::new(
            r"(?i)\s*[\(\[]([^()\[\]]*\b(?:official\s+(?:music\s+|lyric\s+)?(?:video|audio)|lyric\s+video|lyrics?|audio|hd|hq|4k|mv|visualizer|explicit|remaster(?:ed)?(?:\s+\d{4})?)\b[^()\[\]]*)[\)\]]",
        )
        .ok()
    });
    let space_re = MULTISPACE.get_or_init(|| Regex::new(r"\s{2,}").ok());

    let trimmed = title.trim();
    let stripped = match noise_re {
        Some(re) => re.replace_all(trimmed, ""),
        None => std::borrow::Cow::Borrowed(trimmed),
    };
    let collapsed = match space_re {
        Some(re) => re.replace_all(stripped.trim(), " "),
        None => std::borrow::Cow::Borrowed(stripped.trim()),
    };
    let cleaned = collapsed
        .trim_end_matches(|c: char| c.is_whitespace() || c == '-')
        .trim()
        .to_string();

    if cleaned.is_empty() {
        trimmed.to_string()
    } else {
        cleaned
    }
}

pub fn clean_artist_name(artist: &str) -> String {
    let trimmed = artist.trim();
    let lower = trimmed.to_lowercase();
    if let Some(pos) = lower.rfind(" - topic") {
        if pos + " - topic".len() == lower.len() {
            return trimmed[..pos].trim().to_string();
        }
    }
    trimmed.to_string()
}

fn response_to_track_lyrics(
    data: LrclibResponse,
    title: &str,
    artist: &str,
) -> Option<TrackLyrics> {
    if data.instrumental == Some(true) {
        return None;
    }
    let synced = data.synced_lyrics.as_deref()?.trim();
    if synced.is_empty() {
        return None;
    }
    let lines = parse_lrc(synced);
    if lines.is_empty() {
        return None;
    }
    Some(TrackLyrics {
        track_title: title.to_string(),
        artist_name: artist.to_string(),
        synced_lines: lines,
        plain_lyrics: data.plain_lyrics,
    })
}

fn select_best_synced_candidate(
    items: Vec<LrclibResponse>,
    title: &str,
    artist: &str,
    duration_secs: Option<u64>,
) -> Option<TrackLyrics> {
    const MAX_DURATION_DRIFT_SECS: f64 = 12.0;
    let target_title = clean_track_title(title).to_lowercase();
    let target_artist = clean_artist_name(artist).to_lowercase();

    let mut best: Option<(f64, bool, bool, LrclibResponse)> = None;
    for item in items {
        if item.instrumental == Some(true) {
            continue;
        }
        let Some(synced) = item.synced_lyrics.as_deref() else {
            continue;
        };
        if synced.trim().is_empty() || parse_lrc(synced).is_empty() {
            continue;
        }

        let dur_diff = match duration_secs.filter(|&d| d > 0) {
            Some(target_dur) => match item.duration {
                Some(cand_dur) if cand_dur > 0.0 => {
                    let diff = (cand_dur - target_dur as f64).abs();
                    if diff > MAX_DURATION_DRIFT_SECS {
                        continue;
                    }
                    diff
                }
                _ => 6.0,
            },
            None => 0.0,
        };

        let title_match = item
            .track_name
            .as_deref()
            .is_some_and(|t| clean_track_title(t).to_lowercase() == target_title);
        let artist_match = item
            .artist_name
            .as_deref()
            .is_some_and(|a| clean_artist_name(a).to_lowercase() == target_artist);

        let better = match &best {
            None => true,
            Some((best_diff, best_t, best_a, _)) => {
                dur_diff + 0.5 < *best_diff
                    || ((dur_diff - *best_diff).abs() <= 0.5
                        && (title_match, artist_match, -dur_diff) > (*best_t, *best_a, -*best_diff))
            }
        };
        if better {
            best = Some((dur_diff, title_match, artist_match, item));
        }
    }

    best.and_then(|(_, _, _, item)| response_to_track_lyrics(item, title, artist))
}

async fn request_lrclib_get(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<u64>,
) -> Option<TrackLyrics> {
    let mut query = vec![("track_name", title), ("artist_name", artist)];
    if let Some(alb) = album
        && !alb.is_empty()
    {
        query.push(("album_name", alb));
    }
    let dur_str;
    if let Some(dur) = duration_secs
        && dur > 0
    {
        dur_str = dur.to_string();
        query.push(("duration", &dur_str));
    }

    let resp = client
        .get("https://lrclib.net/api/get")
        .query(&query)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data = resp.json::<LrclibResponse>().await.ok()?;
    response_to_track_lyrics(data, title, artist)
}

async fn fetch_lrclib(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<u64>,
) -> Option<TrackLyrics> {
    // Attempt 1: exact GET /api/get with track, artist, album, duration
    if let Some(found) = request_lrclib_get(client, title, artist, album, duration_secs).await {
        return Some(found);
    }

    // Attempt 2: GET /api/get without album name (common when YouTube/players lack accurate album metadata)
    if album.is_some_and(|a| !a.is_empty())
        && let Some(found) = request_lrclib_get(client, title, artist, None, duration_secs).await
    {
        return Some(found);
    }

    // Attempt 3: GET /api/search picking the candidate with matching duration & metadata
    let search_query = vec![("track_name", title), ("artist_name", artist)];
    if let Ok(resp) = client
        .get("https://lrclib.net/api/search")
        .query(&search_query)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(items) = resp.json::<Vec<LrclibResponse>>().await
    {
        return select_best_synced_candidate(items, title, artist, duration_secs);
    }

    None
}

pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    static INLINE_WORD_TS: OnceLock<Option<Regex>> = OnceLock::new();
    let inline_re =
        INLINE_WORD_TS.get_or_init(|| Regex::new(r"<\d{1,3}:\d{2}(?:[.:]\d{1,3})?>").ok());

    let mut lines = Vec::new();
    let mut offset_ms: i64 = 0;

    for line in lrc.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let mut rest = line;
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            if let Some(close_idx) = rest.find(']') {
                let tag = &rest[1..close_idx];
                if let Some(val) = tag
                    .strip_prefix("offset:")
                    .or_else(|| tag.strip_prefix("OFFSET:"))
                {
                    if let Ok(parsed) = val.trim().parse::<i64>() {
                        offset_ms = parsed;
                    }
                } else if let Some(ts) = parse_timestamp(tag) {
                    timestamps.push(ts);
                }
                rest = &rest[close_idx + 1..];
            } else {
                break;
            }
        }

        let stripped = match inline_re {
            Some(re) => re.replace_all(rest, ""),
            None => std::borrow::Cow::Borrowed(rest),
        };
        let text = stripped.trim().to_string();
        for ts in timestamps {
            lines.push(LyricLine {
                timestamp: ts,
                text: text.clone(),
            });
        }
    }

    if offset_ms != 0 {
        for line in &mut lines {
            // Standard LRC offset: positive shifts lyrics earlier (-offset), negative shifts later (+|offset|)
            let shifted = (line.timestamp.as_millis() as i128 - offset_ms as i128).max(0);
            line.timestamp = Duration::from_millis(shifted.min(u64::MAX as i128) as u64);
        }
    }

    lines.sort_by_key(|l| l.timestamp);
    lines
}

fn parse_timestamp(tag: &str) -> Option<Duration> {
    let parts: Vec<&str> = tag.split(':').collect();
    if parts.len() < 2 {
        return None;
    }

    let minutes: u64 = parts[0].trim().parse().ok()?;
    let (seconds, millis): (u64, u64) = if parts.len() >= 3 {
        let secs: u64 = parts[1].trim().parse().ok()?;
        let frac = parts[2].trim();
        (secs, parse_fraction_millis(frac)?)
    } else {
        let seconds_millis = parts[1].trim();
        if let Some(dot_idx) = seconds_millis.find('.') {
            let secs: u64 = seconds_millis[..dot_idx].parse().ok()?;
            let frac = &seconds_millis[dot_idx + 1..];
            (secs, parse_fraction_millis(frac)?)
        } else {
            let secs: u64 = seconds_millis.parse().ok()?;
            (secs, 0)
        }
    };

    Some(Duration::from_millis(
        minutes * 60 * 1000 + seconds * 1000 + millis,
    ))
}

fn parse_fraction_millis(frac: &str) -> Option<u64> {
    match frac.len() {
        0 => Some(0),
        1 => Some(frac.parse::<u64>().ok()? * 100),
        2 => Some(frac.parse::<u64>().ok()? * 10),
        3 => frac.parse::<u64>().ok(),
        _ => frac[..3].parse::<u64>().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_item(title: &str, artist: &str, dur: f64, lrc: &str) -> LrclibResponse {
        LrclibResponse {
            id: None,
            track_name: Some(title.into()),
            artist_name: Some(artist.into()),
            album_name: None,
            duration: Some(dur),
            instrumental: Some(false),
            plain_lyrics: None,
            synced_lyrics: Some(lrc.into()),
        }
    }

    #[test]
    fn clean_title_and_artist_strip_noise_tags() {
        assert_eq!(
            clean_track_title("Blinding Lights (Official Video) [HD]"),
            "Blinding Lights"
        );
        assert_eq!(
            clean_track_title("Bohemian Rhapsody - (Remastered 2011)"),
            "Bohemian Rhapsody"
        );
        assert_eq!(clean_artist_name("Daft Punk - Topic"), "Daft Punk");
    }

    #[test]
    fn parse_lrc_applies_offset_colon_millis_and_strips_inline_tags() {
        let lrc = "[offset:+500]\n[00:01.00]<00:01.10>Hello <00:01.50>world\n[00:03:50]Second";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].timestamp, Duration::from_millis(500));
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(lines[1].timestamp, Duration::from_millis(3000));
        assert_eq!(lines[1].text, "Second");

        let neg = parse_lrc("[offset:-500]\n[00:01.00]Delayed");
        assert_eq!(neg[0].timestamp, Duration::from_millis(1500));
    }

    #[test]
    fn select_best_candidate_prefers_closest_duration_and_rejects_mismatches() {
        let wrong_version = fake_item("Song", "Artist", 260.0, "[00:05.00]Live intro");
        let right_version = fake_item("Song", "Artist", 199.0, "[00:01.00]Studio line");
        let found = select_best_synced_candidate(
            vec![wrong_version.clone(), right_version],
            "Song",
            "Artist",
            Some(200),
        )
        .expect("matching candidate");
        assert_eq!(found.synced_lines[0].text, "Studio line");

        let only_wrong =
            select_best_synced_candidate(vec![wrong_version], "Song", "Artist", Some(200));
        assert!(only_wrong.is_none());
    }
}
