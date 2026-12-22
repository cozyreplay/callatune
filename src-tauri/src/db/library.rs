//! Read-only browse queries: artists, albums, track details and search.
//! Artists and albums are derived from `tracks` (no separate tables).

use super::artists::{is_album_artist, read_split_rules};
use super::{map_track, Db, Track, TRACK_SELECT};
use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub name: String,
    pub track_count: i64,
    pub album_count: i64,
    /// The user's uploaded picture if there is one, else the cached Deezer picture (when that
    /// setting is on), else the first track's album art.
    pub art_path: Option<String>,
    pub has_custom_image: bool,
    /// Picture for the banner header: uploaded banner, else the avatar (uploaded, then Deezer), else
    /// album art.
    pub banner_path: Option<String>,
    pub has_custom_banner: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub album: String,
    pub artist: String,
    pub year: Option<i64>,
    pub track_count: i64,
    pub duration_ms: i64,
    pub art_path: Option<String>,
    /// Most common genre among the album's tracks.
    pub genre: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub summary: ArtistSummary,
    /// Albums where this artist is (one of) the album artist(s).
    pub albums: Vec<AlbumSummary>,
    /// Other artists' albums that this artist appears on.
    pub featured_on: Vec<AlbumSummary>,
    pub top_tracks: Vec<Track>,
    pub all_tracks: Vec<Track>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub summary: AlbumSummary,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackStats {
    pub play_count: i64,
    /// Epoch seconds of the most recent counted listen.
    pub last_played_at: Option<i64>,
    pub total_listened_ms: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
    pub playlists: Vec<super::playlists::Playlist>,
}

// Artists come from `track_artists` (one row per artist per track); alias `a`.
pub(super) const ARTIST_SELECT: &str = "SELECT a.artist, COUNT(DISTINCT t.id), COUNT(DISTINCT t.album),
        COALESCE(
           (SELECT ai.path FROM artist_images ai WHERE ai.artist = a.artist),
           (SELECT ad.path FROM artist_deezer ad WHERE ad.artist = a.artist
              AND EXISTS(SELECT 1 FROM settings WHERE key = 'deezerAvatars' AND value = 'true')),
           (SELECT x.art_path FROM tracks x JOIN track_artists xa ON xa.track_id = x.id
              WHERE xa.artist = a.artist AND x.art_path IS NOT NULL LIMIT 1)),
        EXISTS(SELECT 1 FROM artist_images ai WHERE ai.artist = a.artist),
        COALESCE(
           (SELECT ab.path FROM artist_banners ab WHERE ab.artist = a.artist),
           (SELECT ai.path FROM artist_images ai WHERE ai.artist = a.artist),
           (SELECT ad.path FROM artist_deezer ad WHERE ad.artist = a.artist
              AND EXISTS(SELECT 1 FROM settings WHERE key = 'deezerAvatars' AND value = 'true')),
           (SELECT x.art_path FROM tracks x JOIN track_artists xa ON xa.track_id = x.id
              WHERE xa.artist = a.artist AND x.art_path IS NOT NULL LIMIT 1)),
        EXISTS(SELECT 1 FROM artist_banners ab WHERE ab.artist = a.artist)
     FROM track_artists a JOIN tracks t ON t.id = a.track_id";

// An album is identified by `(album, album_artist)`; `artist` in the summary is the album artist.
pub(super) const ALBUM_SELECT: &str = "SELECT t.album, t.album_artist, MAX(t.year), COUNT(*), SUM(t.duration_ms),
        (SELECT x.art_path FROM tracks x
           WHERE x.album = t.album AND x.album_artist = t.album_artist AND x.art_path IS NOT NULL LIMIT 1),
        (SELECT x.genre FROM tracks x
           WHERE x.album = t.album AND x.album_artist = t.album_artist AND x.genre IS NOT NULL
           GROUP BY x.genre ORDER BY COUNT(*) DESC, x.genre LIMIT 1)
     FROM tracks t";

pub(super) fn map_artist(r: &Row) -> rusqlite::Result<ArtistSummary> {
    Ok(ArtistSummary {
        name: r.get(0)?,
        track_count: r.get(1)?,
        album_count: r.get(2)?,
        art_path: r.get(3)?,
        has_custom_image: r.get(4)?,
        banner_path: r.get(5)?,
        has_custom_banner: r.get(6)?,
    })
}

pub(super) fn map_album(r: &Row) -> rusqlite::Result<AlbumSummary> {
    Ok(AlbumSummary {
        album: r.get(0)?,
        artist: r.get(1)?,
        year: r.get(2)?,
        track_count: r.get(3)?,
        duration_ms: r.get(4)?,
        art_path: r.get(5)?,
        genre: r.get(6)?,
    })
}

