//! Technical file details (codec, bit depth, ...) shown under "See more..." on the song page.
//! Kept apart from `Track` so list payloads stay small; fetched on demand per track.

use super::Db;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

/// Audio properties captured by the scanner. All optional: tags/containers don't always report them.
#[derive(Debug, Clone, Default)]
pub struct AudioInfo {
    pub codec: Option<String>,
    pub bit_depth: Option<u32>,
    /// Hz.
    pub sample_rate: Option<u32>,
    /// kbps.
    pub bitrate: Option<u32>,
    pub channels: Option<u32>,
    /// Bytes.
    pub file_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub codec: Option<String>,
    pub bit_depth: Option<i64>,
    pub sample_rate: Option<i64>,
    pub bitrate: Option<i64>,
    pub channels: Option<i64>,
    pub file_size: Option<i64>,
    /// "Lossy", "Lossless" or "Hi-Res"; None when the codec is unknown (e.g. not rescanned yet).
    pub quality: Option<&'static str>,
}

const LOSSLESS: &[&str] = &["FLAC", "ALAC", "WAV", "WavPack", "APE", "AIFF"];
const LOSSY: &[&str] = &["MP3", "AAC", "Vorbis", "Opus", "Speex", "MPC"];

/// Lossy / Lossless / Hi-Res. Hi-Res = lossless with at least 24-bit depth or a rate above 48 kHz.
pub fn quality_label(codec: Option<&str>, bit_depth: Option<i64>, sample_rate: Option<i64>) -> Option<&'static str> {
    let codec = codec?;
    if LOSSY.contains(&codec) {
        Some("Lossy")
    } else if LOSSLESS.contains(&codec) {
        if bit_depth.is_some_and(|b| b >= 24) || sample_rate.is_some_and(|s| s > 48_000) {
            Some("Hi-Res")
        } else {
            Some("Lossless")
        }
    } else {
        None
    }
}

impl Db {
    pub fn file_info(&self, id: i64) -> rusqlite::Result<Option<FileInfo>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT codec, bit_depth, sample_rate, bitrate, channels, file_size FROM tracks WHERE id = ?1",
            params![id],
            |r| {
                let codec: Option<String> = r.get(0)?;
                let bit_depth: Option<i64> = r.get(1)?;
                let sample_rate: Option<i64> = r.get(2)?;
                Ok(FileInfo {
                    quality: quality_label(codec.as_deref(), bit_depth, sample_rate),
                    codec,
                    bit_depth,
                    sample_rate,
                    bitrate: r.get(3)?,
                    channels: r.get(4)?,
                    file_size: r.get(5)?,
                })
            },
        )
        .optional()
    }
}

#[cfg(test)]
mod tests {
    use super::quality_label;

    #[test]
    fn classifies_quality() {
        assert_eq!(quality_label(Some("MP3"), None, Some(44_100)), Some("Lossy"));
        assert_eq!(quality_label(Some("AAC"), Some(16), Some(44_100)), Some("Lossy"));
        assert_eq!(quality_label(Some("FLAC"), Some(16), Some(44_100)), Some("Lossless"));
        assert_eq!(quality_label(Some("FLAC"), Some(24), Some(48_000)), Some("Hi-Res"));
        assert_eq!(quality_label(Some("ALAC"), Some(16), Some(96_000)), Some("Hi-Res"));
        assert_eq!(quality_label(Some("FLAC"), None, None), Some("Lossless"));
        assert_eq!(quality_label(None, Some(24), Some(96_000)), None);
        assert_eq!(quality_label(Some("???"), None, None), None);
    }
}
