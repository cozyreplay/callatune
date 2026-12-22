//! What the player decodes from. rodio handles every format except Opus, which it has no decoder
//! for, so that one is read with symphonia's Ogg demuxer and libopus.

use rodio::source::SeekError;
use rodio::{ChannelCount, Decoder, Sample, SampleRate, Source};
use std::fs::File;
use std::io::BufReader;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_OPUS, CodecParameters, Decoder as _, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::default::formats::OggReader;
use symphonia_adapter_libopus::OpusDecoder;

/// Opus always decodes at 48 kHz.
const OPUS_RATE: u32 = 48_000;
/// Audio decoded and thrown away before a seek target, so the decoder has settled (80 ms).
const SEEK_PREROLL: u64 = 3_840;

pub enum AudioSource {
    Rodio(Decoder<BufReader<File>>),
    Opus(Box<OpusSource>),
}

impl AudioSource {
    pub fn open(path: &str) -> Result<Self, String> {
        let file = || File::open(path).map_err(|e| e.to_string());
        let lower = path.to_ascii_lowercase();
        // Opus files are Ogg files, and may be named either way.
        if lower.ends_with(".opus") || lower.ends_with(".ogg") {
            if let Some(opus) = OpusSource::open(file()?)? {
                return Ok(Self::Opus(Box::new(opus)));
            }
        }
        Decoder::try_from(file()?).map(Self::Rodio).map_err(|e| e.to_string())
    }
}

pub struct OpusSource {
    format: OggReader,
    decoder: OpusDecoder,
    track_id: u32,
    channels: u16,
    /// Samples per channel at the start of the stream that aren't part of the music.
    pre_skip: u64,
    /// Timestamp where the music ends, if the file says.
    end: Option<u64>,
    /// Samples timestamped before this are decoded but not played.
    start: u64,
    /// Gain the file asks players to apply.
    gain: f32,
    buffer: Vec<Sample>,
    next: usize,
}

impl OpusSource {
    /// `Ok(None)` if the file isn't Ogg Opus.
    fn open(file: File) -> Result<Option<Self>, String> {
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let Ok(format) = OggReader::try_new(stream, &FormatOptions::default()) else {
            return Ok(None);
        };
        let Some(track) = format.tracks().iter().find(|t| t.codec_params.codec == CODEC_TYPE_OPUS) else {
            return Ok(None);
        };
        let params: CodecParameters = track.codec_params.clone();
        let track_id = track.id;
        let channels = params.channels.map_or(0, |c| c.count());
        if !(1..=2).contains(&channels) {
            return Err("Only mono and stereo Opus files are supported".into());
        }
        // The identification header: pre-skip is bytes 10-11, output gain (dB, Q7.8) bytes 16-17.
        let head = params.extra_data.as_deref().unwrap_or_default();
        let word = |i: usize| head.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        let pre_skip = u64::from(word(10));
        let gain = 10f32.powf(f32::from(word(16) as i16) / (256.0 * 20.0));
        // Pre-skip is applied here by timestamp, so keep it from the decoder.
        let mut decoder_params = params.clone();
        decoder_params.extra_data = None;
        let decoder = OpusDecoder::try_new(&decoder_params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(Some(Self {
            format,
            decoder,
            track_id,
            channels: channels as u16,
            pre_skip,
            // The frame count includes the encoder's padding at the end; leave that off.
            end: params.n_frames.map(|n| params.start_ts + n.saturating_sub(u64::from(params.padding.unwrap_or(0)))),
            start: pre_skip,
            gain,
            buffer: Vec::new(),
            next: 0,
        }))
    }

    /// Decodes the next packet that has something to play. `None` at the end of the file.
    fn refill(&mut self) -> Option<()> {
        loop {
            let packet = self.format.next_packet().ok()?;
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // Skip a damaged packet and carry on.
                Err(Error::DecodeError(_)) => continue,
                Err(_) => return None,
            };
            let frames = decoded.frames() as u64;
            let from = self.start.saturating_sub(packet.ts()).min(frames);
            let to = self.end.map_or(frames, |end| end.saturating_sub(packet.ts()).min(frames));
            if from >= to {
                continue;
            }
            let mut samples = SampleBuffer::<Sample>::new(decoded.capacity() as u64, *decoded.spec());
            samples.copy_interleaved_ref(decoded);
            let width = usize::from(self.channels);
            self.buffer.clear();
            self.buffer.extend(
                samples.samples()[from as usize * width..to as usize * width].iter().map(|s| s * self.gain),
            );
            self.next = 0;
            return Some(());
        }
    }

    fn seek(&mut self, position: Duration) -> Result<(), Error> {
        let mut target = self.pre_skip + (position.as_secs_f64() * f64::from(OPUS_RATE)) as u64;
        if let Some(end) = self.end {
            target = target.min(end);
        }
        let ts = target.saturating_sub(SEEK_PREROLL);
        self.format.seek(SeekMode::Accurate, SeekTo::TimeStamp { ts, track_id: self.track_id })?;
        self.decoder.reset();
        self.buffer.clear();
        self.next = 0;
        self.start = target;
        Ok(())
    }
}

impl Iterator for AudioSource {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        match self {
            Self::Rodio(source) => source.next(),
            Self::Opus(source) => {
                if source.next >= source.buffer.len() {
                    source.refill()?;
                }
                source.next += 1;
                source.buffer.get(source.next - 1).copied()
            }
        }
    }
}

impl Source for AudioSource {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::Rodio(source) => source.current_span_len(),
            Self::Opus(_) => None,
        }
    }

    fn channels(&self) -> ChannelCount {
        match self {
            Self::Rodio(source) => source.channels(),
            Self::Opus(source) => ChannelCount::new(source.channels).expect("checked on open"),
        }
    }

    fn sample_rate(&self) -> SampleRate {
        match self {
            Self::Rodio(source) => source.sample_rate(),
            Self::Opus(_) => SampleRate::new(OPUS_RATE).expect("not zero"),
        }
    }

    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::Rodio(source) => source.total_duration(),
            Self::Opus(source) => source.end.map(|end| {
                Duration::from_secs_f64(end.saturating_sub(source.pre_skip) as f64 / f64::from(OPUS_RATE))
            }),
        }
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        match self {
            Self::Rodio(source) => source.try_seek(position),
            Self::Opus(source) => source
                .seek(position)
                .map_err(|e| SeekError::Other(std::sync::Arc::new(e))),
        }
    }
}
