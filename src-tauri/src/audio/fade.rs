//! Crossfade support: a source wrapper that fades its track in over its first moments and can be
//! told, while it plays, to fade out and end. Both use an equal-power curve, so the two overlapping
//! tracks keep a steady loudness through the transition. The fade-out is requested through a
//! shared control, so it starts on the very next sample rather than on the engine's next tick.

use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::f32::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Shared handle the engine keeps for the playing track: milliseconds of fade-out requested (0 = none).
#[derive(Clone, Default)]
pub struct FadeCtl(Arc<AtomicU32>);

impl FadeCtl {
    /// Fade out over `len` starting now; the source ends when the fade does.
    pub fn fade_out(&self, len: Duration) {
        self.0.store((len.as_millis() as u32).max(1), Ordering::Relaxed);
    }

    fn requested(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

pub struct Fade<S> {
    inner: S,
    ctl: FadeCtl,
    samples_per_ms: f32,
    /// Samples produced so far.
    pos: u64,
    in_len: u64,
    /// Set once a fade-out was requested: the sample it began at and how long it lasts.
    out: Option<(u64, u64)>,
}

impl<S: Source> Fade<S> {
    pub fn new(inner: S, ctl: FadeCtl, fade_in: Duration) -> Self {
        let samples_per_ms = inner.sample_rate().get() as f32 * inner.channels().get() as f32 / 1000.0;
        let in_len = (fade_in.as_millis() as f32 * samples_per_ms) as u64;
        Self { inner, ctl, samples_per_ms, pos: 0, in_len, out: None }
    }
}

impl<S: Source> Iterator for Fade<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Sample> {
        let sample = self.inner.next()?;
        let pos = self.pos;
        self.pos += 1;

        let mut gain = 1.0;
        if pos < self.in_len {
            gain *= (pos as f32 / self.in_len as f32 * FRAC_PI_2).sin();
        }
        if self.out.is_none() {
            let ms = self.ctl.requested();
            if ms > 0 {
                self.out = Some((pos, ((ms as f32 * self.samples_per_ms) as u64).max(1)));
            }
        }
        if let Some((start, len)) = self.out {
            let done = pos - start;
            if done >= len {
                return None;
            }
            gain *= (done as f32 / len as f32 * FRAC_PI_2).cos();
        }
        Some(sample * gain)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.inner.size_hint().1)
    }
}

impl<S: Source> Source for Fade<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::num::{NonZeroU16, NonZeroU32};

    /// One second of mono audio at 1 kHz, all ones: easy to read gains from.
    fn ones() -> SamplesBuffer {
        SamplesBuffer::new(NonZeroU16::new(1).unwrap(), NonZeroU32::new(1000).unwrap(), vec![1.0; 1000])
    }

    #[test]
    fn fades_in_from_silence() {
        let out: Vec<f32> = Fade::new(ones(), FadeCtl::default(), Duration::from_millis(200)).collect();
        assert_eq!(out.len(), 1000);
        assert_eq!(out[0], 0.0);
        assert!(out[100] > 0.6 && out[100] < 0.8, "equal-power midpoint is about 0.707");
        assert_eq!(out[200], 1.0);
        assert_eq!(out[999], 1.0);
    }

    #[test]
    fn fade_out_ends_the_source() {
        let ctl = FadeCtl::default();
        ctl.fade_out(Duration::from_millis(300));
        let out: Vec<f32> = Fade::new(ones(), ctl, Duration::ZERO).collect();
        assert_eq!(out.len(), 300);
        assert_eq!(out[0], 1.0);
        assert!(out[299] < 0.01);
    }
}
