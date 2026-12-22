//! The audio thread. Owns the rodio device sink and player, the queue, and play logging.
//! Everything else talks to it through `AudioCmd` messages; it talks back with Tauri events
//! plus a shared snapshot that commands can read without blocking on the thread.

use super::dsp::{Dsp, DspParams};
use super::fade::{Fade, FadeCtl};
use super::gapless::{Gate, Gated};
use super::queue::{Queue, QueueSnapshot, Repeat};
use crate::db::{Db, Track};
use super::source::AudioSource;
use crate::media_controls::OsMedia;
use rodio::stream::DeviceSinkError;
use rodio::{CpalError, CpalErrorKind, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

const TICK: Duration = Duration::from_millis(250);
/// Defaults for the engine-side playback settings (see `Engine::apply_setting`).
const DEFAULT_PREV_RESTART_SECS: u64 = 3;
const DEFAULT_LISTEN_SECS: u64 = 30;
/// With gapless playback on, the next track is queued once this little of the current one is left.
const PRELOAD_WINDOW: Duration = Duration::from_secs(15);
/// Seeks stop this far short of the end, so the track still finishes normally.
const SEEK_END_MARGIN: Duration = Duration::from_millis(250);
/// Settings key for gapless playback ("true" / "false").
pub const GAPLESS_SETTING: &str = "gapless";
/// Settings keys the audio thread reads: playback speed (0.5–2), seconds into a song after which
/// Previous restarts it (0 = always go back), and seconds heard before a play is logged.
pub const SPEED_SETTING: &str = "playbackSpeed";
pub const PREV_RESTART_SETTING: &str = "prevRestartSeconds";
pub const LISTEN_SETTING: &str = "listenThresholdSeconds";
/// Crossfade length in seconds (0 = off), and whether songs on the same album skip crossfading.
pub const CROSSFADE_SETTING: &str = "crossfadeSeconds";
pub const CROSSFADE_ALBUM_SETTING: &str = "crossfadeSkipAlbum";
const MAX_CROSSFADE_SECS: u64 = 12;
/// A crossfade shorter than this isn't worth starting; the track just ends.
const MIN_CROSSFADE: Duration = Duration::from_millis(100);

/// Settings key holding the saved session (queue, current track, position) as JSON.
const SESSION_KEY: &str = "session.state";
const SESSION_SAVE_EVERY: Duration = Duration::from_secs(5);
/// How often the desktop's media widget is told the position during playback.
const OS_POSITION_EVERY: Duration = Duration::from_secs(1);

pub const EVT_STATE: &str = "playback://state";
pub const EVT_PROGRESS: &str = "playback://progress";
pub const EVT_QUEUE: &str = "queue://changed";
pub const EVT_ERROR: &str = "playback://error";
/// The volume was changed from outside the app, so the UI should remember it.
pub const EVT_VOLUME: &str = "playback://volume";

pub enum AudioCmd {
    /// Replace the queue with these track ids and start at `start` (index into `ids`).
    PlayContext { ids: Vec<i64>, start: usize },
    Pause,
    Resume,
    /// Play/pause toggle (OS media keys).
    Toggle,
    /// Absolute / relative seeks requested by the OS; the engine assigns the sequence number.
    SeekTo(u64),
    SeekBy(i64),
    /// `seq` is echoed back in state and progress events, so the UI can drop stale positions.
    Seek { position_ms: u64, seq: u64 },
    SetVolume(f32),
    /// Volume set from the desktop's media widget.
    OsVolume(f32),
    Next,
    Prev,
    QueueAdd(Vec<i64>),
    QueuePlayNext(Vec<i64>),
    QueueRemove(usize),
    QueueClear,
    QueueJump(usize),
    SetShuffle(bool),
    SetRepeat(Repeat),
    SetGapless(bool),
    /// A changed engine setting (speed, previous-restart, listen threshold), by settings key.
    Configure { key: String, value: String },
    /// Save the session, stop audio and acknowledge on the channel (app exit).
    Shutdown(mpsc::Sender<()>),
    /// Stop and empty the queue without logging the current listen (the library was wiped).
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub status: Status,
    pub track: Option<Track>,
    pub position_ms: u64,
    pub volume: f32,
    /// The latest seek this state reflects.
    pub seek_seq: u64,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self { status: Status::Stopped, track: None, position_ms: 0, volume: 1.0, seek_seq: 0 }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    position_ms: u64,
    seek_seq: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaybackError {
    track_id: Option<i64>,
    message: String,
}

/// What is remembered between launches: the queue, where in it we were, and how far in.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    ids: Vec<i64>,
    current: Option<usize>,
    position_ms: u64,
    shuffle: bool,
    repeat: Repeat,
}

#[derive(Default)]
struct Shared {
    state: PlaybackState,
    queue: QueueSnapshot,
}

/// Opens the default output, raising `lost` if the device later stops working.
fn open_sink(lost: Arc<AtomicBool>) -> Result<MixerDeviceSink, DeviceSinkError> {
    let on_error = move |e: CpalError| {
        eprintln!("audio stream error: {e}");
        if matches!(
            e.kind(),
            CpalErrorKind::DeviceNotAvailable
                | CpalErrorKind::StreamInvalidated
                | CpalErrorKind::HostUnavailable
                | CpalErrorKind::BackendError
        ) {
            lost.store(true, Ordering::Relaxed);
        }
    };
    DeviceSinkBuilder::from_default_device()
        .and_then(|b| b.with_error_callback(on_error).open_sink_or_fallback())
        // Last resort: any other device that will open.
        .or_else(|_| DeviceSinkBuilder::open_default_sink())
}

fn open_source(path: &str) -> Result<AudioSource, String> {
    AudioSource::open(path)
}

/// Opens a file already positioned at `target`; also returns where it really landed.
///
/// Seeking a fresh decoder here, rather than calling `Player::try_seek`, keeps the slow part off
/// the audio callback, leaves playback untouched if the seek fails, and can't hang this thread
/// when the playing source ends mid-request.
fn open_at(path: &str, target: Duration) -> Result<(AudioSource, Duration), String> {
    let mut source = open_source(path)?;
    let target = match source.total_duration() {
        Some(total) => target.min(total.saturating_sub(SEEK_END_MARGIN)),
        None => target,
    };
    if !target.is_zero() {
        source.try_seek(target).map_err(|e| e.to_string())?;
    }
    Ok((source, target))
}

/// Cheap, cloneable-by-reference handle stored in Tauri managed state.
pub struct AudioHandle {
    tx: mpsc::Sender<AudioCmd>,
    shared: Arc<Mutex<Shared>>,
}

impl AudioHandle {
    pub fn spawn(app: AppHandle, db: Arc<Db>, hwnd: Option<usize>) -> Self {
        let (tx, rx) = mpsc::channel();
        let os_tx = tx.clone();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let thread_shared = shared.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let mut engine = Engine::new(app, db, thread_shared);
                engine.os = OsMedia::new(engine.app.clone(), hwnd, os_tx);
                engine.run(rx)
            })
            .expect("failed to spawn audio thread");
        Self { tx, shared }
    }

    /// Fire-and-forget: commands never wait on audio.
    pub fn send(&self, cmd: AudioCmd) {
        let _ = self.tx.send(cmd);
    }

    /// Asks the audio thread to save the session and stop; waits briefly for it to finish.
    pub fn shutdown(&self) {
        let (ack_tx, ack_rx) = mpsc::channel();
        if self.tx.send(AudioCmd::Shutdown(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_secs(2));
        }
    }

    pub fn state(&self) -> PlaybackState {
        self.shared.lock().unwrap().state.clone()
    }

    pub fn queue(&self) -> QueueSnapshot {
        self.shared.lock().unwrap().queue.clone()
    }
}

