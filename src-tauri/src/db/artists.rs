//! Multi-artist support. The raw tag text stays in `tracks.artist`; the individual artists of a
//! track live in `track_artists` and are re-derived whenever tracks are scanned or the
//! separator settings change, so editing separators never needs a rescan.
//!
//! A track's artists are: the artist tag split on every separator, plus anyone credited in a
//! bracketed title tag like "(ft. Name)" / "[feat. Name]".

use super::settings::read_settings;
use rusqlite::{params, Connection};

pub const KEY_SEPARATORS: &str = "artistSeparators";
pub const KEY_FEAT_TAGS: &str = "titleFeatTags";

pub const KEY_TITLE_SEPARATORS: &str = "titleSeparators";
pub const KEY_EXCEPTIONS: &str = "artistExceptions";

pub fn is_artist_setting(key: &str) -> bool {
    matches!(key, KEY_SEPARATORS | KEY_FEAT_TAGS | KEY_TITLE_SEPARATORS | KEY_EXCEPTIONS)
}

const DEFAULT_SEPARATORS: &[&str] = &[";"];
const DEFAULT_FEAT_TAGS: &[&str] = &["ft.", "feat."];
const DEFAULT_TITLE_SEPARATORS: &[&str] = &[","];
const DEFAULT_EXCEPTIONS: &[&str] = &["Tyler, The Creator"];

/// Separators and protected names used when splitting.
pub struct SplitRules {
    /// Split the artist tag.
    pub separators: Vec<String>,
    /// Split names inside a "(feat. ...)" group, in addition to `separators`.
    pub title_separators: Vec<String>,
    /// Names that are never split (case-insensitive), e.g. "Tyler, The Creator".
    pub exceptions: Vec<String>,
}

impl SplitRules {
    fn from_settings(settings: &std::collections::HashMap<String, String>) -> Self {
        SplitRules {
            separators: list_setting(settings.get(KEY_SEPARATORS), DEFAULT_SEPARATORS),
            title_separators: list_setting(settings.get(KEY_TITLE_SEPARATORS), DEFAULT_TITLE_SEPARATORS),
            exceptions: list_setting(settings.get(KEY_EXCEPTIONS), DEFAULT_EXCEPTIONS),
        }
    }
}

fn list_setting(raw: Option<&String>, default: &[&str]) -> Vec<String> {
    raw.and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
        .unwrap_or_else(|| default.iter().map(|s| s.to_string()).collect())
}

/// Byte range of the first case-insensitive match of any exception in `s[from..]`
/// (earliest start, longest on ties).
fn find_exception(s: &str, from: usize, exceptions: &[String]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for ex in exceptions.iter().map(|e| e.trim()).filter(|e| !e.is_empty()) {
        let ex_lower = ex.to_lowercase();
        for (i, _) in s[from..].char_indices() {
            let i = from + i;
            let end = i + ex.len();
            if end > s.len() || !s.is_char_boundary(end) {
                continue;
            }
            if s[i..end].to_lowercase() == ex_lower {
                if best.map_or(true, |(bs, be)| i < bs || (i == bs && end > be)) {
                    best = Some((i, end));
                }
                break;
            }
        }
    }
    best
}

/// Split `s` on every (non-empty) separator, leaving exception names intact.
fn split_all(s: &str, separators: &[String], exceptions: &[String]) -> Vec<String> {
    let split_plain = |text: &str| -> Vec<String> {
        let mut parts = vec![text.to_string()];
        for sep in separators.iter().filter(|s| !s.is_empty()) {
            parts = parts
                .into_iter()
                .flat_map(|p| p.split(sep.as_str()).map(String::from).collect::<Vec<_>>())
                .collect();
        }
        parts
    };
    // Appends a segment's pieces; the first piece continues the previous part (no separator
    // between an exception and its neighbouring text).
    fn append(parts: &mut Vec<String>, pieces: Vec<String>) {
        for (i, p) in pieces.into_iter().enumerate() {
            match parts.last_mut() {
                Some(last) if i == 0 => last.push_str(&p),
                _ => parts.push(p),
            }
        }
    }
    let mut parts: Vec<String> = Vec::new();
    let mut pos = 0;
    while let Some((start, end)) = find_exception(s, pos, exceptions) {
        append(&mut parts, split_plain(&s[pos..start]));
        append(&mut parts, vec![s[start..end].to_string()]);
        pos = end;
    }
    append(&mut parts, split_plain(&s[pos..]));
    parts
}

