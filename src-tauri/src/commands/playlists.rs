//! Thin playlist commands; all logic lives in `db`.

use crate::db::{Db, Playlist, PlaylistDetail};
use crate::playlist_io::{self, ExportTrack};
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_playlists(db: State<'_, Arc<Db>>) -> Result<Vec<Playlist>, String> {
    db.list_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_playlist(db: State<'_, Arc<Db>>, id: i64) -> Result<Option<PlaylistDetail>, String> {
    db.playlist_detail(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_playlist(db: State<'_, Arc<Db>>, name: String) -> Result<Playlist, String> {
    db.create_playlist(&name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_playlist(db: State<'_, Arc<Db>>, id: i64, name: String) -> Result<bool, String> {
    db.rename_playlist(id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_playlist(db: State<'_, Arc<Db>>, id: i64) -> Result<bool, String> {
    db.delete_playlist(id).map_err(|e| e.to_string())
}

/// Returns how many tracks were actually added.
#[tauri::command]
pub fn add_to_playlist(db: State<'_, Arc<Db>>, id: i64, track_ids: Vec<i64>) -> Result<usize, String> {
    db.add_to_playlist(id, &track_ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_from_playlist(db: State<'_, Arc<Db>>, id: i64, entry_id: i64) -> Result<bool, String> {
    db.remove_from_playlist(id, entry_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reorder_playlist(db: State<'_, Arc<Db>>, id: i64, entry_ids: Vec<i64>) -> Result<(), String> {
    db.reorder_playlist(id, &entry_ids).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub playlist: Playlist,
    pub imported: usize,
    /// Entries in the file that couldn't be matched to a song in the library.
    pub missing: Vec<String>,
}

/// Write a playlist as M3U8. Tracks under the file's folder are stored relative to it.
/// Resolves to the number of tracks written.
#[tauri::command]
pub fn export_playlist(db: State<'_, Arc<Db>>, id: i64, path: String) -> Result<usize, String> {
    let detail = db.playlist_detail(id).map_err(|e| e.to_string())?.ok_or("Playlist not found")?;
    let tracks: Vec<_> = detail
        .entries
        .iter()
        .map(|e| ExportTrack { path: &e.track.path, title: &e.track.title, artist: &e.track.artist, duration_ms: e.track.duration_ms })
        .collect();
    let text = playlist_io::format_m3u8(&detail.playlist.name, &tracks, Path::new(&path).parent());
    std::fs::write(&path, text).map_err(|e| format!("Couldn't write {path}: {e}"))?;
    Ok(tracks.len())
}

/// Read an M3U/M3U8/PLS file into a new playlist, matching entries against the library.
#[tauri::command]
pub fn import_playlist(db: State<'_, Arc<Db>>, path: String) -> Result<ImportResult, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Couldn't read {path}: {e}"))?;
    let file = Path::new(&path);
    let is_pls = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("pls"));
    let parsed = playlist_io::parse(&playlist_io::decode(&bytes), is_pls);
    if parsed.entries.is_empty() {
        return Err("That file doesn't contain any songs".into());
    }
    let matcher = playlist_io::Matcher::new(db.import_candidates().map_err(|e| e.to_string())?);
    let (mut ids, mut missing) = (Vec::new(), Vec::new());
    for entry in &parsed.entries {
        match matcher.resolve(entry, file.parent()) {
            Some(id) => ids.push(id),
            None => missing.push(entry.label.clone().unwrap_or_else(|| entry.location.clone())),
        }
    }
    let name = parsed
        .name
        .or_else(|| file.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Imported playlist".into());
    let playlist = db.create_playlist_with(&name, &ids).map_err(|e| e.to_string())?;
    Ok(ImportResult { playlist, imported: ids.len(), missing })
}
