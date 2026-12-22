pub mod audio;
pub mod commands;
pub mod db;
pub mod deezer;
#[cfg(target_os = "linux")]
mod linux;
pub mod lrclib;
pub mod media_controls;
pub mod mini_player;
pub mod playlist_io;
pub mod scanner;
#[cfg(target_os = "linux")]
mod tray_linux;

use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Display backend and graphics workarounds; must come before anything starts a thread.
    #[cfg(target_os = "linux")]
    linux::prepare_environment();
    tauri::Builder::default()
        // Must be the first plugin. Launching the app again brings up the running one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| mini_player::switch_to_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = Arc::new(db::Db::open(&dir.join("callatune.db"))?);
            #[cfg(target_os = "windows")]
            let hwnd = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0 as usize);
            #[cfg(not(target_os = "windows"))]
            let hwnd = None;
            app.manage(audio::AudioHandle::spawn(app.handle().clone(), db.clone(), hwnd));
            app.manage(db);
            mini_player::setup(app.handle())?;
            Ok(())
        })
        .on_window_event(mini_player::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::scan_library,
            commands::get_tracks,
            commands::get_library_stats,
            commands::get_folders,
            commands::rescan_folder,
            commands::remove_folder,
            commands::clear_library,
            commands::library::get_artists,
            commands::library::get_albums,
            commands::library::get_artist_detail,
            commands::library::get_album_detail,
            commands::library::get_track,
            commands::library::get_track_stats,
            commands::library::get_album_plays,
            commands::library::inflate_plays,
            commands::library::get_track_file_info,
            commands::library::set_artist_image,
            commands::library::clear_artist_image,
            commands::library::fetch_deezer_avatar,
            commands::library::search_library,
            commands::library::get_charts,
            commands::library::get_listening_stats,
            commands::settings::get_settings,
            commands::settings::set_setting,
            commands::mini::open_mini_player,
            commands::mini::close_mini_player,
            commands::mini::expand_main_window,
            commands::mini::quit_app,
            commands::lyrics::get_lyrics,
            commands::lyrics::get_lyrics_cache_count,
            commands::lyrics::clear_lyrics_cache,
            commands::playlists::get_playlists,
            commands::playlists::get_playlist,
            commands::playlists::create_playlist,
            commands::playlists::rename_playlist,
            commands::playlists::delete_playlist,
            commands::playlists::add_to_playlist,
            commands::playlists::remove_from_playlist,
            commands::playlists::reorder_playlist,
            commands::playlists::export_playlist,
            commands::playlists::import_playlist,
            commands::playback::play_tracks,
            commands::playback::pause,
            commands::playback::resume,
            commands::playback::seek,
            commands::playback::set_volume,
            commands::playback::next_track,
            commands::playback::prev_track,
            commands::playback::queue_add,
            commands::playback::queue_play_next,
            commands::playback::queue_remove,
            commands::playback::queue_clear,
            commands::playback::queue_jump,
            commands::playback::set_shuffle,
            commands::playback::set_repeat,
            commands::playback::get_playback_state,
            commands::playback::get_queue
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Remember the queue and exact position for the next launch.
                app.state::<audio::AudioHandle>().shutdown();
            }
        });
}
