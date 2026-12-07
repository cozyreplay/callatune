//! Minimal client for LRCLIB's public lyrics API (https://lrclib.net/docs), which needs no key.
//! Used only to look up the lyrics of one song on demand. Blocking: call off the IPC thread.

use serde::{Deserialize, Serialize};
use std::time::Duration;

const GET_URL: &str = "https://lrclib.net/api/get";
const SEARCH_URL: &str = "https://lrclib.net/api/search";
const USER_AGENT: &str = concat!("CallaTune/", env!("CARGO_PKG_VERSION"));
/// Timestamps are only trusted from a version whose length is this close to the file's.
const SYNC_TOLERANCE_SECS: f64 = 3.0;
/// Further off than this, a search result is treated as a different recording altogether.
const PLAIN_TOLERANCE_SECS: f64 = 20.0;

/// What LRCLIB knows about a song, as it sends it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub track_name: Option<String>,
    pub artist_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    /// LRC format: one `[mm:ss.xx] words` line per lyric.
    pub synced_lyrics: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

/// The song being looked up.
pub struct Query<'a> {
    pub title: &'a str,
    /// The title without any "(ft. Name)" text.
    pub plain_title: &'a str,
    /// The artist tag as written.
    pub artist: &'a str,
    pub primary_artist: &'a str,
    /// Empty when unknown.
    pub album: &'a str,
    pub duration_secs: u64,
}

/// Timestamp of one `[mm:ss]`, `[mm:ss.xx]` or `[mm:ss:xx]` tag body, in milliseconds.
fn parse_timestamp(tag: &str) -> Option<u64> {
    let (min, rest) = tag.split_once(':')?;
    let (sec, frac) = match rest.split_once(['.', ':']) {
        Some((s, f)) => (s, f),
        None => (rest, ""),
    };
    let digits = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(min) || !digits(sec) || !(frac.is_empty() || digits(frac)) {
        return None;
    }
    let millis = format!("{frac:0<3}")[..3].parse::<u64>().ok()?;
    Some(min.parse::<u64>().ok()? * 60_000 + sec.parse::<u64>().ok()? * 1000 + millis)
}

/// Lines of an LRC document in time order. Metadata tags ("[ar:...]") and untimed lines are
/// dropped; empty timed lines are kept, as they mark instrumental breaks.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        // A repeated line may carry several timestamps.
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(ms) = parse_timestamp(tag) else { break };
            times.push(ms);
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|time_ms| LyricLine { time_ms, text: rest.trim().to_string() }));
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

/// Lowercased letters and digits only, so punctuation differences don't hide a match.
fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn has_text(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|s| !s.trim().is_empty())
}

/// The best search result for `query`: same title and artist, close in length, preferring ones
/// with usable timestamps. Timestamps are removed from a version of a different length.
fn pick_result(query: &Query, results: Vec<Record>) -> Option<Record> {
    let titles = [normalize(query.title), normalize(query.plain_title)];
    let artist = normalize(query.primary_artist);
    results
        .into_iter()
        .filter_map(|mut r| {
            let title = normalize(r.track_name.as_deref().unwrap_or_default());
            let by = normalize(r.artist_name.as_deref().unwrap_or_default());
            if title.is_empty() || !titles.contains(&title) || artist.is_empty() || !by.contains(&artist) {
                return None;
            }
            let off = (r.duration? - query.duration_secs as f64).abs();
            if off > PLAIN_TOLERANCE_SECS {
                return None;
            }
            if off > SYNC_TOLERANCE_SECS {
                r.synced_lyrics = None;
            }
            let rank = if has_text(&r.synced_lyrics) {
                0
            } else if has_text(&r.plain_lyrics) {
                1
            } else if r.instrumental && off <= SYNC_TOLERANCE_SECS {
                2
            } else {
                return None;
            };
            Some((rank, off, r))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, r)| r)
}

fn read<T: serde::de::DeserializeOwned>(
    request: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
) -> Result<Option<T>, String> {
    let mut response = match request.call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(format!("Couldn't reach LRCLIB: {e}")),
    };
    let body = response.body_mut().read_to_string().map_err(|e| format!("Couldn't reach LRCLIB: {e}"))?;
    serde_json::from_str(&body).map(Some).map_err(|e| format!("Unexpected reply from LRCLIB: {e}"))
}

/// Look up a song's lyrics: first an exact match, then a search. `Ok(None)` means LRCLIB has none.
pub fn fetch_lyrics(query: &Query) -> Result<Option<Record>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(USER_AGENT)
        .build()
        .into();

    let mut exact = agent
        .get(GET_URL)
        .query("track_name", query.title)
        .query("artist_name", query.artist)
        .query("duration", query.duration_secs.to_string());
    if !query.album.is_empty() {
        exact = exact.query("album_name", query.album);
    }
    let exact: Option<Record> = read(exact)?;
    // An exact match without timestamps may still have a synced sibling among the search results.
    if exact.as_ref().is_some_and(|r| r.instrumental || has_text(&r.synced_lyrics)) {
        return Ok(exact);
    }

    let search = agent
        .get(SEARCH_URL)
        .query("track_name", query.plain_title)
        .query("artist_name", query.primary_artist);
    let found = match read::<Vec<Record>>(search) {
        Ok(results) => pick_result(query, results.unwrap_or_default()),
        // The exact match is still worth showing if only the search failed.
        Err(e) if exact.is_none() => return Err(e),
        Err(_) => None,
    };
    let exact = exact.filter(|r| has_text(&r.plain_lyrics));
    Ok(match (exact, found) {
        (Some(e), Some(f)) if !has_text(&f.synced_lyrics) => Some(e),
        (e, f) => f.or(e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_timestamps_repeats_and_skips_metadata() {
        let lines = parse_lrc("[ar:Someone]\n[00:12.50] second\n[00:01.5][01:00] chorus\n[00:20.123]\nloose text");
        let got: Vec<(u64, &str)> = lines.iter().map(|l| (l.time_ms, l.text.as_str())).collect();
        assert_eq!(got, [(1500, "chorus"), (12_500, "second"), (20_123, ""), (60_000, "chorus")]);
        assert!(parse_lrc("just words").is_empty());
    }

    fn record(title: &str, artist: &str, duration: f64, synced: bool) -> Record {
        Record {
            track_name: Some(title.into()),
            artist_name: Some(artist.into()),
            duration: Some(duration),
            instrumental: false,
            plain_lyrics: Some("words".into()),
            synced_lyrics: synced.then(|| "[00:01.00] words".into()),
        }
    }

    #[test]
    fn search_pick_wants_same_song_and_only_trusts_timing_of_same_length() {
        let query = Query {
            title: "Song (ft. B)",
            plain_title: "Song",
            artist: "A; B",
            primary_artist: "A",
            album: "",
            duration_secs: 200,
        };
        let picked = pick_result(
            &query,
            vec![
                record("Song", "Other", 200.0, true),
                record("Song 2", "A", 200.0, true),
                record("Song", "A", 400.0, true),
                record("Song", "A", 201.0, false),
                record("song!", "A & B", 202.0, true),
            ],
        )
        .unwrap();
        assert_eq!((picked.duration, picked.synced_lyrics.is_some()), (Some(202.0), true));

        let longer = pick_result(&query, vec![record("Song", "A", 210.0, true)]).unwrap();
        assert_eq!(longer.synced_lyrics, None);
        assert_eq!(pick_result(&query, vec![record("Song", "Other", 200.0, true)]), None);
    }
}
