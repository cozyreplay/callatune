//! Sound processing applied to every track: mono downmix, a 10-band equalizer and loudness
//! leveling ("normalize"). Settings live in shared atomics so they change audibly mid-song,
//! including for a track that was already queued for gapless playback.

use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

pub const NORMALIZE_SETTING: &str = "normalizeAudio";
pub const MONO_SETTING: &str = "monoAudio";
pub const EQ_ENABLED_SETTING: &str = "eqEnabled";
/// JSON array of 10 gains in dB, one per `BAND_HZ` entry.
pub const EQ_BANDS_SETTING: &str = "eqBands";

pub const BANDS: usize = 10;
const BAND_HZ: [f32; BANDS] = [32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
const BAND_Q: f32 = 1.4;
const MAX_GAIN_DB: f32 = 12.0;

/// Loudness the leveler aims for (mean-square, about -18 dBFS RMS) and how fast it reacts.
const TARGET_POWER: f32 = 0.0158;
const LEVEL_WINDOW_SECS: f32 = 2.0;
const GAIN_SMOOTH_SECS: f32 = 0.25;
const MIN_GAIN: f32 = 0.35;
const MAX_GAIN: f32 = 2.5;
/// Quieter than this (mean-square) is treated as silence: the gain holds instead of chasing it.
const SILENCE_POWER: f32 = 1e-5;
/// Samples above this are rounded off instead of clipping.
const LIMIT: f32 = 0.9;

#[derive(Default)]
pub struct DspParams {
    normalize: AtomicBool,
    mono: AtomicBool,
    eq: AtomicBool,
    /// Band gains in tenths of a dB.
    gains: [AtomicI32; BANDS],
    /// Bumped whenever an equalizer value changes, so sources rebuild their filters.
    version: AtomicU32,
}

impl DspParams {
    /// Applies a settings value if `key` is a sound setting.
    pub fn apply(&self, key: &str, value: &str) {
        match key {
            NORMALIZE_SETTING => self.normalize.store(value == "true", Relaxed),
            MONO_SETTING => self.mono.store(value == "true", Relaxed),
            EQ_ENABLED_SETTING => {
                self.eq.store(value == "true", Relaxed);
                self.version.fetch_add(1, Relaxed);
            }
            EQ_BANDS_SETTING => {
                if let Ok(gains) = serde_json::from_str::<Vec<f32>>(value) {
                    for (slot, g) in self.gains.iter().zip(gains) {
                        slot.store((g.clamp(-MAX_GAIN_DB, MAX_GAIN_DB) * 10.0).round() as i32, Relaxed);
                    }
                    self.version.fetch_add(1, Relaxed);
                }
            }
            _ => {}
        }
    }

    pub fn handles(key: &str) -> bool {
        matches!(key, NORMALIZE_SETTING | MONO_SETTING | EQ_ENABLED_SETTING | EQ_BANDS_SETTING)
    }
}

/// One peaking filter (RBJ cookbook), coefficients already divided by a0.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Biquad {
    fn peaking(freq: f32, gain_db: f32, rate: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let alpha = w0.sin() / (2.0 * BAND_Q);
        let cos = w0.cos();
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * cos / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }
}

pub struct Dsp<S: Source> {
    inner: S,
    params: Arc<DspParams>,
    /// The frame (one sample per channel) being handed out, and how much of it has been.
    frame: Vec<f32>,
    pos: usize,
    rate: f32,
    seen_version: u32,
    /// Active filters only (bands at 0 dB are skipped).
    filters: Vec<(usize, Biquad)>,
    /// Linear gain that keeps boosted bands from clipping.
    headroom: f32,
    /// Filter memory: `[channel][filter]`, transposed direct form II.
    memory: Vec<Vec<[f32; 2]>>,
    leveling: bool,
    power: f32,
    gain: f32,
}

impl<S: Source> Dsp<S> {
    pub fn new(inner: S, params: Arc<DspParams>) -> Self {
        Self {
            inner,
            params,
            frame: Vec::new(),
            pos: 0,
            rate: 0.0,
            seen_version: u32::MAX,
            filters: Vec::new(),
            headroom: 1.0,
            memory: Vec::new(),
            leveling: false,
            power: TARGET_POWER,
            gain: 1.0,
        }
    }

    fn rebuild_filters(&mut self) {
        self.seen_version = self.params.version.load(Relaxed);
        self.filters.clear();
        self.headroom = 1.0;
        if !self.params.eq.load(Relaxed) {
            return;
        }
        let mut max_boost = 0.0f32;
        for (i, (slot, hz)) in self.params.gains.iter().zip(BAND_HZ).enumerate() {
            let db = slot.load(Relaxed) as f32 / 10.0;
            if db != 0.0 && hz < self.rate * 0.45 {
                self.filters.push((i, Biquad::peaking(hz, db, self.rate)));
                max_boost = max_boost.max(db);
            }
        }
        self.headroom = 10f32.powf(-max_boost / 20.0);
        for channel in &mut self.memory {
            channel.clear();
            channel.resize(self.filters.len(), [0.0; 2]);
        }
    }

