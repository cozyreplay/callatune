//! Playlist import/export in the portable M3U8 format (also reads legacy M3U and PLS), so playlists
//! aren't locked inside the app's database. Pure parsing/formatting plus path matching; no DB access.

use std::collections::HashMap;
use std::path::Path;

/// One line of a playlist file: a location plus whatever display info the file carried.
#[derive(Debug, Default, Clone)]
pub struct ParsedEntry {
    pub location: String,
    /// "Artist - Title" (or just a title) from `#EXTINF` / PLS `Title`, used as a fallback matcher.
    pub label: Option<String>,
}

#[derive(Debug, Default)]
pub struct ParsedPlaylist {
    pub name: Option<String>,
    pub entries: Vec<ParsedEntry>,
}

/// What the exporter needs to know about each track.
pub struct ExportTrack<'a> {
    pub path: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    pub duration_ms: i64,
}

/// Decode as UTF-8 (BOM stripped); old `.m3u` files are often Latin-1, so fall back to that.
pub fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Path as written to the file: relative (with `/`) when it lives under `base`, else as stored.
fn export_location(path: &str, base: Option<&Path>) -> String {
    if let Some(base) = base {
        if let Ok(rel) = Path::new(path).strip_prefix(base) {
            let parts: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            return parts.join("/");
        }
    }
    path.to_string()
}

pub fn format_m3u8(name: &str, tracks: &[ExportTrack], base: Option<&Path>) -> String {
    let one_line = |s: &str| s.replace(['\r', '\n'], " ");
    let mut out = String::from("#EXTM3U\n");
    out.push_str(&format!("#PLAYLIST:{}\n", one_line(name)));
    for t in tracks {
        let secs = if t.duration_ms > 0 { (t.duration_ms + 500) / 1000 } else { -1 };
        let label = match (t.artist.is_empty(), t.title.is_empty()) {
            (false, false) => format!("{} - {}", t.artist, t.title),
            (true, false) => t.title.to_string(),
            _ => t.artist.to_string(),
        };
        out.push_str(&format!("#EXTINF:{secs},{}\n{}\n", one_line(&label), export_location(t.path, base)));
    }
    out
}

pub fn parse(text: &str, is_pls: bool) -> ParsedPlaylist {
    if is_pls { parse_pls(text) } else { parse_m3u(text) }
}

fn parse_m3u(text: &str) -> ParsedPlaylist {
    let mut out = ParsedPlaylist::default();
    let mut label: Option<String> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            label = rest.split_once(',').map(|(_, l)| l.trim().to_string()).filter(|l| !l.is_empty());
        } else if let Some(rest) = line.strip_prefix("#PLAYLIST:") {
            let n = rest.trim();
            if !n.is_empty() {
                out.name = Some(n.to_string());
            }
        } else if !line.starts_with('#') {
            out.entries.push(ParsedEntry { location: line.to_string(), label: label.take() });
        }
    }
    out
}

