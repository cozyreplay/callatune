//! Audio playback: a dedicated thread owning rodio, driven by `AudioCmd` messages.

mod dsp;
mod engine;
mod fade;
mod gapless;
mod queue;
mod source;

pub use engine::{AudioCmd, AudioHandle, PlaybackState, CROSSFADE_ALBUM_SETTING, CROSSFADE_SETTING, Status, GAPLESS_SETTING, LISTEN_SETTING, PREV_RESTART_SETTING, SPEED_SETTING};
pub use dsp::DspParams;
pub use queue::{QueueSnapshot, Repeat};