/// Escape `%`, `_` and the escape char itself for use in `LIKE ... ESCAPE '\'`.
fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl Db {
    pub fn list_artists(&self) -> rusqlite::Result<Vec<ArtistSummary>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!("{ARTIST_SELECT} GROUP BY a.artist ORDER BY a.artist COLLATE NOCASE"))?;
        let rows = stmt.query_map([], map_artist)?;
        rows.collect()
    }

    pub fn list_albums(&self) -> rusqlite::Result<Vec<AlbumSummary>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "{ALBUM_SELECT} GROUP BY t.album, t.album_artist
             ORDER BY t.album COLLATE NOCASE, t.album_artist COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([], map_album)?;
        rows.collect()
    }

    pub fn artist_detail(&self, name: &str) -> rusqlite::Result<Option<ArtistDetail>> {
        let conn = self.conn.lock().unwrap();
        let summary = conn
            .query_row(&format!("{ARTIST_SELECT} WHERE a.artist = ?1 GROUP BY a.artist"), [name], map_artist)
            .optional()?;
        let Some(mut summary) = summary else { return Ok(None) };

        let appears_on = {
            let mut stmt = conn.prepare(&format!(
                "{ALBUM_SELECT}
                 WHERE t.id IN (SELECT track_id FROM track_artists WHERE artist = ?1)
                 GROUP BY t.album, t.album_artist
                 ORDER BY MAX(t.year) DESC, t.album COLLATE NOCASE"
            ))?;
            let rows = stmt.query_map([name], map_album)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let rules = read_split_rules(&conn)?;
        let (albums, featured_on): (Vec<_>, Vec<_>) =
            appears_on.into_iter().partition(|a| is_album_artist(&a.artist, &summary.name, &rules));
        // The header's album count matches the discography, not every album they appear on.
        summary.album_count = albums.len() as i64;

        // Most-played first; unplayed tracks fall back to most recently added.
        let top_tracks = {
            let mut stmt = conn.prepare(&format!(
                "{TRACK_SELECT} LEFT JOIN play_history p ON p.track_id = t.id
                 WHERE t.id IN (SELECT track_id FROM track_artists WHERE artist = ?1)
                 GROUP BY t.id
                 ORDER BY COUNT(p.id) DESC, t.added_at DESC, t.id DESC
                 LIMIT 5"
            ))?;
            let rows = stmt.query_map([name], map_track)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let all_tracks = {
            let mut stmt = conn.prepare(&format!(
                "{TRACK_SELECT}
                 WHERE t.id IN (SELECT track_id FROM track_artists WHERE artist = ?1)
                 ORDER BY album COLLATE NOCASE, COALESCE(track_no, 0), title COLLATE NOCASE"
            ))?;
            let rows = stmt.query_map([name], map_track)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        Ok(Some(ArtistDetail { summary, albums, featured_on, top_tracks, all_tracks }))
    }

    pub fn album_detail(&self, album: &str, artist: &str) -> rusqlite::Result<Option<AlbumDetail>> {
        let conn = self.conn.lock().unwrap();
        let summary = conn
            .query_row(
                &format!("{ALBUM_SELECT} WHERE t.album = ?1 AND t.album_artist = ?2 GROUP BY t.album, t.album_artist"),
                params![album, artist],
                map_album,
            )
            .optional()?;
        let Some(summary) = summary else { return Ok(None) };

        let mut stmt = conn.prepare(&format!(
            "{TRACK_SELECT} WHERE t.album = ?1 AND t.album_artist = ?2
             ORDER BY COALESCE(track_no, 0), title COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map(params![album, artist], map_track)?;
        let tracks = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(Some(AlbumDetail { summary, tracks }))
    }

    pub fn get_track(&self, id: i64) -> rusqlite::Result<Option<Track>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(&format!("{TRACK_SELECT} WHERE t.id = ?1"), [id], map_track).optional()
    }

    pub fn track_stats(&self, id: i64) -> rusqlite::Result<TrackStats> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*), MAX(played_at), COALESCE(SUM(listened_ms), 0)
             FROM play_history WHERE track_id = ?1",
            [id],
            |r| {
                Ok(TrackStats {
                    play_count: r.get(0)?,
                    last_played_at: r.get(1)?,
                    total_listened_ms: r.get(2)?,
                })
            },
        )
    }

    /// Case-insensitive substring search; prefix matches rank first.
    pub fn search(&self, query: &str, limit: usize) -> rusqlite::Result<SearchResults> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchResults { tracks: vec![], artists: vec![], albums: vec![], playlists: vec![] });
        }
        let esc = like_escape(q);
        let contains = format!("%{esc}%");
        let prefix = format!("{esc}%");
        let limit = limit as i64;

        let (tracks, artists, albums) = {
            let conn = self.conn.lock().unwrap();

            let tracks = {
                let mut stmt = conn.prepare(&format!(
                    "{TRACK_SELECT}
                     WHERE t.title LIKE ?1 ESCAPE '\\' OR t.artist LIKE ?1 ESCAPE '\\' OR t.album LIKE ?1 ESCAPE '\\'
                     ORDER BY CASE WHEN t.title LIKE ?2 ESCAPE '\\' THEN 0
                                   WHEN t.artist LIKE ?2 ESCAPE '\\' THEN 1 ELSE 2 END,
                              t.title COLLATE NOCASE
                     LIMIT ?3"
                ))?;
                let rows = stmt.query_map(params![contains, prefix, limit], map_track)?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            let artists = {
                let mut stmt = conn.prepare(&format!(
                    "{ARTIST_SELECT} WHERE a.artist LIKE ?1 ESCAPE '\\' GROUP BY a.artist
                     ORDER BY CASE WHEN a.artist LIKE ?2 ESCAPE '\\' THEN 0 ELSE 1 END,
                              a.artist COLLATE NOCASE
                     LIMIT ?3"
                ))?;
                let rows = stmt.query_map(params![contains, prefix, limit], map_artist)?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            let albums = {
                let mut stmt = conn.prepare(&format!(
                    "{ALBUM_SELECT} WHERE t.album LIKE ?1 ESCAPE '\\' GROUP BY t.album, t.album_artist
                     ORDER BY CASE WHEN t.album LIKE ?2 ESCAPE '\\' THEN 0 ELSE 1 END,
                              t.album COLLATE NOCASE
                     LIMIT ?3"
                ))?;
                let rows = stmt.query_map(params![contains, prefix, limit], map_album)?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            (tracks, artists, albums)
        };

        // `search_playlists` takes the connection lock itself, so the lock above is released first.
        let playlists = self.search_playlists(&contains, &prefix, limit)?;
        Ok(SearchResults { tracks, artists, albums, playlists })
    }
}
