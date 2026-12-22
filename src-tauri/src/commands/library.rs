//! Thin browse/search commands; all logic lives in `db`.

use crate::db::{Charts, AlbumDetail, AlbumSummary, ArtistDetail, ArtistSummary, Db, FileInfo, ImageKind, ListeningStats, SearchResults, Track, TrackStats};
use crate::{deezer, scanner};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn get_artists(db: State<'_, Arc<Db>>) -> Result<Vec<ArtistSummary>, String> {
    db.list_artists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_albums(db: State<'_, Arc<Db>>) -> Result<Vec<AlbumSummary>, String> {
    db.list_albums().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artist_detail(db: State<'_, Arc<Db>>, name: String) -> Result<Option<ArtistDetail>, String> {
    db.artist_detail(&name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_album_detail(
    db: State<'_, Arc<Db>>,
    album: String,
    artist: String,
) -> Result<Option<AlbumDetail>, String> {
    db.album_detail(&album, &artist).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_track(db: State<'_, Arc<Db>>, id: i64) -> Result<Option<Track>, String> {
    db.get_track(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_track_file_info(db: State<'_, Arc<Db>>, id: i64) -> Result<Option<FileInfo>, String> {
    db.file_info(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_track_stats(db: State<'_, Arc<Db>>, id: i64) -> Result<TrackStats, String> {
    db.track_stats(id).map_err(|e| e.to_string())
}

/// Developer mode: adds fake listens of a track (up to 100,000 at once).
#[tauri::command]
pub fn inflate_plays(app: AppHandle, db: State<'_, Arc<Db>>, track_id: i64, count: u32) -> Result<usize, String> {
    use std::time::{SystemTime, UNIX_EPOCH};
    if count == 0 || count > 100_000 {
        return Err("Enter a number between 1 and 100,000.".into());
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let added = db.inflate_plays(track_id, count, now).map_err(|e| e.to_string())?;
    let _ = app.emit("charts://changed", ());
    let _ = app.emit("library-updated", ());
    Ok(added)
}

#[tauri::command]
pub fn get_album_plays(db: State<'_, Arc<Db>>, album: String, artist: String) -> Result<i64, String> {
    db.album_plays(&album, &artist).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_library(
    db: State<'_, Arc<Db>>,
    query: String,
    limit: Option<usize>,
) -> Result<SearchResults, String> {
    db.search(&query, limit.unwrap_or(50).min(200)).map_err(|e| e.to_string())
}

/// Top songs, artists and albums for `range` ("week" | "month" | "year" | "all").
#[tauri::command]
pub fn get_charts(db: State<'_, Arc<Db>>, range: String, limit: Option<usize>) -> Result<Charts, String> {
    let days: Option<i64> = match range.as_str() {
        "week" => Some(7),
        "month" => Some(30),
        "year" => Some(365),
        "all" => None,
        other => return Err(format!("unknown chart range: {other}")),
    };
    let since = days.map(|d| now_secs() - d * 86_400);
    db.charts(since, limit.unwrap_or(10).min(50)).map_err(|e| e.to_string())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_secs() as i64)
        .unwrap_or(0)
}

/// One week's listening recap. `bounds` are the 8 local midnights delimiting its days;
/// `prev_start` is where the comparison week begins.
#[tauri::command]
pub fn get_listening_stats(
    db: State<'_, Arc<Db>>,
    bounds: Vec<i64>,
    prev_start: i64,
) -> Result<ListeningStats, String> {
    if bounds.len() != 8 || bounds.windows(2).any(|w| w[0] >= w[1]) || prev_start >= bounds[0] {
        return Err("invalid week boundaries".into());
    }
    db.listening_stats(&bounds, prev_start, now_secs()).map_err(|e| e.to_string())
}

/// Directory for user-uploaded artist pictures (inside the asset-protocol scope, not wiped by
/// "Remove all songs").
fn artist_images_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("artist_images"))
}

/// Downloaded Deezer pictures, kept apart from uploads so deleting one never affects the other.
pub(super) fn deezer_images_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("deezer_images"))
}

/// Look up one artist's picture on Deezer. Called when the user opens that artist's page; does
/// nothing (no network traffic) unless the settings allow it and nothing is cached. Resolves to
/// true when a new picture was saved.
#[tauri::command]
pub async fn fetch_deezer_avatar(app: AppHandle, db: State<'_, Arc<Db>>, name: String) -> Result<bool, String> {
    let dir = deezer_images_dir(&app)?;
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !db.wants_deezer_avatar(&name, now_secs()).map_err(|e| e.to_string())? {
            return Ok(false);
        }
        let stored = match deezer::fetch_artist_picture(&name)? {
            Some(bytes) => Some(scanner::import_artist_image_bytes(&bytes, &dir)?),
            None => None,
        };
        db.save_deezer_avatar(&name, stored.as_deref(), now_secs()).map_err(|e| e.to_string())?;
        Ok(stored.is_some())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn delete_quietly(path: Option<String>) {
    if let Some(p) = path {
        let _ = std::fs::remove_file(p);
    }
}

/// Use the image at `src_path` as the artist's picture (overrides the default album art).
#[tauri::command]
pub async fn set_artist_image(
    app: AppHandle,
    db: State<'_, Arc<Db>>,
    name: String,
    src_path: String,
    kind: String,
) -> Result<(), String> {
    let kind = ImageKind::parse(&kind)?;
    let dir = artist_images_dir(&app)?;
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let stored = scanner::import_artist_image(Path::new(&src_path), &dir)?;
        let unused = db.set_artist_image(&name, &stored, kind).map_err(|e| e.to_string())?;
        delete_quietly(unused);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Go back to the default (album-art) picture.
#[tauri::command]
pub fn clear_artist_image(db: State<'_, Arc<Db>>, name: String, kind: String) -> Result<(), String> {
    let kind = ImageKind::parse(&kind)?;
    let unused = db.clear_artist_image(&name, kind).map_err(|e| e.to_string())?;
    delete_quietly(unused);
    Ok(())
}
