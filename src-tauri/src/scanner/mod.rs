mod art;

use crate::db::NewTrack;
use crate::db::AudioInfo;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::mp4::{Mp4Codec, Mp4File};
use lofty::tag::{Accessor, ItemKey};
use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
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

    for path in audio_files(root) {
        match read_track(&path, art_dir) {
            Some(t) => tracks.push(t),
            None => skipped += 1,
        }
    }
    ScanResult { tracks, skipped }
}

/// Every audio file under `root`, following symlinks. A file reachable by several paths is listed
/// once, preferring the path that doesn't go through a link.
fn audio_files(root: &Path) -> Vec<PathBuf> {
    let real_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut found: Vec<(bool, PathBuf, PathBuf)> = WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        // Link loops and unreadable entries come back as errors and are left out.
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_audio(e.path()))
        .map(|e| {
            let path = e.into_path();
            let real = path.canonicalize().unwrap_or_else(|_| path.clone());
            let direct = path.strip_prefix(root).is_ok_and(|rest| real_root.join(rest) == real);
            (!direct, path, real)
        })
        .collect();
    found.sort();
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter_map(|(_, path, real)| seen.insert(real).then_some(path))
        .collect()
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn read_track(path: &Path, art_dir: &Path) -> Option<NewTrack> {
    // The library stores paths as text. A name that isn't valid UTF-8 can't be stored without
    // changing it, and then it wouldn't open, so such files are counted as skipped.
    let stored_path = path.to_str()?;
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
        path: stored_path.to_owned(),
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn follows_symlinks_without_duplicates_or_loops() {
        let base = std::env::temp_dir().join(format!("callatune-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, outside) = (base.join("music"), base.join("outside"));
        std::fs::create_dir_all(root.join("z-album")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("z-album/a.mp3"), b"x").unwrap();
        std::fs::write(outside.join("b.mp3"), b"x").unwrap();
        std::fs::write(outside.join("c.mp3"), b"x").unwrap();
        symlink(outside.join("c.mp3"), root.join("c.mp3")).unwrap();
        symlink(&outside, root.join("linked")).unwrap();
        symlink(root.join("z-album"), root.join("a-shortcut")).unwrap();
        symlink(&root, root.join("loop")).unwrap();
        symlink(base.join("nowhere"), root.join("dangling")).unwrap();

        // c.mp3 is outside the folder, so only one of its two links is listed.
        let mut expected = vec![root.join("c.mp3"), root.join("linked/b.mp3"), root.join("z-album/a.mp3")];
        let mut got = audio_files(&root);
        got.sort();
        expected.sort();
        assert_eq!(got, expected);
        let _ = std::fs::remove_dir_all(base);
    }
}
