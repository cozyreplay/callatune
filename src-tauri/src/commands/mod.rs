pub mod library;
pub mod lyrics;
pub mod mini;
pub mod playback;
pub mod playlists;
pub mod settings;

use crate::db::{Db, Folder, LibraryStats, Track};
use crate::scanner;
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub added: usize,
    pub skipped: usize,
    /// Tracks dropped because their files no longer exist in the folder.
    pub removed: usize,
    /// Tracks whose files were not found or not readable, left in the library to be safe.
    pub kept: usize,
}

/// Scan `path` on a blocking thread (so the IPC thread is never held up), sync the DB with
/// what is on disk, and remember the folder.
async fn scan_and_sync(app: &AppHandle, db: &Arc<Db>, path: String) -> Result<ScanSummary, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        // Never prune against a folder we can't read (e.g. an unplugged drive).
        return Err(format!("Folder not found: {path}"));
    }
    let db = db.clone();
    let art_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("art");
    tauri::async_runtime::spawn_blocking(move || {
        let result = scanner::scan(&root, &art_dir);
        let added = db.upsert_tracks(&result.tracks).map_err(|e| e.to_string())?;
        let seen: HashSet<&str> = result.tracks.iter().map(|t| t.path.as_str()).collect();
        let (removed, kept) = db.prune_missing(&path, &seen).map_err(|e| e.to_string())?;
        db.record_folder_scan(&path).map_err(|e| e.to_string())?;
        Ok(ScanSummary { added, skipped: result.skipped, removed, kept })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scan_library(
    app: AppHandle,
    db: State<'_, Arc<Db>>,
    path: String,
) -> Result<ScanSummary, String> {
    scan_and_sync(&app, db.inner(), path).await
}

#[tauri::command]
pub async fn rescan_folder(
    app: AppHandle,
    db: State<'_, Arc<Db>>,
    id: i64,
) -> Result<ScanSummary, String> {
    let path = db
        .folder_path(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Folder is no longer in the library".to_string())?;
    scan_and_sync(&app, db.inner(), path).await
}

#[tauri::command]
pub fn get_folders(db: State<'_, Arc<Db>>) -> Result<Vec<Folder>, String> {
    db.list_folders().map_err(|e| e.to_string())
}

/// Remove a folder from the app: forgets it and deletes its tracks from the library.
/// Files on disk are never touched. Returns how many tracks were removed.
#[tauri::command]
pub fn remove_folder(db: State<'_, Arc<Db>>, id: i64) -> Result<usize, String> {
    db.remove_folder(id).map_err(|e| e.to_string())
}

/// Wipe the library: stops playback, then deletes every track, folder, play-history row and
/// cached thumbnail. Playlists are kept but emptied. Files on disk are never touched.
/// Returns how many tracks were removed.
#[tauri::command]
pub async fn clear_library(
    app: AppHandle,
    db: State<'_, Arc<Db>>,
    audio: State<'_, crate::audio::AudioHandle>,
) -> Result<usize, String> {
    audio.send(crate::audio::AudioCmd::Reset);
    let removed = db.clear_library().map_err(|e| e.to_string())?;
    let art_dir = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("art");
    let deezer_dir = library::deezer_images_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        scanner::clear_cache(&art_dir)?;
        scanner::clear_cache(&deezer_dir)
    })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Library cleared, but cached artwork couldn't be deleted: {e}"))?;
    Ok(removed)
}

#[tauri::command]
pub fn get_tracks(db: State<'_, Arc<Db>>) -> Result<Vec<Track>, String> {
    db.list_tracks().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_library_stats(db: State<'_, Arc<Db>>) -> Result<LibraryStats, String> {
    db.stats().map_err(|e| e.to_string())
}
