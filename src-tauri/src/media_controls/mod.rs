//! OS media integration (Windows SMTC, macOS Now Playing, Linux MPRIS) via `souvlaki`.
//! Owned by the audio thread: the engine pushes metadata/playback state in, and OS button
//! presses come back as `AudioCmd`s over the same channel the UI commands use.

use crate::audio::AudioCmd;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use std::sync::mpsc::Sender;
use std::time::Duration;
use tauri::AppHandle;

/// How far the OS "skip" buttons / arrow seeks jump when no amount is given.
const SEEK_STEP: Duration = Duration::from_secs(10);

pub struct OsMedia {
    controls: MediaControls,
    /// Id of the track whose metadata is currently published.
    track_id: Option<i64>,
    /// Volume last reported to the desktop (only Linux shows it).
    #[cfg(all(unix, not(target_os = "macos")))]
    volume: f32,
}

impl OsMedia {
    /// `hwnd` is the main window's handle (required on Windows, ignored elsewhere).
    /// Returns `None` if the platform integration is unavailable (e.g. no D-Bus session).
    pub fn new(app: AppHandle, hwnd: Option<usize>, tx: Sender<AudioCmd>) -> Option<Self> {
        let config = PlatformConfig {
            display_name: "CallaTune",
            dbus_name: "callatune",
            hwnd: hwnd.map(|h| h as *mut std::ffi::c_void),
        };
        #[cfg(target_os = "windows")]
        if hwnd.is_none() {
            return None;
        }
        let mut controls = MediaControls::new(config).ok()?;
        controls
            .attach(move |event| {
                let cmd = match event {
                    MediaControlEvent::Play => AudioCmd::Resume,
                    MediaControlEvent::Pause | MediaControlEvent::Stop => AudioCmd::Pause,
                    MediaControlEvent::Toggle => AudioCmd::Toggle,
                    MediaControlEvent::Next => AudioCmd::Next,
                    MediaControlEvent::Previous => AudioCmd::Prev,
                    MediaControlEvent::SetPosition(MediaPosition(p)) => {
                        AudioCmd::SeekTo(p.as_millis() as u64)
                    }
                    MediaControlEvent::SeekBy(dir, by) => AudioCmd::SeekBy(signed(dir, by)),
                    MediaControlEvent::Seek(dir) => AudioCmd::SeekBy(signed(dir, SEEK_STEP)),
                    MediaControlEvent::SetVolume(v) => AudioCmd::OsVolume(v as f32),
                    MediaControlEvent::Raise => return crate::mini_player::switch_to_main(&app),
                    MediaControlEvent::Quit => return app.exit(0),
                    _ => return,
                };
                let _ = tx.send(cmd);
            })
            .ok()?;
        Some(Self {
            controls,
            track_id: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            volume: 1.0,
        })
    }

    /// Tell the desktop the volume, if it changed.
    pub fn set_volume(&mut self, volume: f32) {
        #[cfg(all(unix, not(target_os = "macos")))]
        if volume != self.volume {
            self.volume = volume;
            let _ = self.controls.set_volume(f64::from(volume));
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        let _ = volume;
    }

    /// Publish the current track (if it changed) and playback status/position.
    pub fn update(
        &mut self,
        track: Option<&crate::db::Track>,
        playing: Option<bool>,
        position_ms: u64,
    ) {
        let id = track.map(|t| t.id);
        if id != self.track_id {
            self.track_id = id;
            match track {
                Some(t) => {
                    let cover = t.art_path.as_deref().and_then(cover_url);
                    let _ = self.controls.set_metadata(MediaMetadata {
                        title: Some(&t.title),
                        album: Some(&t.album),
                        artist: Some(&t.artist),
                        cover_url: cover.as_deref(),
                        duration: Some(Duration::from_millis(t.duration_ms.max(0) as u64)),
                    });
                }
                None => {
                    let _ = self.controls.set_metadata(MediaMetadata::default());
                }
            }
        }
        let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
        let _ = self.controls.set_playback(match (track, playing) {
            (None, _) | (_, None) => MediaPlayback::Stopped,
            (_, Some(true)) => MediaPlayback::Playing { progress },
            (_, Some(false)) => MediaPlayback::Paused { progress },
        });
    }
}

fn signed(dir: SeekDirection, by: Duration) -> i64 {
    let ms = by.as_millis() as i64;
    if dir == SeekDirection::Backward { -ms } else { ms }
}

/// A `file://` URL for the cached thumbnail. macOS wants a remote-style URL, so it gets none.
fn cover_url(path: &str) -> Option<String> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let mut p = path.replace('\\', "/");
    if let Some(stripped) = p.strip_prefix("//?/") {
        p = stripped.to_string(); // Windows verbatim prefix
    }
    let mut out = String::from("file://");
    if !p.starts_with('/') {
        out.push('/'); // "C:/x" -> "file:///C:/x"
    }
    for b in p.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    Some(out)
}