fn parse_pls(text: &str) -> ParsedPlaylist {
    let mut files: Vec<(u32, String)> = Vec::new();
    let mut titles: HashMap<u32, String> = HashMap::new();
    for line in text.lines().map(str::trim) {
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if let Some(n) = key.strip_prefix("file").and_then(|n| n.parse().ok()) {
            files.push((n, value.to_string()));
        } else if let Some(n) = key.strip_prefix("title").and_then(|n| n.parse().ok()) {
            titles.insert(n, value.to_string());
        }
    }
    files.sort_by_key(|(n, _)| *n);
    ParsedPlaylist {
        name: None,
        entries: files
            .into_iter()
            .map(|(n, location)| ParsedEntry { location, label: titles.remove(&n).filter(|t| !t.is_empty()) })
            .collect(),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Lowercased, `/`-separated form used only for comparisons (drive letters and case don't matter
/// when a playlist moves between machines).
pub fn normalize(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Turn a file entry into a comparable absolute-ish path, or None for streams we can't match.
fn entry_path(location: &str, base_dir: Option<&Path>) -> Option<String> {
    let lower = location.to_ascii_lowercase();
    let raw = if let Some(rest) = lower.strip_prefix("file:") {
        let rest = &location[location.len() - rest.len()..];
        let decoded = percent_decode(rest.trim_start_matches('/'));
        // `file:///C:/x` -> `C:/x`; `file:///home/x` -> `/home/x`.
        if decoded.as_bytes().get(1) == Some(&b':') { decoded } else { format!("/{decoded}") }
    } else if lower.contains("://") {
        return None;
    } else {
        location.to_string()
    };
    let n = normalize(&raw);
    let absolute = n.starts_with('/') || n.as_bytes().get(1) == Some(&b':');
    if absolute {
        return Some(n);
    }
    let rel = n.trim_start_matches("./");
    Some(match base_dir {
        Some(b) => format!("{}/{}", normalize(&b.to_string_lossy()).trim_end_matches('/'), rel),
        None => rel.to_string(),
    })
}

/// A library track as the matcher sees it.
pub struct Candidate {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
}

/// Maps playlist entries onto library tracks. Strategies, in order: exact path, best unique
/// trailing-path match (handles a moved music folder / different drive), then artist + title.
pub struct Matcher {
    by_path: HashMap<String, i64>,
    by_file: HashMap<String, Vec<(i64, String)>>,
    by_title: HashMap<String, Vec<(i64, String)>>,
}

fn file_name(norm: &str) -> &str {
    norm.rsplit('/').next().unwrap_or(norm)
}

impl Matcher {
    pub fn new(tracks: Vec<Candidate>) -> Self {
        let mut m = Matcher { by_path: HashMap::new(), by_file: HashMap::new(), by_title: HashMap::new() };
        for t in tracks {
            let n = normalize(&t.path);
            m.by_file.entry(file_name(&n).to_string()).or_default().push((t.id, n.clone()));
            m.by_path.insert(n, t.id);
            m.by_title.entry(t.title.trim().to_lowercase()).or_default().push((t.id, t.artist.to_lowercase()));
        }
        m
    }

    pub fn resolve(&self, entry: &ParsedEntry, base_dir: Option<&Path>) -> Option<i64> {
        if let Some(path) = entry_path(&entry.location, base_dir) {
            if let Some(&id) = self.by_path.get(&path) {
                return Some(id);
            }
            if let Some(id) = self.match_suffix(&path) {
                return Some(id);
            }
        }
        self.match_label(entry.label.as_deref()?)
    }

    fn match_suffix(&self, path: &str) -> Option<i64> {
        let cands = self.by_file.get(file_name(path))?;
        let want: Vec<&str> = path.split('/').rev().collect();
        let score = |c: &str| c.split('/').rev().zip(&want).take_while(|(a, b)| a == *b).count();
        let scored: Vec<(usize, i64)> = cands.iter().map(|(id, p)| (score(p), *id)).collect();
        let best = scored.iter().map(|s| s.0).max()?;
        let mut top = scored.iter().filter(|s| s.0 == best);
        match (top.next(), top.next()) {
            (Some(&(_, id)), None) => Some(id),
            _ => None, // ambiguous: several equally good files
        }
    }

    fn match_label(&self, label: &str) -> Option<i64> {
        let label = label.trim().to_lowercase();
        let mut hits = Vec::new();
        // "Artist - Title": try every dash as the split point; a bare label is just a title.
        for (i, _) in label.match_indices(" - ") {
            let (artist, title) = (label[..i].trim(), label[i + 3..].trim());
            if let Some(c) = self.by_title.get(title) {
                hits.extend(c.iter().filter(|(_, a)| a.contains(artist)).map(|(id, _)| *id));
            }
        }
        if hits.is_empty() {
            if let Some(c) = self.by_title.get(label.as_str()) {
                hits.extend(c.iter().map(|(id, _)| *id));
            }
        }
        hits.sort_unstable();
        hits.dedup();
        if hits.len() == 1 { Some(hits[0]) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(id: i64, path: &str, title: &str, artist: &str) -> Candidate {
        Candidate { id, path: path.into(), title: title.into(), artist: artist.into() }
    }

    #[test]
    fn roundtrip_and_relative_paths() {
        let tracks = [ExportTrack { path: "/music/a/x.mp3", title: "X", artist: "A", duration_ms: 61_000 }];
        let text = format_m3u8("Mix", &tracks, Some(Path::new("/music")));
        let p = parse(&text, false);
        assert_eq!(p.name.as_deref(), Some("Mix"));
        assert_eq!(p.entries[0].location, "a/x.mp3");
        assert_eq!(p.entries[0].label.as_deref(), Some("A - X"));
    }

    #[test]
    fn resolves_moved_library_and_relative() {
        let m = Matcher::new(vec![
            cand(1, r"D:\Music\Album\01 a.mp3", "a", "Art"),
            cand(2, r"D:\Music\Other\01 a.mp3", "b", "Art"),
        ]);
        let e = |l: &str| ParsedEntry { location: l.into(), label: None };
        assert_eq!(m.resolve(&e("/home/u/Music/Album/01 a.mp3"), None), Some(1));
        assert_eq!(m.resolve(&e("Other/01 a.mp3"), Some(Path::new(r"D:\Music"))), Some(2));
        assert_eq!(m.resolve(&e("01 a.mp3"), None), None); // ambiguous
        let by_label = ParsedEntry { location: "gone.mp3".into(), label: Some("Art - b".into()) };
        assert_eq!(m.resolve(&by_label, None), Some(2));
    }
}
