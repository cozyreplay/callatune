//! Cache of artist pictures downloaded from Deezer, and the rules for when one may be fetched.
//! Whether a cached picture is shown is decided by `library::ARTIST_SELECT`.

use super::settings::read_settings;
use super::Db;
use rusqlite::params;

/// How long a "Deezer has no picture for this artist" answer is trusted.
const MISS_TTL_SECS: i64 = 30 * 86_400;

impl Db {
    /// True only if Deezer pictures are enabled, artist pages use the circle avatar, the artist
    /// exists without an uploaded avatar, and nothing usable is cached yet.
    pub fn wants_deezer_avatar(&self, artist: &str, now: i64) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        let settings = read_settings(&conn)?;
        let enabled = settings.get("deezerAvatars").is_some_and(|v| v == "true");
        let banner = settings.get("artistLayout").is_some_and(|v| v == "banner");
        if !enabled || banner {
            return Ok(false);
        }
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM track_artists WHERE artist = ?1)
                AND NOT EXISTS(SELECT 1 FROM artist_images WHERE artist = ?1)
                AND NOT EXISTS(SELECT 1 FROM artist_deezer
                                WHERE artist = ?1 AND (path IS NOT NULL OR fetched_at > ?2))",
            params![artist, now - MISS_TTL_SECS],
            |r| r.get(0),
        )
    }

    /// Remember the outcome of a lookup; `path` is `None` when Deezer had no picture.
    pub fn save_deezer_avatar(&self, artist: &str, path: Option<&str>, now: i64) -> rusqlite::Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO artist_deezer (artist, path, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(artist) DO UPDATE SET path = excluded.path, fetched_at = excluded.fetched_at",
            params![artist, path, now],
        )?;
        Ok(())
    }
}