/// If `inner` (the text inside a bracket pair) starts with one of `tags`, return the rest.
/// Tags ending in a letter (e.g. "with") must be followed by whitespace; "ft." needn't be.
fn strip_feat_tag<'a>(inner: &'a str, tags: &[&String]) -> Option<&'a str> {
    let t = inner.trim_start();
    for tag in tags {
        let n = tag.len();
        if t.len() < n || !t.is_char_boundary(n) || t[..n].to_lowercase() != tag.to_lowercase() {
            continue;
        }
        let rest = &t[n..];
        let word_tag = tag.chars().last().is_some_and(char::is_alphanumeric);
        if word_tag && !rest.starts_with(char::is_whitespace) {
            continue;
        }
        return Some(rest.trim());
    }
    None
}

/// Everyone credited in the title via "(tag Name)" or "[tag Name]".
fn featured_in_title<'a>(title: &'a str, feat_tags: &[String]) -> Vec<&'a str> {
    let mut tags: Vec<&String> = feat_tags.iter().filter(|t| !t.trim().is_empty()).collect();
    tags.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut out = Vec::new();
    for (i, c) in title.char_indices() {
        let close = match c {
            '(' => ')',
            '[' => ']',
            _ => continue,
        };
        let start = i + 1;
        if let Some(rel) = title[start..].find(close) {
            if let Some(names) = strip_feat_tag(&title[start..start + rel], &tags) {
                out.push(names);
            }
        }
    }
    out
}

/// All artists of one track, primary artist first, without duplicates. Never empty.
pub fn split_artists(raw_artist: &str, title: &str, rules: &SplitRules, feat_tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |name: &str| {
        let name = name.trim();
        if !name.is_empty() && !out.iter().any(|x| x.to_lowercase() == name.to_lowercase()) {
            out.push(name.to_string());
        }
    };
    for part in split_all(raw_artist, &rules.separators, &rules.exceptions) {
        push(&part);
    }
    let feat_seps: Vec<String> = rules.separators.iter().chain(&rules.title_separators).cloned().collect();
    for group in featured_in_title(title, feat_tags) {
        for part in split_all(group, &feat_seps, &rules.exceptions) {
            push(&part);
        }
    }
    if out.is_empty() {
        out.push(raw_artist.trim().to_string());
    }
    out
}

/// Whether `name` is the album artist, or one of them when the album-artist tag lists several.
pub fn is_album_artist(album_artist: &str, name: &str, rules: &SplitRules) -> bool {
    let name = name.to_lowercase();
    let matches = |s: &str| s.trim().to_lowercase() == name;
    matches(album_artist) || split_all(album_artist, &rules.separators, &rules.exceptions).iter().any(|p| matches(p))
}

pub fn read_split_rules(conn: &Connection) -> rusqlite::Result<SplitRules> {
    Ok(SplitRules::from_settings(&read_settings(conn)?))
}

