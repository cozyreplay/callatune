//! Thin commands for the mini player window; logic lives in `mini_player`.

use crate::mini_player;
use tauri::AppHandle;

/// Switch to the mini player (the main window goes to the background).
#[tauri::command]
pub fn open_mini_player(app: AppHandle) -> Result<(), String> {
    mini_player::switch_to_mini(&app)
}

/// Hide just the mini player.
#[tauri::command]
pub fn close_mini_player(app: AppHandle) {
    mini_player::hide_mini(&app);
}

/// Bring the full app back and hide the mini player.
#[tauri::command]
pub fn expand_main_window(app: AppHandle) {
    mini_player::switch_to_main(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
