//! "Your Charts": most-played songs, artists and albums, computed from `play_history`.

use super::library::{map_album, map_artist, AlbumSummary, ArtistSummary, ALBUM_SELECT, ARTIST_SELECT};
use super::{map_track_at, Db, Track};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartTrack {
    pub track: Track,
    pub plays: i64,
    /// Listens across all time (certifications ignore the chart range).
    pub total_plays: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartArtist {
    pub artist: ArtistSummary,
    pub plays: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartAlbum {
    pub album: AlbumSummary,
    pub plays: i64,
    /// Track listens on the album across all time.
    pub total_plays: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningSummary {
    pub plays: i64,
    pub listened_ms: i64,
    pub distinct_tracks: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Charts {
    pub tracks: Vec<ChartTrack>,
    pub artists: Vec<ChartArtist>,
    pub albums: Vec<ChartAlbum>,
    pub summary: ListeningSummary,
}

impl Db {
    /// Charts for listens at or after `since` (epoch seconds; `None` = all time).
    pub fn charts(&self, since: Option<i64>, limit: usize) -> rusqlite::Result<Charts> {
        let conn = self.conn.lock().unwrap();
        let since = since.unwrap_or(0);
        let limit = limit as i64;

        let tracks = {
            // Track columns, then the range's listen count and the all-time count.
            let mut stmt = conn.prepare(concat!(
                "SELECT ",
                track_cols!(),
                ", COUNT(p.id), (SELECT COUNT(*) FROM play_history a WHERE a.track_id = t.id)
                 FROM tracks t JOIN play_history p ON p.track_id = t.id
                 WHERE p.played_at >= ?1
                 GROUP BY t.id
                 ORDER BY COUNT(p.id) DESC, SUM(p.listened_ms) DESC, MAX(p.played_at) DESC, t.id
                 LIMIT ?2"
            ))?;
            let rows = stmt.query_map(params![since, limit], |r| {
                let n = r.as_ref().column_count();
                Ok(ChartTrack { track: map_track_at(r, 0)?, plays: r.get(n - 2)?, total_plays: r.get(n - 1)? })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        // Each credited artist gets the listen (a duet counts for both).
        let artists = {
            let mut stmt = conn.prepare(&format!(
                "{ARTIST_SELECT}
                 JOIN play_history p ON p.track_id = t.id
                 WHERE p.played_at >= ?1
                 GROUP BY a.artist
                 ORDER BY COUNT(p.id) DESC, SUM(p.listened_ms) DESC, a.artist COLLATE NOCASE
                 LIMIT ?2"
            ))?;
            let rows = stmt.query_map(params![since, limit], map_artist)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let artists = {
            let mut counted = Vec::with_capacity(artists.len());
            let mut stmt = conn.prepare(
                "SELECT COUNT(*) FROM play_history p
                 WHERE p.played_at >= ?2
                   AND p.track_id IN (SELECT track_id FROM track_artists WHERE artist = ?1)",
            )?;
            for a in artists {
                let plays = stmt.query_row(params![a.name, since], |r| r.get(0))?;
                counted.push(ChartArtist { artist: a, plays });
            }
            counted
        };

        let albums = {
            let mut stmt = conn.prepare(&format!(
                "{ALBUM_SELECT}
                 JOIN play_history p ON p.track_id = t.id
                 WHERE p.played_at >= ?1
                 GROUP BY t.album, t.album_artist
                 ORDER BY COUNT(p.id) DESC, SUM(p.listened_ms) DESC, t.album COLLATE NOCASE
                 LIMIT ?2"
            ))?;
            let rows = stmt.query_map(params![since, limit], map_album)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let albums = {
            let mut counted = Vec::with_capacity(albums.len());
            let mut stmt = conn.prepare(
                "SELECT COUNT(CASE WHEN p.played_at >= ?3 THEN 1 END), COUNT(*)
                 FROM play_history p JOIN tracks x ON x.id = p.track_id
                 WHERE x.album = ?1 AND x.album_artist = ?2",
            )?;
            for a in albums {
                let (plays, total_plays) =
                    stmt.query_row(params![a.album, a.artist, since], |r| Ok((r.get(0)?, r.get(1)?)))?;
                counted.push(ChartAlbum { album: a, plays, total_plays });
            }
            counted
        };

        let summary = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(listened_ms), 0), COUNT(DISTINCT track_id)
             FROM play_history WHERE played_at >= ?1",
            [since],
            |r| {
                Ok(ListeningSummary { plays: r.get(0)?, listened_ms: r.get(1)?, distinct_tracks: r.get(2)? })
            },
        )?;

        Ok(Charts { tracks, artists, albums, summary })
    }

    /// Track listens on an album across all time.
    pub fn album_plays(&self, album: &str, artist: &str) -> rusqlite::Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM play_history p JOIN tracks x ON x.id = p.track_id
             WHERE x.album = ?1 AND x.album_artist = ?2",
            params![album, artist],
            |r| r.get(0),
        )
    }
}
