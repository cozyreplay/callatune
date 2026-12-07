//! Optional on-disk cache of lyrics from LRCLIB. Entries are keyed by what was searched for
//! (not by track id), so they survive rescans and go stale by themselves when tags change.

use super::settings::read_settings;
use super::Db;
use crate::lrclib::Record;
use rusqlite::{params, OptionalExtension};

/// The setting that allows lyrics to be saved and reused.
const CACHE_SETTING: &str = "cacheLyrics";
/// How long a "LRCLIB has no lyrics for this song" answer is trusted.
const MISS_TTL_SECS: i64 = 7 * 86_400;

impl Db {
    pub fn lyrics_cache_enabled(&self) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        Ok(read_settings(&conn)?.get(CACHE_SETTING).is_some_and(|v| v == "true"))
    }

    /// The saved answer for `key`: `None` if there is nothing usable, `Some(None)` for a
    /// remembered "no lyrics".
    pub fn cached_lyrics(&self, key: &str, now: i64) -> rusqlite::Result<Option<Option<Record>>> {
        let row = self
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT found, instrumental, plain, synced, fetched_at FROM lyrics_cache WHERE key = ?1",
                [key],
                |r| {
                    let found: bool = r.get(0)?;
                    let record = Record {
                        instrumental: r.get(1)?,
                        plain_lyrics: r.get(2)?,
                        synced_lyrics: r.get(3)?,
                        ..Record::default()
                    };
                    Ok((found, record, r.get::<_, i64>(4)?))
                },
            )
            .optional()?;
        Ok(match row {
            Some((true, record, _)) => Some(Some(record)),
            Some((false, _, at)) if at > now - MISS_TTL_SECS => Some(None),
            _ => None,
        })
    }

    /// Remember the outcome of a lookup; does nothing unless caching is allowed.
    pub fn save_lyrics(&self, key: &str, record: Option<&Record>, now: i64) -> rusqlite::Result<()> {
        if !self.lyrics_cache_enabled()? {
            return Ok(());
        }
        self.conn.lock().unwrap().execute(
            "INSERT OR REPLACE INTO lyrics_cache (key, found, instrumental, plain, synced, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                key,
                record.is_some(),
                record.is_some_and(|r| r.instrumental),
                record.and_then(|r| r.plain_lyrics.as_deref()),
                record.and_then(|r| r.synced_lyrics.as_deref()),
                now
            ],
        )?;
        Ok(())
    }

    /// Number of songs with saved lyrics.
    pub fn lyrics_cache_count(&self) -> rusqlite::Result<i64> {
        self.conn
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM lyrics_cache WHERE found", [], |r| r.get(0))
    }

    pub fn clear_lyrics_cache(&self) -> rusqlite::Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM lyrics_cache", [])?;
        Ok(())
    }
}
