//! Thin playback commands: each one sends a message to the audio thread and returns.

use crate::audio::{AudioCmd, AudioHandle, PlaybackState, QueueSnapshot, Repeat};
use tauri::State;

type Audio<'a> = State<'a, AudioHandle>;

#[tauri::command]
pub fn play_tracks(audio: Audio, ids: Vec<i64>, start_index: usize) {
    audio.send(AudioCmd::PlayContext { ids, start: start_index });
}

#[tauri::command]
pub fn pause(audio: Audio) {
    audio.send(AudioCmd::Pause);
}

#[tauri::command]
pub fn resume(audio: Audio) {
    audio.send(AudioCmd::Resume);
}

#[tauri::command]
pub fn seek(audio: Audio, position_ms: u64, seq: u64) {
    audio.send(AudioCmd::Seek { position_ms, seq });
}

#[tauri::command]
pub fn set_volume(audio: Audio, volume: f32) {
    audio.send(AudioCmd::SetVolume(volume));
}

#[tauri::command]
pub fn next_track(audio: Audio) {
    audio.send(AudioCmd::Next);
}

#[tauri::command]
pub fn prev_track(audio: Audio) {
    audio.send(AudioCmd::Prev);
}

#[tauri::command]
pub fn queue_add(audio: Audio, ids: Vec<i64>) {
    audio.send(AudioCmd::QueueAdd(ids));
}

#[tauri::command]
pub fn queue_play_next(audio: Audio, ids: Vec<i64>) {
    audio.send(AudioCmd::QueuePlayNext(ids));
}

#[tauri::command]
pub fn queue_remove(audio: Audio, index: usize) {
    audio.send(AudioCmd::QueueRemove(index));
}

#[tauri::command]
pub fn queue_clear(audio: Audio) {
    audio.send(AudioCmd::QueueClear);
}

#[tauri::command]
pub fn queue_jump(audio: Audio, index: usize) {
    audio.send(AudioCmd::QueueJump(index));
}

#[tauri::command]
pub fn set_shuffle(audio: Audio, enabled: bool) {
    audio.send(AudioCmd::SetShuffle(enabled));
}

#[tauri::command]
pub fn set_repeat(audio: Audio, mode: Repeat) {
    audio.send(AudioCmd::SetRepeat(mode));
}

#[tauri::command]
pub fn get_playback_state(audio: Audio) -> PlaybackState {
    audio.state()
}

#[tauri::command]
pub fn get_queue(audio: Audio) -> QueueSnapshot {
    audio.queue()
}
