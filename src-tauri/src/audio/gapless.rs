//! A source wrapper for tracks appended to the player ahead of time. rodio can't remove a
//! queued source, so each preloaded one carries a gate: it can be cancelled until its first
//! sample is pulled, and the engine can tell when it has actually started.

use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

const PENDING: u8 = 0;
const STARTED: u8 = 1;
const CANCELLED: u8 = 2;

#[derive(Clone, Default)]
pub struct Gate(Arc<AtomicU8>);

impl Gate {
    pub fn started(&self) -> bool {
        self.0.load(Ordering::SeqCst) == STARTED
    }

    /// Stops the source from ever playing. False if it has already started.
    pub fn cancel(&self) -> bool {
        self.transition(CANCELLED)
    }

    /// Moves out of `PENDING` into `to`; true if the gate ends up in `to`.
    fn transition(&self, to: u8) -> bool {
        match self.0.compare_exchange(PENDING, to, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => true,
            Err(actual) => actual == to,
        }
    }
}

pub struct Gated<S> {
    inner: S,
    gate: Gate,
    open: bool,
}

impl<S: Source> Gated<S> {
    pub fn new(inner: S, gate: Gate) -> Self {
        Self { inner, gate, open: false }
    }
}

impl<S: Source> Iterator for Gated<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Sample> {
        if !self.open {
            if !self.gate.transition(STARTED) {
                return None;
            }
            self.open = true;
        }
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Source> Source for Gated<S> {
    fn current_span_len(&self) -> Option<usize> {
        if self.gate.0.load(Ordering::SeqCst) == CANCELLED {
            Some(0)
        } else {
            self.inner.current_span_len()
        }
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

    fn buffer() -> SamplesBuffer {
        SamplesBuffer::new(NonZeroU16::new(1).unwrap(), NonZeroU32::new(44_100).unwrap(), vec![0.5, 0.25])
    }

    #[test]
    fn plays_and_reports_started() {
        let gate = Gate::default();
        let mut src = Gated::new(buffer(), gate.clone());
        assert!(!gate.started());
        assert_eq!(src.next(), Some(0.5));
        assert!(gate.started());
        assert!(!gate.cancel(), "too late to cancel");
        assert_eq!(src.next(), Some(0.25));
    }

    #[test]
    fn appended_tracks_follow_without_a_gap_and_cancelled_ones_are_skipped() {
        let (player, output) = rodio::Player::new();
        let cancelled = Gate::default();
        let queued = Gate::default();
        player.append(buffer());
        player.append(Gated::new(buffer(), cancelled.clone()));
        assert!(cancelled.cancel());
        player.append(Gated::new(buffer(), queued.clone()));

        let samples: Vec<f32> = output.skip_while(|s| *s == 0.0).take(4).collect();
        assert_eq!(samples, [0.5, 0.25, 0.5, 0.25]);
        assert!(queued.started());
    }

    #[test]
    fn cancelled_source_yields_nothing() {
        let gate = Gate::default();
        let mut src = Gated::new(buffer(), gate.clone());
        assert!(gate.cancel());
        assert_eq!(src.next(), None);
        assert!(!gate.started());
    }
}
