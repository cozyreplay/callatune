mod art;

use crate::db::NewTrack;
use crate::db::AudioInfo;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::mp4::{Mp4Codec, Mp4File};
use lofty::tag::{Accessor, ItemKey};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use walkdir::WalkDir;

const EXTENSIONS: &[&str] = &["mp3", "flac", "m4a", "mp4", "aac", "ogg", "opus", "wav"];

pub struct ScanResult {
    pub tracks: Vec<NewTrack>,
    pub skipped: usize,
}

/// Recursively scan `root` for audio files and read their tags.
/// Files that cannot be parsed are counted in `skipped`.
pub use art::{clear_cache, import_artist_image, import_artist_image_bytes};

pub fn scan(root: &Path, art_dir: &Path) -> ScanResult {
    let mut tracks = Vec::new();
    let mut skipped = 0;

    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        if !entry.file_type().is_file() || !is_audio(path) {
            continue;
        }
        match read_track(path, art_dir) {
            Some(t) => tracks.push(t),
            None => skipped += 1,
        }
    }
    ScanResult { tracks, skipped }
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn read_track(path: &Path, art_dir: &Path) -> Option<NewTrack> {
    let tagged = lofty::read_from_path(path).ok()?;
    let duration_ms = tagged.properties().duration().as_millis() as u64;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    let title = tag
        .and_then(|t| t.title().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Unknown Title".into())
        });
    let artist = tag
        .and_then(|t| t.artist().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Unknown Artist".into());
    let album = tag
        .and_then(|t| t.album().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Unknown Album".into());

    Some(NewTrack {
        path: path.to_string_lossy().into_owned(),
        title,
        artist,
        album,
        duration_ms,
        track_no: tag.and_then(|t| t.track()),
        year: tag.and_then(|t| t.date()).map(|d| d.year as u32),
        art_path: tag
            .and_then(|t| art::cache_cover(t, art_dir))
            .or_else(|| art::folder_cover(path, art_dir)),
        audio: audio_info(path, &tagged),
        album_artist_tag: tag
            .and_then(|t| t.get_string(ItemKey::AlbumArtist).map(str::to_string))
            .filter(|s| !s.trim().is_empty()),
        // Multi-value genre frames are joined with ";" (the default genre separator).
        genre: tag
            .map(|t| {
                t.get_strings(ItemKey::Genre)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|s| !s.is_empty()),
    })
}

fn audio_info(path: &Path, tagged: &lofty::file::TaggedFile) -> AudioInfo {
    let props = tagged.properties();
    AudioInfo {
        codec: codec_name(path, tagged.file_type()),
        bit_depth: props.bit_depth().map(u32::from),
        sample_rate: props.sample_rate(),
        // Prefer the audio-stream bitrate; fall back to the whole-file average.
        bitrate: props.audio_bitrate().or_else(|| props.overall_bitrate()),
        channels: props.channels().map(u32::from),
        file_size: std::fs::metadata(path).ok().map(|m| m.len()),
    }
}

/// Human-readable codec name. MP4 containers can hold AAC or ALAC, so those get a second look.
fn codec_name(path: &Path, file_type: FileType) -> Option<String> {
    let name = match file_type {
        FileType::Aac => "AAC",
        FileType::Aiff => "AIFF",
        FileType::Ape => "APE",
        FileType::Flac => "FLAC",
        FileType::Mpeg => "MP3",
        FileType::Mpc => "MPC",
        FileType::Opus => "Opus",
        FileType::Vorbis => "Vorbis",
        FileType::Speex => "Speex",
        FileType::Wav => "WAV",
        FileType::WavPack => "WavPack",
        FileType::Mp4 => return mp4_codec(path),
        _ => return None,
    };
    Some(name.to_string())
}

fn mp4_codec(path: &Path) -> Option<String> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let mp4 = Mp4File::read_from(&mut reader, ParseOptions::new().read_tags(false)).ok()?;
    let name = match mp4.properties().codec()? {
        Mp4Codec::AAC => "AAC",
        Mp4Codec::ALAC => "ALAC",
        Mp4Codec::MP3 => "MP3",
        Mp4Codec::FLAC => "FLAC",
        _ => return None,
    };
    Some(name.to_string())
}