struct Engine {
    app: AppHandle,
    db: Arc<Db>,
    shared: Arc<Mutex<Shared>>,
    // Must be created on this thread (the cpal stream is not Send); opened lazily.
    sink: Option<MixerDeviceSink>,
    /// Set by the current sink's error callback when its device stops working.
    sink_lost: Arc<AtomicBool>,
    player: Option<Player>,
    /// Fade-out control for the source in `player`.
    fade_ctl: FadeCtl,
    /// The previous track's player while it fades out underneath the new one (crossfade).
    fading: Option<Player>,
    crossfade: Duration,
    crossfade_skip_album: bool,
    /// Where in the track the current player started; its own clock counts from there.
    offset: Duration,
    seek_seq: u64,
    queue: Queue,
    status: Status,
    volume: f32,
    /// Wall-clock time actually spent playing the current track (excludes pauses and seeks).
    listened: Duration,
    last_tick: Instant,
    consecutive_failures: usize,
    gapless: bool,
    preload: Preload,
    speed: f32,
    dsp: Arc<DspParams>,
    prev_restart_after: Duration,
    listen_threshold: Duration,
    os: Option<OsMedia>,
    last_os_update: Instant,
    last_session: String,
    last_session_save: Instant,
}

/// The track queued in the player behind the current one (gapless playback).
enum Preload {
    None,
    Queued(Gate),
    /// The next file wouldn't open; leave it to the normal end-of-track path to report.
    Failed,
}