    /// Pulls and processes the next frame. False once the source is exhausted.
    fn fill(&mut self) -> bool {
        let channels = self.inner.channels().get() as usize;
        let rate = self.inner.sample_rate().get() as f32;
        if channels != self.frame.len() {
            self.frame.resize(channels, 0.0);
            self.memory = vec![vec![[0.0; 2]; self.filters.len()]; channels];
        }
        for i in 0..channels {
            match self.inner.next() {
                Some(s) => self.frame[i] = s,
                None if i == 0 => return false,
                None => self.frame[i] = 0.0,
            }
        }
        self.pos = 0;

        if rate != self.rate {
            self.rate = rate;
            self.seen_version = u32::MAX;
        }
        if self.seen_version != self.params.version.load(Relaxed) {
            self.rebuild_filters();
        }

        if channels > 1 && self.params.mono.load(Relaxed) {
            let mean = self.frame.iter().sum::<f32>() / channels as f32;
            self.frame.fill(mean);
        }

        let eq = !self.filters.is_empty();
        if eq {
            for (sample, memory) in self.frame.iter_mut().zip(&mut self.memory) {
                let mut x = *sample;
                for ((_, f), z) in self.filters.iter().zip(memory.iter_mut()) {
                    let y = f.b0 * x + z[0];
                    z[0] = f.b1 * x - f.a1 * y + z[1];
                    z[1] = f.b2 * x - f.a2 * y;
                    x = y;
                }
                *sample = x * self.headroom;
            }
        }

        let level = self.params.normalize.load(Relaxed);
        if level {
            if !self.leveling {
                self.power = TARGET_POWER;
                self.gain = 1.0;
            }
            let power = self.frame.iter().map(|s| s * s).sum::<f32>() / channels as f32;
            self.power += (power - self.power) / (self.rate * LEVEL_WINDOW_SECS);
            if self.power > SILENCE_POWER {
                let target = (TARGET_POWER / self.power).sqrt().clamp(MIN_GAIN, MAX_GAIN);
                self.gain += (target - self.gain) / (self.rate * GAIN_SMOOTH_SECS);
            }
            for s in &mut self.frame {
                *s *= self.gain;
            }
        }
        self.leveling = level;

        if level || eq {
            for s in &mut self.frame {
                let a = s.abs();
                if a > LIMIT {
                    *s = s.signum() * (LIMIT + (1.0 - LIMIT) * ((a - LIMIT) / (1.0 - LIMIT)).tanh());
                }
            }
        }
        true
    }
}

impl<S: Source> Iterator for Dsp<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Sample> {
        if self.pos >= self.frame.len() && !self.fill() {
            return None;
        }
        let s = self.frame[self.pos];
        self.pos += 1;
        Some(s)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Source> Source for Dsp<S> {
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
        self.inner.try_seek(pos)?;
        // Drop the buffered frame and filter tails from before the jump.
        self.pos = self.frame.len();
        for channel in &mut self.memory {
            channel.fill([0.0; 2]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::num::{NonZeroU16, NonZeroU32};

    fn stereo(samples: Vec<f32>) -> SamplesBuffer {
        SamplesBuffer::new(NonZeroU16::new(2).unwrap(), NonZeroU32::new(44_100).unwrap(), samples)
    }

    #[test]
    fn untouched_when_everything_is_off() {
        let input = vec![0.5, -0.25, 0.1, 0.3];
        let out: Vec<f32> = Dsp::new(stereo(input.clone()), Arc::new(DspParams::default())).collect();
        assert_eq!(out, input);
    }

    #[test]
    fn mono_averages_channels() {
        let params = Arc::new(DspParams::default());
        params.apply(MONO_SETTING, "true");
        let out: Vec<f32> = Dsp::new(stereo(vec![1.0, 0.0, 0.5, -0.5]), params).collect();
        assert_eq!(out, [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn equalizer_boosts_its_band() {
        let amplitude = |gain: &str| {
            let params = Arc::new(DspParams::default());
            params.apply(EQ_ENABLED_SETTING, "true");
            params.apply(EQ_BANDS_SETTING, &format!("[0,0,0,0,0,{gain},0,0,0,0]"));
            // 1 kHz tone, scaled quiet so the limiter stays out of it.
            let tone: Vec<f32> = (0..44_100)
                .flat_map(|i| {
                    let s = 0.1 * (2.0 * PI * 1000.0 * i as f32 / 44_100.0).sin();
                    [s, s]
                })
                .collect();
            let out: Vec<f32> = Dsp::new(stereo(tone), params).collect();
            out[40_000..].iter().fold(0.0f32, |m, s| m.max(s.abs()))
        };
        // +12 dB band loses 12 dB of headroom, so the net level matches the flat one;
        // a -12 dB cut must be clearly quieter than flat.
        let flat = amplitude("0");
        let cut = amplitude("-12");
        assert!((flat - 0.1).abs() < 0.005);
        assert!(cut < flat * 0.3, "cut {cut} vs flat {flat}");
        assert!((amplitude("12") - flat).abs() < 0.01);
    }

    #[test]
    fn leveling_quiets_loud_and_lifts_quiet_audio() {
        let level = |peak: f32| {
            let params = Arc::new(DspParams::default());
            params.apply(NORMALIZE_SETTING, "true");
            let tone: Vec<f32> = (0..44_100 * 12)
                .flat_map(|i| {
                    let s = peak * (2.0 * PI * 440.0 * i as f32 / 44_100.0).sin();
                    [s, s]
                })
                .collect();
            let out: Vec<f32> = Dsp::new(stereo(tone), params).collect();
            out[out.len() - 20_000..].iter().fold(0.0f32, |m, s| m.max(s.abs()))
        };
        let (loud, quiet) = (level(0.9), level(0.05));
        assert!(loud < 0.6, "{loud}");
        assert!(quiet > 0.08, "{quiet}");
    }
}
