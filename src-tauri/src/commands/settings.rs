//! Thin settings commands; storage lives in `db::settings`.

use crate::audio::{DspParams, AudioCmd, AudioHandle, CROSSFADE_ALBUM_SETTING, CROSSFADE_SETTING, GAPLESS_SETTING, LISTEN_SETTING, PREV_RESTART_SETTING, SPEED_SETTING};
use crate::db::Db;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub fn get_settings(db: State<'_, Arc<Db>>) -> Result<HashMap<String, String>, String> {
    db.get_settings().map_err(|e| e.to_string())
}

/// Saves a setting. Gapless playback is forwarded to the audio thread. Changing artist separators re-splits every track's artists (off the IPC
/// thread) and emits `library-updated` so views can reload.
#[tauri::command]
pub async fn set_setting(
    app: AppHandle,
    db: State<'_, Arc<Db>>,
    audio: State<'_, AudioHandle>,
    key: String,
    value: String,
) -> Result<(), String> {
    let gapless = (key == GAPLESS_SETTING).then(|| value == "true");
    let engine_setting = ([SPEED_SETTING, PREV_RESTART_SETTING, LISTEN_SETTING, CROSSFADE_SETTING, CROSSFADE_ALBUM_SETTING].contains(&key.as_str())
        || DspParams::handles(&key))
        .then(|| (key.clone(), value.clone()));
    let key_is_window_setting = key.starts_with("mini") || key == "closeBehavior";
    let db = db.inner().clone();
    let artists_changed = tauri::async_runtime::spawn_blocking(move || db.set_setting(&key, &value))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    if let Some(on) = gapless {
        audio.send(AudioCmd::SetGapless(on));
    }
    if let Some((key, value)) = engine_setting {
        audio.send(AudioCmd::Configure { key, value });
    }
    if key_is_window_setting {
        crate::mini_player::apply_settings(&app);
    }
    let _ = app.emit("settings-changed", ());
    if artists_changed {
        let _ = app.emit("library-updated", ());
    }
    Ok(())
}
