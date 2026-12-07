//! Lyrics commands: cache lookup in `db::lyrics`, network in `lrclib`.

use crate::db::{Db, Track};
use crate::lrclib::{self, LyricLine, Query, Record};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub instrumental: bool,
    pub plain: Option<String>,
    /// Timed lines, if a synced version exists.
    pub synced: Option<Vec<LyricLine>>,
}

fn to_lyrics(record: Record) -> Option<Lyrics> {
    let synced = record.synced_lyrics.as_deref().map(lrclib::parse_lrc).filter(|l| !l.is_empty());
    let plain = record.plain_lyrics.filter(|p| !p.trim().is_empty()).or_else(|| {
        let lines = synced.as_ref()?;
        Some(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"))
    });
    (record.instrumental || plain.is_some()).then_some(Lyrics { instrumental: record.instrumental, plain, synced })
}

/// "Song (ft. Name)" without its bracketed featured-artist text, which LRCLIB titles often omit.
fn without_feat(title: &str) -> &str {
    let lower = title.to_ascii_lowercase();
    ["(ft.", "(feat.", "[ft.", "[feat.", "(with "]
        .iter()
        .filter_map(|tag| lower.find(tag))
        .min()
        .map(|at| title[..at].trim_end())
        .filter(|t| !t.is_empty())
        .unwrap_or(title)
}

fn lookup(db: &Db, track: &Track, refresh: bool) -> Result<Option<Lyrics>, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_secs() as i64)
        .unwrap_or(0);
    let duration_secs = ((track.duration_ms.max(0) + 500) / 1000) as u64;
    let primary = track.artists.first().map_or(track.artist.as_str(), String::as_str);
    let query = Query {
        title: &track.title,
        plain_title: without_feat(&track.title),
        artist: &track.artist,
        primary_artist: primary,
        // The scanner's placeholder would only spoil the match.
        album: match track.album.as_str() {
            "Unknown Album" => "",
            other => other,
        },
        duration_secs,
    };
    if track.artist == "Unknown Artist" {
        return Err("This song has no artist tag, so its lyrics can't be looked up.".into());
    }
    let key = [query.title, query.artist, query.album, &duration_secs.to_string()]
        .join("\u{1f}")
        .to_lowercase();

    let fail = |e: rusqlite::Error| e.to_string();
    if !refresh && db.lyrics_cache_enabled().map_err(fail)? {
        if let Some(saved) = db.cached_lyrics(&key, now).map_err(fail)? {
            return Ok(saved.and_then(to_lyrics));
        }
    }
    let record = lrclib::fetch_lyrics(&query)?;
    db.save_lyrics(&key, record.as_ref(), now).map_err(fail)?;
    Ok(record.and_then(to_lyrics))
}

/// Lyrics for one track, or `None` if there are none. `refresh` ignores anything cached.
/// Called only while the lyrics page is open.
#[tauri::command]
pub async fn get_lyrics(db: State<'_, Arc<Db>>, id: i64, refresh: bool) -> Result<Option<Lyrics>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let track = db.get_track(id).map_err(|e| e.to_string())?.ok_or("Song is no longer in the library.")?;
        lookup(&db, &track, refresh)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_lyrics_cache_count(db: State<'_, Arc<Db>>) -> Result<i64, String> {
    db.lyrics_cache_count().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_lyrics_cache(db: State<'_, Arc<Db>>) -> Result<(), String> {
    db.clear_lyrics_cache().map_err(|e| e.to_string())
}
