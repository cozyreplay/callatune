//! Playlists: user-curated, ordered track lists. A track may appear more than once,
//! so entries (rows of `playlist_tracks`) have their own ids.

use super::{map_track_at, Db, Track};
use crate::playlist_io::Candidate;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub track_count: i64,
    pub duration_ms: i64,
    /// Up to four distinct cover thumbnails for a mosaic.
    pub art_paths: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub entry_id: i64,
    /// Unix seconds when the track was added to the playlist.
    pub added_at: i64,
    pub track: Track,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub entries: Vec<PlaylistEntry>,
}

const PLAYLIST_SELECT: &str = "SELECT p.id, p.name,
        (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id),
        (SELECT COALESCE(SUM(t.duration_ms), 0) FROM playlist_tracks pt
           JOIN tracks t ON t.id = pt.track_id WHERE pt.playlist_id = p.id)
     FROM playlists p";

fn map_playlist_row(r: &Row) -> rusqlite::Result<Playlist> {
    Ok(Playlist {
        id: r.get(0)?,
        name: r.get(1)?,
        track_count: r.get(2)?,
        duration_ms: r.get(3)?,
        art_paths: Vec::new(),
    })
}

fn fill_art(conn: &Connection, playlist: &mut Playlist) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(
        "SELECT t.art_path FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
         WHERE pt.playlist_id = ?1 AND t.art_path IS NOT NULL
         GROUP BY t.art_path ORDER BY MIN(pt.position) LIMIT 4",
    )?;
    let rows = stmt.query_map([playlist.id], |r| r.get::<_, String>(0))?;
    playlist.art_paths = rows.collect::<Result<_, _>>()?;
    Ok(())
}

fn load_playlist(conn: &Connection, id: i64) -> rusqlite::Result<Option<Playlist>> {
    let found = conn
        .query_row(&format!("{PLAYLIST_SELECT} WHERE p.id = ?1"), [id], map_playlist_row)
        .optional()?;
    match found {
        Some(mut p) => {
            fill_art(conn, &mut p)?;
            Ok(Some(p))
        }
        None => Ok(None),
    }
}

impl Db {
    pub fn create_playlist(&self, name: &str) -> rusqlite::Result<Playlist> {
        let name = name.trim();
        let name = if name.is_empty() { "New playlist" } else { name };
        let conn = self.conn.lock().unwrap();
        conn.execute("INSERT INTO playlists (name) VALUES (?1)", [name])?;
        let id = conn.last_insert_rowid();
        Ok(load_playlist(&conn, id)?.expect("playlist just inserted"))
    }

    /// Returns false if the playlist doesn't exist. Blank names are ignored.
    pub fn rename_playlist(&self, id: i64, name: &str) -> rusqlite::Result<bool> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(false);
        }
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE playlists SET name = ?2, updated_at = strftime('%s','now') WHERE id = ?1",
            params![id, name],
        )?;
        Ok(n > 0)
    }

    pub fn delete_playlist(&self, id: i64) -> rusqlite::Result<bool> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        let n = tx.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(n > 0)
    }

    pub fn list_playlists(&self) -> rusqlite::Result<Vec<Playlist>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!("{PLAYLIST_SELECT} ORDER BY p.updated_at DESC, p.id DESC"))?;
        let mut out = stmt.query_map([], map_playlist_row)?.collect::<Result<Vec<_>, _>>()?;
        for p in &mut out {
            fill_art(&conn, p)?;
        }
        Ok(out)
    }

    pub(super) fn search_playlists(&self, contains: &str, prefix: &str, limit: i64) -> rusqlite::Result<Vec<Playlist>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "{PLAYLIST_SELECT} WHERE p.name LIKE ?1 ESCAPE '\\'
             ORDER BY CASE WHEN p.name LIKE ?2 ESCAPE '\\' THEN 0 ELSE 1 END, p.name COLLATE NOCASE
             LIMIT ?3"
        ))?;
        let mut out = stmt.query_map(params![contains, prefix, limit], map_playlist_row)?.collect::<Result<Vec<_>, _>>()?;
        for p in &mut out {
            fill_art(&conn, p)?;
        }
        Ok(out)
    }

    pub fn playlist_detail(&self, id: i64) -> rusqlite::Result<Option<PlaylistDetail>> {
        let conn = self.conn.lock().unwrap();
        let Some(playlist) = load_playlist(&conn, id)? else { return Ok(None) };
        let mut stmt = conn.prepare(concat!(
            "SELECT pt.id, pt.added_at, ",
            track_cols!(),
            " FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1
             ORDER BY pt.position, pt.id"
        ))?;
        let rows = stmt.query_map([id], |r| {
            // Column 0 is the entry id; the track columns follow.
            Ok(PlaylistEntry { entry_id: r.get(0)?, added_at: r.get(1)?, track: map_track_at(r, 2)? })
        })?;
        let entries = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(Some(PlaylistDetail { playlist, entries }))
    }

    /// Append tracks (unknown ids are skipped; duplicates allowed). Returns the number added.
    pub fn add_to_playlist(&self, id: i64, track_ids: &[i64]) -> rusqlite::Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)", [id], |r| r.get(0))?;
        if !exists {
            return Ok(0);
        }
        let mut next: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        let mut added = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM tracks WHERE id = ?2)",
            )?;
            for tid in track_ids {
                let n = stmt.execute(params![id, tid, next])?;
                if n > 0 {
                    next += 1;
                    added += n;
                }
            }
        }
        tx.execute("UPDATE playlists SET updated_at = strftime('%s','now') WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(added)
    }

    pub fn remove_from_playlist(&self, id: i64, entry_id: i64) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "DELETE FROM playlist_tracks WHERE id = ?1 AND playlist_id = ?2",
            params![entry_id, id],
        )?;
        if n > 0 {
            conn.execute("UPDATE playlists SET updated_at = strftime('%s','now') WHERE id = ?1", [id])?;
        }
        Ok(n > 0)
    }

    /// Rewrite positions to match `ordered_entry_ids` (entries not listed keep their relative order after).
    pub fn reorder_playlist(&self, id: i64, ordered_entry_ids: &[i64]) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        for (i, entry_id) in ordered_entry_ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE id = ?2 AND playlist_id = ?3",
                params![i as i64, entry_id, id],
            )?;
        }
        tx.execute("UPDATE playlists SET updated_at = strftime('%s','now') WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }
}

impl Db {
    /// Every track as a matching candidate, for resolving imported playlist entries.
    pub fn import_candidates(&self) -> rusqlite::Result<Vec<Candidate>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, path, title, artist FROM tracks")?;
        let rows = stmt.query_map([], |r| {
            Ok(Candidate { id: r.get(0)?, path: r.get(1)?, title: r.get(2)?, artist: r.get(3)? })
        })?;
        rows.collect()
    }

    /// Create a playlist holding `track_ids` in order (duplicates kept).
    pub fn create_playlist_with(&self, name: &str, track_ids: &[i64]) -> rusqlite::Result<Playlist> {
        let p = self.create_playlist(name)?;
        self.add_to_playlist(p.id, track_ids)?;
        let conn = self.conn.lock().unwrap();
        Ok(load_playlist(&conn, p.id)?.unwrap_or(p))
    }
}