/// Re-derive `track_artists` and each track's effective `album_artist` for the whole library.
/// Album artist = the album-artist tag if present, else the track's primary artist, so a
/// "(feat. X)" track stays in its album.
pub fn rebuild_track_artists(conn: &mut Connection) -> rusqlite::Result<()> {
    let settings = read_settings(conn)?;
    let rules = SplitRules::from_settings(&settings);
    let feat_tags = list_setting(settings.get(KEY_FEAT_TAGS), DEFAULT_FEAT_TAGS);

    let tx = conn.transaction()?;
    let rows: Vec<(i64, String, String, Option<String>)> = {
        let mut stmt = tx.prepare("SELECT id, title, artist, album_artist_tag FROM tracks")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    tx.execute("DELETE FROM track_artists", [])?;
    {
        let mut insert =
            tx.prepare("INSERT OR IGNORE INTO track_artists (track_id, artist, position) VALUES (?1, ?2, ?3)")?;
        let mut set_album_artist = tx.prepare("UPDATE tracks SET album_artist = ?2 WHERE id = ?1")?;
        for (id, title, artist, tag) in rows {
            let names = split_artists(&artist, &title, &rules, &feat_tags);
            for (i, name) in names.iter().enumerate() {
                insert.execute(params![id, name, i as i64])?;
            }
            let album_artist = tag
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| names[0].clone());
            set_album_artist.execute(params![id, album_artist])?;
        }
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn rules(sep: &[&str], title_sep: &[&str], ex: &[&str]) -> SplitRules {
        SplitRules { separators: s(sep), title_separators: s(title_sep), exceptions: s(ex) }
    }
    fn defaults() -> (SplitRules, Vec<String>) {
        (rules(DEFAULT_SEPARATORS, DEFAULT_TITLE_SEPARATORS, DEFAULT_EXCEPTIONS), s(DEFAULT_FEAT_TAGS))
    }

    #[test]
    fn splits_on_semicolons() {
        let (r, ft) = defaults();
        assert_eq!(split_artists("Example; Example2;Example3", "Song", &r, &ft), ["Example", "Example2", "Example3"]);
    }

    #[test]
    fn commas_in_artist_tag_not_split() {
        let (r, ft) = defaults();
        assert_eq!(split_artists("Tyler, The Creator", "Song", &r, &ft), ["Tyler, The Creator"]);
        assert_eq!(split_artists("A, B", "Song", &r, &ft), ["A, B"]);
    }

    #[test]
    fn extracts_ft_and_feat_from_title() {
        let (r, ft) = defaults();
        assert_eq!(split_artists("Main", "Song (ft. Guest)", &r, &ft), ["Main", "Guest"]);
        assert_eq!(split_artists("Main", "Song (Feat. Guest)", &r, &ft), ["Main", "Guest"]);
        assert_eq!(split_artists("Main", "Song [feat. Guest]", &r, &ft), ["Main", "Guest"]);
        assert_eq!(split_artists("Main", "Song (ft.Guest)", &r, &ft), ["Main", "Guest"]);
    }

    #[test]
    fn featured_names_split_on_commas_and_separators() {
        let (r, ft) = defaults();
        assert_eq!(split_artists("Main", "Song (feat. A, B)", &r, &ft), ["Main", "A", "B"]);
        assert_eq!(split_artists("Main; Guest", "Song (feat. Guest; Other)", &r, &ft), ["Main", "Guest", "Other"]);
    }

    #[test]
    fn title_separators_are_customisable() {
        let ft = s(DEFAULT_FEAT_TAGS);
        let r = rules(&[";"], &["&"], &[]);
        assert_eq!(split_artists("Main", "Song (feat. A, B & C)", &r, &ft), ["Main", "A, B", "C"]);
        let none = rules(&[";"], &[], &[]);
        assert_eq!(split_artists("Main", "Song (feat. A, B)", &none, &ft), ["Main", "A, B"]);
    }

    #[test]
    fn exceptions_are_protected_case_insensitively() {
        let (r, ft) = defaults();
        assert_eq!(split_artists("Main", "Song (feat. Tyler, The Creator)", &r, &ft), ["Main", "Tyler, The Creator"]);
        assert_eq!(
            split_artists("Main", "Song (feat. tyler, the creator, Guest)", &r, &ft),
            ["Main", "tyler, the creator", "Guest"]
        );
        assert_eq!(split_artists("Tyler, the Creator; Guest", "Song", &r, &ft), ["Tyler, the Creator", "Guest"]);
        let custom = rules(&[";"], &[","], &["Earth, Wind"]);
        assert_eq!(split_artists("Main", "Song (ft. Earth, Wind, Fire)", &custom, &ft), ["Main", "Earth, Wind", "Fire"]);
    }

    #[test]
    fn custom_tags_and_word_boundaries() {
        let r = rules(&[";"], &[","], &[]);
        let ft = s(&["ft.", "feat.", "with"]);
        assert_eq!(split_artists("Main", "Song (With Guest)", &r, &ft), ["Main", "Guest"]);
        assert_eq!(split_artists("Main", "Song (withdrawn)", &r, &ft), ["Main"]);
        assert_eq!(split_artists("Main", "ft. Guest", &r, &ft), ["Main"]);
    }

    #[test]
    fn album_artist_ownership() {
        let (r, _) = defaults();
        assert!(is_album_artist("Main", "main", &r));
        assert!(is_album_artist("Main; Other", "Other", &r));
        assert!(is_album_artist("Tyler, The Creator", "Tyler, The Creator", &r));
        assert!(!is_album_artist("Main", "Guest", &r));
        assert!(!is_album_artist("Various Artists", "Guest", &r));
    }

    #[test]
    fn custom_separator_and_empty_inputs() {
        let ft = s(&["ft."]);
        assert_eq!(split_artists("A / B", "Song", &rules(&[";", "/"], &[","], &[]), &ft), ["A", "B"]);
        assert_eq!(split_artists("A; B", "Song", &rules(&[], &[], &[]), &ft), ["A; B"]);
        assert_eq!(split_artists(";", "Song", &rules(&[";"], &[], &[]), &ft), [";"]);
    }
}
