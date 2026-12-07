//! Minimal client for Deezer's public API (https://developers.deezer.com/api), which needs no key.
//! Used only to look up one artist's picture on demand. Blocking: call off the IPC thread.

use serde::Deserialize;
use std::time::Duration;

const SEARCH_URL: &str = "https://api.deezer.com/search/artist";
const IMAGE_MAX_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct SearchResponse {
    /// Missing when Deezer answers with an `error` object (e.g. rate limit).
    data: Option<Vec<Candidate>>,
}

#[derive(Debug, Deserialize)]
struct Candidate {
    name: String,
    #[serde(default)]
    picture_xl: String,
    #[serde(default)]
    nb_fan: u64,
}

/// A URL is usable if it is on Deezer's image CDN and isn't the blank placeholder, whose
/// image id is empty ("/images/artist//...").
fn is_real_picture(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|rest| rest.split('/').next());
    host.is_some_and(|h| h.ends_with(".dzcdn.net")) && !url.contains("/images/artist//")
}

/// Picture of the most popular result whose name equals `artist` (ignoring case). Near matches
/// are rejected: no picture is better than someone else's.
fn pick_picture(artist: &str, candidates: Vec<Candidate>) -> Option<String> {
    let wanted = artist.trim().to_lowercase();
    candidates
        .into_iter()
        .filter(|c| c.name.trim().to_lowercase() == wanted && is_real_picture(&c.picture_xl))
        .max_by_key(|c| c.nb_fan)
        .map(|c| c.picture_xl)
}

/// Download the picture for `artist`. `Ok(None)` means Deezer has no picture under that name.
pub fn fetch_artist_picture(artist: &str) -> Result<Option<Vec<u8>>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let fail = |e: ureq::Error| format!("Couldn't reach Deezer: {e}");
    let body = agent
        .get(SEARCH_URL)
        .query("q", artist)
        .query("limit", "25")
        .call()
        .map_err(fail)?
        .body_mut()
        .read_to_string()
        .map_err(fail)?;
    let response: SearchResponse =
        serde_json::from_str(&body).map_err(|e| format!("Unexpected reply from Deezer: {e}"))?;
    let candidates = response.data.ok_or("Deezer refused the request; try again later.")?;
    let Some(url) = pick_picture(artist, candidates) else { return Ok(None) };
    let bytes = agent
        .get(&url)
        .call()
        .map_err(fail)?
        .body_mut()
        .with_config()
        .limit(IMAGE_MAX_BYTES)
        .read_to_vec()
        .map_err(fail)?;
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(name: &str, id: &str, nb_fan: u64) -> Candidate {
        let picture_xl = format!("https://cdn-images.dzcdn.net/images/artist/{id}/1000x1000.jpg");
        Candidate { name: name.into(), picture_xl, nb_fan }
    }

    #[test]
    fn picks_most_popular_exact_name_and_skips_placeholders() {
        let list = vec![
            candidate("Foo Fighters", "near", 999),
            candidate("foo", "small", 1),
            candidate("FOO", "big", 50),
            candidate("Foo", "", 500),
        ];
        assert!(pick_picture("Foo", list).unwrap().contains("/big/"));
        assert_eq!(pick_picture("Bar", vec![candidate("Barry", "x", 1)]), None);
        assert!(!is_real_picture("https://example.com/images/artist/x/1.jpg"));
    }
}
