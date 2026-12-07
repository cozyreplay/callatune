//! User-uploaded artist pictures. They override the default (first track's album art) and live
//! outside the art cache, so "Remove all songs" never deletes them. There are two slots: the circle
//! avatar (`artist_images`) and the banner (`artist_banners`).

use super::Db;
use rusqlite::{params, OptionalExtension};

/// Which of an artist's pictures to touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Avatar,
    Banner,
}

impl ImageKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "avatar" => Ok(Self::Avatar),
            "banner" => Ok(Self::Banner),
            other => Err(format!("unknown image kind: {other}")),
        }
    }

    fn table(self) -> &'static str {
        match self {
            Self::Avatar => "artist_images",
            Self::Banner => "artist_banners",
        }
    }
}

impl Db {
    /// Point `artist` at `path`. Returns the previous image path if it is now unused (safe to delete).
    pub fn set_artist_image(&self, artist: &str, path: &str, kind: ImageKind) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let t = kind.table();
        let old: Option<String> = conn
            .query_row(&format!("SELECT path FROM {t} WHERE artist = ?1"), [artist], |r| r.get(0))
            .optional()?;
        conn.execute(
            &format!(
                "INSERT INTO {t} (artist, path) VALUES (?1, ?2)
                 ON CONFLICT(artist) DO UPDATE SET path = excluded.path"
            ),
            params![artist, path],
        )?;
        Self::unused(&conn, old)
    }

    /// Remove an artist's custom picture. Returns its path if nothing else still uses it.
    pub fn clear_artist_image(&self, artist: &str, kind: ImageKind) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let t = kind.table();
        let old: Option<String> = conn
            .query_row(&format!("SELECT path FROM {t} WHERE artist = ?1"), [artist], |r| r.get(0))
            .optional()?;
        conn.execute(&format!("DELETE FROM {t} WHERE artist = ?1"), [artist])?;
        Self::unused(&conn, old)
    }

    /// A path is unused when neither table references it any more.
    fn unused(conn: &rusqlite::Connection, path: Option<String>) -> rusqlite::Result<Option<String>> {
        let Some(path) = path else { return Ok(None) };
        let in_use: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM artist_images WHERE path = ?1)
                 OR EXISTS(SELECT 1 FROM artist_banners WHERE path = ?1)",
            [&path],
            |r| r.get(0),
        )?;
        Ok((!in_use).then_some(path))
    }
}