impl Engine {
    fn new(app: AppHandle, db: Arc<Db>, shared: Arc<Mutex<Shared>>) -> Self {
        let saved = db.get_settings().unwrap_or_default();
        let gapless = saved.get(GAPLESS_SETTING).is_some_and(|v| v == "true");
        let mut engine = Self {
            app,
            db,
            shared,
            sink: None,
            sink_lost: Arc::default(),
            player: None,
            fade_ctl: FadeCtl::default(),
            fading: None,
            crossfade: Duration::ZERO,
            crossfade_skip_album: true,
            offset: Duration::ZERO,
            seek_seq: 0,
            queue: Queue::new(),
            status: Status::Stopped,
            volume: 1.0,
            listened: Duration::ZERO,
            last_tick: Instant::now(),
            consecutive_failures: 0,
            gapless,
            preload: Preload::None,
            speed: 1.0,
            dsp: Arc::new(DspParams::default()),
            prev_restart_after: Duration::from_secs(DEFAULT_PREV_RESTART_SECS),
            listen_threshold: Duration::from_secs(DEFAULT_LISTEN_SECS),
            os: None,
            last_os_update: Instant::now(),
            last_session: String::new(),
            last_session_save: Instant::now(),
        };
        for (key, value) in &saved {
            engine.apply_setting(key, value);
        }
        engine
    }

    /// Applies a changed engine setting; unknown keys and unparsable values are ignored.
    fn apply_setting(&mut self, key: &str, value: &str) {
        match key {
            SPEED_SETTING => {
                if let Ok(v) = value.parse::<f32>() {
                    let v = v.clamp(0.5, 2.0);
                    if (v - self.speed).abs() > f32::EPSILON {
                        self.speed = v;
                        if let Some(p) = &self.player {
                            p.set_speed(v);
                        }
                    }
                }
            }
            PREV_RESTART_SETTING => {
                if let Ok(v) = value.parse::<u64>() {
                    self.prev_restart_after = Duration::from_secs(v.min(60));
                }
            }
            LISTEN_SETTING => {
                if let Ok(v) = value.parse::<u64>() {
                    self.listen_threshold = Duration::from_secs(v.clamp(1, 240));
                }
            }
            CROSSFADE_SETTING => {
                if let Ok(v) = value.parse::<u64>() {
                    self.crossfade = Duration::from_secs(v.min(MAX_CROSSFADE_SECS));
                    // Whatever was queued for gapless may not match the new mode.
                    self.drop_preload();
                }
            }
            CROSSFADE_ALBUM_SETTING => {
                self.crossfade_skip_album = value != "false";
                self.drop_preload();
            }
            _ => self.dsp.apply(key, value),
        }
    }

    fn run(mut self, rx: mpsc::Receiver<AudioCmd>) {
        self.restore_session();
        loop {
            match rx.recv_timeout(TICK) {
                Ok(cmd) => self.handle(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            self.tick();
        }
        self.save_session();
        self.end_session();
    }

    /// Writes the session to the database if it changed since the last write.
    fn save_session(&mut self) {
        self.last_session_save = Instant::now();
        let snap = self.queue.snapshot();
        let session = Session {
            ids: snap.ids,
            current: snap.current_index,
            position_ms: self.position_ms(),
            shuffle: snap.shuffle,
            repeat: snap.repeat,
        };
        let Ok(json) = serde_json::to_string(&session) else { return };
        if json == self.last_session {
            return;
        }
        match self.db.set_setting(SESSION_KEY, &json) {
            Ok(_) => self.last_session = json,
            Err(e) => eprintln!("failed to save session: {e}"),
        }
    }

    /// Reloads the saved queue and loads its current track, paused at the saved position.
    fn restore_session(&mut self) {
        let Some(raw) = self.db.get_settings().ok().and_then(|mut s| s.remove(SESSION_KEY)) else {
            return;
        };
        let Ok(session) = serde_json::from_str::<Session>(&raw) else { return };
        self.last_session = raw;
        let Some(cur) = session.current.filter(|c| *c < session.ids.len()) else { return };
        let tracks = self.db.tracks_by_ids(&session.ids).unwrap_or_default();
        if tracks.is_empty() {
            return;
        }
        // Tracks deleted from the library since are dropped; keep the position on what remains.
        let present: HashSet<i64> = tracks.iter().map(|t| t.id).collect();
        let current_kept = present.contains(&session.ids[cur]);
        let index = session.ids[..cur].iter().filter(|id| present.contains(id)).count();
        self.queue.set_context(tracks, index);
        self.queue.set_shuffle(session.shuffle);
        self.queue.set_repeat(session.repeat);
        self.status = Status::Stopped;
        let position = if current_kept { session.position_ms } else { 0 };
        self.seek(Duration::from_millis(position));
        self.publish_queue();
    }

    fn handle(&mut self, cmd: AudioCmd) {
        // The player may have rolled into the preloaded track since the last tick.
        self.sync_gapless();
        // Anything that can change what comes next drops the preload; `tick` queues a new one.
        if matches!(
            cmd,
            AudioCmd::QueueAdd(_)
                | AudioCmd::QueuePlayNext(_)
                | AudioCmd::QueueRemove(_)
                | AudioCmd::QueueClear
                | AudioCmd::SetShuffle(_)
                | AudioCmd::SetRepeat(_)
                | AudioCmd::SetGapless(_)
        ) {
            self.drop_preload();
        }
        match cmd {
            AudioCmd::PlayContext { ids, start } => {
                let tracks = self.db.tracks_by_ids(&ids).unwrap_or_default();
                let start_id = ids.get(start).copied();
                let idx = tracks.iter().position(|t| Some(t.id) == start_id).unwrap_or(0);
                self.end_session();
                if self.queue.set_context(tracks, idx).is_some() {
                    self.play_current();
                } else {
                    self.status = Status::Stopped;
                    self.publish_all();
                }
            }
            AudioCmd::Pause => {
                if self.status == Status::Playing {
                    for p in self.player.iter().chain(&self.fading) {
                        p.pause();
                    }
                    self.status = Status::Paused;
                    self.publish_state();
                }
            }
            AudioCmd::Resume => match self.status {
                Status::Paused => {
                    for p in self.player.iter().chain(&self.fading) {
                        p.play();
                    }
                    self.status = Status::Playing;
                    self.last_tick = Instant::now();
                    self.publish_state();
                }
                Status::Stopped => {
                    if self.queue.current_track().is_some() {
                        self.play_current();
                    }
                }
                Status::Playing => {}
            },
            AudioCmd::Toggle => match self.status {
                Status::Playing => self.handle(AudioCmd::Pause),
                _ => self.handle(AudioCmd::Resume),
            },
            AudioCmd::SeekTo(position_ms) => {
                self.seek_seq += 1;
                self.seek(Duration::from_millis(position_ms));
            }
            AudioCmd::SeekBy(delta_ms) => {
                let target = (self.position().as_millis() as i64 + delta_ms).max(0) as u64;
                self.seek_seq += 1;
                self.seek(Duration::from_millis(target));
            }
            AudioCmd::Seek { position_ms, seq } => {
                self.seek_seq = seq;
                self.seek(Duration::from_millis(position_ms));
            }
            AudioCmd::SetVolume(v) => {
                self.volume = v.clamp(0.0, 1.0);
                for p in self.player.iter().chain(&self.fading) {
                    p.set_volume(self.volume);
                }
                self.publish_state();
            }
            AudioCmd::OsVolume(v) => {
                self.handle(AudioCmd::SetVolume(v));
                let _ = self.app.emit(EVT_VOLUME, self.volume);
            }
            AudioCmd::Next => {
                self.end_session();
                if self.queue.next(false).is_some() {
                    self.play_current();
                } else {
                    self.stop_at_end();
                }
            }
            AudioCmd::Prev => {
                if !self.prev_restart_after.is_zero() && self.position() > self.prev_restart_after {
                    self.seek(Duration::ZERO);
                    return;
                }
                self.end_session();
                // Either step back, or (nowhere to go) restart the current track.
                self.queue.previous();
                if self.queue.current_track().is_some() {
                    self.play_current();
                } else {
                    self.stop_at_end();
                }
            }
            AudioCmd::QueueAdd(ids) => {
                let tracks = self.db.tracks_by_ids(&ids).unwrap_or_default();
                self.queue.add_end(tracks);
                self.start_if_idle();
            }
            AudioCmd::QueuePlayNext(ids) => {
                let tracks = self.db.tracks_by_ids(&ids).unwrap_or_default();
                self.queue.add_next(tracks);
                self.start_if_idle();
            }
            AudioCmd::QueueRemove(index) => {
                if self.queue.remove(index) {
                    self.publish_queue();
                }
            }
            AudioCmd::QueueClear => {
                self.queue.clear_upcoming();
                self.publish_queue();
            }
            AudioCmd::QueueJump(index) => {
                if index < self.queue.len() {
                    self.end_session();
                    self.queue.jump_to(index);
                    self.play_current();
                }
            }
            AudioCmd::SetShuffle(on) => {
                self.queue.set_shuffle(on);
                self.publish_queue();
            }
            AudioCmd::SetRepeat(r) => {
                self.queue.set_repeat(r);
                self.publish_queue();
            }
            AudioCmd::SetGapless(on) => self.gapless = on,
            AudioCmd::Configure { key, value } => {
                self.apply_setting(&key, &value);
            }
            AudioCmd::Shutdown(ack) => {
                self.save_session();
                self.end_session();
                let _ = ack.send(());
            }
            AudioCmd::Reset => {
                self.player = None;
                self.fading = None;
                self.preload = Preload::None;
                self.listened = Duration::ZERO;
                self.consecutive_failures = 0;
                self.queue.set_context(Vec::new(), 0);
                self.status = Status::Stopped;
                self.publish_all();
            }
        }
    }

    /// Jump within the current track. Always publishes, so every request is answered. On a
    /// stopped queue this loads the track paused at the new position.
    fn seek(&mut self, target: Duration) {
        let Some(track) = self.queue.current_track().cloned() else {
            self.publish_state();
            return;
        };
        if !self.ensure_sink() {
            self.publish_state();
            return;
        }
        match open_at(&track.path, target) {
            Ok((source, landed)) => {
                if self.player.is_none() {
                    self.status = Status::Paused;
                    self.listened = Duration::ZERO;
                }
                // The new player replaces the old one, along with anything preloaded behind it.
                self.start_player(source, landed);
            }
            Err(e) => {
                let _ = self.app.emit(
                    EVT_ERROR,
                    PlaybackError {
                        track_id: Some(track.id),
                        message: format!("Couldn't seek in this file: {e}"),
                    },
                );
            }
        }
        self.publish_state();
    }

    /// Plays `source`, which begins `offset` into the current track. Needs an open sink. Replaces
    /// everything playing, including a track still fading out.
    fn start_player(&mut self, source: AudioSource, offset: Duration) {
        self.fading = None;
        self.launch(source, offset, Duration::ZERO);
    }

    /// Starts a new player for `source`, fading in over `fade_in`, and makes it the current one.
    fn launch(&mut self, source: AudioSource, offset: Duration, fade_in: Duration) {
        let Some(sink) = &self.sink else { return };
        let ctl = FadeCtl::default();
        let source = Fade::new(Dsp::new(source, self.dsp.clone()), ctl.clone(), fade_in);
        let player = Player::connect_new(sink.mixer());
        player.set_volume(self.volume);
        player.set_speed(self.speed);
        if self.status == Status::Paused {
            player.pause();
        }
        player.append(source);
        self.player = Some(player);
        self.fade_ctl = ctl;
        self.offset = offset;
        self.preload = Preload::None;
    }

    /// How far into the current track playback is.
    fn position(&self) -> Duration {
        self.player.as_ref().map_or(Duration::ZERO, |p| self.offset + p.get_pos())
    }

    /// Queue edits on an idle queue start playback; otherwise they just refresh the list.
    fn start_if_idle(&mut self) {
        if self.queue.start_if_idle().is_some() {
            self.play_current();
        } else {
            self.publish_queue();
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.status == Status::Playing {
            self.listened += now - self.last_tick;
        }
        self.last_tick = now;
        self.recover_lost_sink();
        self.sync_gapless();
        if self.fading.as_ref().is_some_and(|p| p.empty()) {
            self.fading = None;
        }
        if self.last_session_save.elapsed() >= SESSION_SAVE_EVERY {
            self.save_session();
        }

        if self.status != Status::Playing {
            return;
        }
        let Some(p) = &self.player else { return };
        if p.empty() {
            self.on_track_end();
        } else {
            self.emit_progress(self.position_ms());
            if self.last_os_update.elapsed() >= OS_POSITION_EVERY {
                self.update_os_position();
            }
            if !self.start_crossfade() {
                self.preload_next();
            }
        }
    }

    /// If the preloaded track has started playing, make it the current one.
    fn sync_gapless(&mut self) {
        if !matches!(&self.preload, Preload::Queued(gate) if gate.started()) {
            return;
        }
        self.preload = Preload::None;
        self.log_listen();
        self.queue.next(true);
        // The player's clock restarted with the new source.
        self.offset = Duration::ZERO;
        self.last_tick = Instant::now();
        self.publish_all();
    }

    /// Cancel the queued track, if any. If it started in the meantime, switch to it instead.
    fn drop_preload(&mut self) {
        if let Preload::Queued(gate) = &self.preload {
            if !gate.cancel() {
                self.sync_gapless();
            }
        }
        self.preload = Preload::None;
    }

    /// Near the end of a track, append the next one to the same player so there's no gap.
    fn preload_next(&mut self) {
        if !self.gapless || !matches!(self.preload, Preload::None) {
            return;
        }
        let position = self.position();
        let Some(player) = &self.player else { return };
        let Some(current) = self.queue.current_track() else { return };
        let duration = Duration::from_millis(current.duration_ms.max(0) as u64);
        if duration.saturating_sub(position) > PRELOAD_WINDOW {
            return;
        }
        let current = current.clone();
        let Some(next) = self.queue.peek_auto().cloned() else { return };
        if self.crossfades(&current, &next) {
            return;
        }
        self.preload = match open_source(&next.path) {
            Ok(source) => {
                let gate = Gate::default();
                player.append(Gated::new(Dsp::new(source, self.dsp.clone()), gate.clone()));
                Preload::Queued(gate)
            }
            Err(_) => Preload::Failed,
        };
    }

    /// Whether the move from `from` to `to` should be a crossfade rather than a plain hand-over.
    fn crossfades(&self, from: &Track, to: &Track) -> bool {
        if self.crossfade.is_zero() {
            return false;
        }
        let same_album = !from.album.is_empty() && from.album == to.album && from.album_artist == to.album_artist;
        !(self.crossfade_skip_album && same_album)
    }

    /// Near the end of a track, start the next one underneath it while the current one fades out.
    /// Returns true if the crossfade has just started.
    fn start_crossfade(&mut self) -> bool {
        if self.crossfade.is_zero() || self.fading.is_some() || !matches!(self.preload, Preload::None) {
            return false;
        }
        let Some(current) = self.queue.current_track().cloned() else { return false };
        let duration = Duration::from_millis(current.duration_ms.max(0) as u64);
        // Short songs get a shorter fade, so most of them is still heard on its own.
        let length = self.crossfade.min(duration / 3);
        let remaining = duration.saturating_sub(self.position());
        if remaining > length || remaining < MIN_CROSSFADE {
            return false;
        }
        let Some(next) = self.queue.peek_auto().cloned() else { return false };
        if !self.crossfades(&current, &next) {
            return false;
        }
        let source = match open_source(&next.path) {
            Ok(source) => source,
            Err(_) => {
                // Leave it to the normal end-of-track path to report; don't retry every tick.
                self.preload = Preload::Failed;
                return false;
            }
        };
        self.fade_ctl.fade_out(remaining);
        let outgoing = self.player.take();
        self.log_listen();
        self.queue.next(true);
        self.launch(source, Duration::ZERO, remaining);
        self.fading = outgoing;
        self.last_tick = Instant::now();
        self.publish_all();
        true
    }

    fn on_track_end(&mut self) {
        self.end_session();
        if self.queue.next(true).is_some() {
            self.play_current();
        } else {
            self.stop_at_end();
        }
    }

    /// Queue exhausted: stop, but keep the last track selected so Play restarts it.
    fn stop_at_end(&mut self) {
        self.status = Status::Stopped;
        self.publish_all();
    }

    /// Start playing the queue's current track, skipping over files that fail to open.
    fn play_current(&mut self) {
        loop {
            let Some(track) = self.queue.current_track().cloned() else {
                self.status = Status::Stopped;
                self.publish_all();
                return;
            };
            if !self.ensure_sink() {
                self.status = Status::Stopped;
                self.publish_all();
                return;
            }

            match open_source(&track.path) {
                Ok(source) => {
                    self.status = Status::Playing;
                    self.start_player(source, Duration::ZERO);
                    self.listened = Duration::ZERO;
                    self.last_tick = Instant::now();
                    self.consecutive_failures = 0;
                    self.publish_all();
                    return;
                }
                Err(message) => {
                    let _ = self.app.emit(
                        EVT_ERROR,
                        PlaybackError {
                            track_id: Some(track.id),
                            message: format!("{}: {message}", track.path),
                        },
                    );
                    self.player = None;
                    self.consecutive_failures += 1;
                    // Try the next track, but give up once we've failed a full queue's worth.
                    let keep_going = self.consecutive_failures < self.queue.len()
                        && self.queue.next(true).is_some();
                    if !keep_going {
                        self.consecutive_failures = 0;
                        self.status = Status::Stopped;
                        self.publish_all();
                        return;
                    }
                }
            }
        }
    }

    fn ensure_sink(&mut self) -> bool {
        if self.sink.is_some() {
            return true;
        }
        let lost = Arc::new(AtomicBool::new(false));
        match open_sink(lost.clone()) {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                self.sink = Some(sink);
                self.sink_lost = lost;
                true
            }
            Err(e) => {
                let _ = self.app.emit(
                    EVT_ERROR,
                    PlaybackError { track_id: None, message: format!("No audio output: {e}") },
                );
                false
            }
        }
    }

    /// Replace an output whose device stopped working. The track comes back paused where it was,
    /// so audio never starts by itself on a different device.
    fn recover_lost_sink(&mut self) {
        if !self.sink_lost.swap(false, Ordering::Relaxed) {
            return;
        }
        let position = self.position();
        let listened = self.listened;
        let was_active = self.player.is_some() && self.status != Status::Stopped;
        self.player = None;
        self.fading = None;
        self.preload = Preload::None;
        self.sink = None;
        if !was_active {
            return;
        }
        self.status = Status::Paused;
        self.seek(position);
        self.listened = listened;
        if self.player.is_none() {
            // No device to move to yet; pressing play will try again.
            self.status = Status::Stopped;
            self.publish_state();
        } else {
            let _ = self.app.emit(
                EVT_ERROR,
                PlaybackError {
                    track_id: None,
                    message: "Audio device lost. Press play to continue.".into(),
                },
            );
        }
    }

    /// Finish the current playback session: log the listen if it counted, then stop audio.
    /// Must run before the queue's current track changes.
    fn end_session(&mut self) {
        self.fading = None;
        if self.player.take().is_none() {
            return;
        }
        self.preload = Preload::None;
        self.log_listen();
    }

    /// Record the current track in history if enough of it was heard, and reset the counter.
    fn log_listen(&mut self) {
        let Some(track) = self.queue.current_track() else { return };
        let duration = Duration::from_millis(track.duration_ms.max(0) as u64);
        let threshold = self.listen_threshold.min(duration / 2);
        if self.listened >= threshold {
            let played_at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            if let Err(e) = self.db.log_play(track.id, played_at, self.listened.as_millis() as i64) {
                eprintln!("failed to log play: {e}");
            } else {
                // Push, don't poll: the Charts view reloads on this.
                let _ = self.app.emit("charts://changed", ());
            }
        }
        self.listened = Duration::ZERO;
    }

    fn position_ms(&self) -> u64 {
        match (&self.player, self.status) {
            (Some(_), Status::Playing | Status::Paused) => self.position().as_millis() as u64,
            _ => 0,
        }
    }

    fn emit_progress(&self, position_ms: u64) {
        self.shared.lock().unwrap().state.position_ms = position_ms;
        let _ = self.app.emit(EVT_PROGRESS, Progress { position_ms, seek_seq: self.seek_seq });
    }

    fn publish_state(&mut self) {
        let state = PlaybackState {
            status: self.status,
            track: self.queue.current_track().cloned(),
            position_ms: self.position_ms(),
            volume: self.volume,
            seek_seq: self.seek_seq,
        };
        self.shared.lock().unwrap().state = state.clone();
        if let Some(os) = &mut self.os {
            let playing = match state.status {
                Status::Playing => Some(true),
                Status::Paused => Some(false),
                Status::Stopped => None,
            };
            os.set_volume(state.volume);
            os.update(state.track.as_ref(), playing, state.position_ms);
            self.last_os_update = Instant::now();
        }
        let _ = self.app.emit(EVT_STATE, state);
    }

    fn update_os_position(&mut self) {
        let position = self.position_ms();
        if let Some(os) = &mut self.os {
            os.update(self.queue.current_track(), Some(true), position);
        }
        self.last_os_update = Instant::now();
    }

    fn publish_queue(&self) {
        let snapshot = self.queue.snapshot();
        self.shared.lock().unwrap().queue = snapshot.clone();
        let _ = self.app.emit(EVT_QUEUE, snapshot);
    }

    fn publish_all(&mut self) {
        self.publish_state();
        self.publish_queue();
    }
}
