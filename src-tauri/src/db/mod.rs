/// Column list for a `Track`, read by `map_track_at`. Expects the tracks table aliased as `t`.
/// The last column is every artist of the track in order (unit-separator joined).
macro_rules! track_cols {
    () => {
        "t.id, t.path, t.title, t.artist, t.album, t.duration_ms, t.track_no, t.year, t.art_path,
         COALESCE(t.album_artist, t.artist),
         (SELECT group_concat(artist, char(31)) FROM
             (SELECT artist FROM track_artists WHERE track_id = t.id ORDER BY position))"
    };
}

mod artist_images;
mod artists;
mod charts;
mod deezer;
mod fileinfo;
mod library;
mod lyrics;
mod playlists;
mod settings;
mod stats;

pub use artist_images::ImageKind;
pub use charts::Charts;
pub use fileinfo::{AudioInfo, FileInfo};
pub use library::{AlbumDetail, AlbumSummary, ArtistDetail, ArtistSummary, SearchResults, TrackStats};
pub use playlists::{Playlist, PlaylistDetail};
pub use stats::ListeningStats;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

/// True only if the file at `path` certainly no longer exists. Errors such as "permission denied"
/// don't count. Neither does a file whose closest remaining folder (up to `root`) is empty, which
/// is what an unmounted drive's mount point looks like.
fn is_confirmed_gone(path: &Path, root: &Path) -> bool {
    let is_missing = |p: &Path| {
        matches!(p.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    };
    if !is_missing(path) {
        return false;
    }
    let Some(dir) = path.ancestors().skip(1).find(|a| !is_missing(a)) else {
        return false;
    };
    dir.starts_with(root) && std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

#[derive(Debug, Clone)]
pub struct NewTrack {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub track_no: Option<u32>,
    pub year: Option<u32>,
    pub art_path: Option<String>,
    pub audio: AudioInfo,
    /// Raw album-artist tag, if the file has one.
    pub album_artist_tag: Option<String>,
    /// First genre in the file's metadata, if any.
    pub genre: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub track_no: Option<i64>,
    pub year: Option<i64>,
    pub art_path: Option<String>,
    /// Artist that owns the album this track belongs to (album identity is `(album, album_artist)`).
    pub album_artist: String,
    /// Every artist on the track, primary first (the artist tag split on the user's separators,
    /// plus names credited in the title). `artist` is the raw tag text.
    pub artists: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub track_count: i64,
    /// Epoch seconds of the last scan, if any.
    pub last_scanned_at: Option<i64>,
}

/// Path prefix matching everything *inside* `folder` (trailing separator included, so
/// "/music/a" doesn't also match "/music/ab/x").
fn folder_prefix(folder: &str) -> String {
    let trimmed = folder.trim_end_matches(['/', '\\']);
    format!("{trimmed}{}", std::path::MAIN_SEPARATOR)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub tracks: i64,
    pub artists: i64,
    pub albums: i64,
}

pub struct Db {
    conn: Mutex<Connection>,
}

const TRACK_SELECT: &str = concat!("SELECT ", track_cols!(), " FROM tracks t");

fn map_track(r: &Row) -> rusqlite::Result<Track> {
    map_track_at(r, 0)
}

/// Maps the `track_cols!` columns starting at column `off`.
fn map_track_at(r: &Row, off: usize) -> rusqlite::Result<Track> {
    let artist: String = r.get(off + 3)?;
    let joined: Option<String> = r.get(off + 10)?;
    let artists = match joined {
        Some(j) if !j.is_empty() => j.split('\u{1f}').map(str::to_string).collect(),
        _ => vec![artist.clone()],
    };
    Ok(Track {
        id: r.get(off)?,
        path: r.get(off + 1)?,
        title: r.get(off + 2)?,
        artist,
        album: r.get(off + 4)?,
        duration_ms: r.get(off + 5)?,
        track_no: r.get(off + 6)?,
        year: r.get(off + 7)?,
        art_path: r.get(off + 8)?,
        album_artist: r.get(off + 9)?,
        artists,
    })
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS tracks (
                 id          INTEGER PRIMARY KEY AUTOINCREMENT,
                 path        TEXT NOT NULL UNIQUE,
                 title       TEXT NOT NULL,
                 artist      TEXT NOT NULL,
                 album       TEXT NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 track_no    INTEGER,
                 year        INTEGER,
                 added_at    INTEGER NOT NULL DEFAULT (strftime('%s','now'))
             );
             CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
             CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);",
        )?;
        Self::migrate(&conn)?;
        // Cheap, and keeps artist data in step with the current separator settings.
        artists::rebuild_track_artists(&mut conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    /// Versioned migrations driven by `PRAGMA user_version`.
    fn migrate(conn: &Connection) -> rusqlite::Result<()> {
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            // v1: cached album art thumbnail path.
            conn.execute_batch(
                "ALTER TABLE tracks ADD COLUMN art_path TEXT;
                 PRAGMA user_version = 1;",
            )?;
        }
        if version < 2 {
            // v2: one row per counted listen; powers the charts later.
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS play_history (
                     id          INTEGER PRIMARY KEY AUTOINCREMENT,
                     track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                     played_at   INTEGER NOT NULL,
                     listened_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS idx_play_history_track ON play_history(track_id);
                 CREATE INDEX IF NOT EXISTS idx_play_history_time ON play_history(played_at);
                 PRAGMA user_version = 2;",
            )?;
        }
        if version < 3 {
            // v3: music folders the user has added.
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS folders (
                     id              INTEGER PRIMARY KEY AUTOINCREMENT,
                     path            TEXT NOT NULL UNIQUE,
                     added_at        INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                     last_scanned_at INTEGER
                 );
                 PRAGMA user_version = 3;",
            )?;
        }
        if version < 4 {
            // v4: playlists. Foreign keys aren't enforced on this connection, so deletes of
            // tracks/playlists clean `playlist_tracks` explicitly (see remove_folder, prune_missing).
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS playlists (
                     id         INTEGER PRIMARY KEY AUTOINCREMENT,
                     name       TEXT NOT NULL,
                     created_at INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                     updated_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
                 );
                 CREATE TABLE IF NOT EXISTS playlist_tracks (
                     id          INTEGER PRIMARY KEY AUTOINCREMENT,
                     playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                     track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                     position    INTEGER NOT NULL,
                     added_at    INTEGER NOT NULL DEFAULT (strftime('%s','now'))
                 );
                 CREATE INDEX IF NOT EXISTS idx_playlist_tracks_order ON playlist_tracks(playlist_id, position);
                 CREATE INDEX IF NOT EXISTS idx_playlist_tracks_track ON playlist_tracks(track_id);
                 CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);
                 PRAGMA user_version = 4;",
            )?;
        }
        if version < 5 {
            // v5: key/value app settings.
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                     key   TEXT PRIMARY KEY,
                     value TEXT NOT NULL
                 );
                 PRAGMA user_version = 5;",
            )?;
        }
        if version < 6 {
            // v6: technical file details, populated by the scanner (older rows stay NULL until rescanned).
            conn.execute_batch(
                "ALTER TABLE tracks ADD COLUMN codec TEXT;
                 ALTER TABLE tracks ADD COLUMN bit_depth INTEGER;
                 ALTER TABLE tracks ADD COLUMN sample_rate INTEGER;
                 ALTER TABLE tracks ADD COLUMN bitrate INTEGER;
                 ALTER TABLE tracks ADD COLUMN channels INTEGER;
                 ALTER TABLE tracks ADD COLUMN file_size INTEGER;
                 PRAGMA user_version = 6;",
            )?;
        }
        if version < 7 {
            // v7: multi-artist tracks. `track_artists` and `tracks.album_artist` are derived data,
            // rebuilt by `artists::rebuild_track_artists` (see Db::open and upsert_tracks).
            conn.execute_batch(
                "ALTER TABLE tracks ADD COLUMN album_artist_tag TEXT;
                 ALTER TABLE tracks ADD COLUMN album_artist TEXT;
                 CREATE TABLE IF NOT EXISTS track_artists (
                     track_id INTEGER NOT NULL,
                     artist   TEXT NOT NULL,
                     position INTEGER NOT NULL,
                     PRIMARY KEY (track_id, artist)
                 );
                 CREATE INDEX IF NOT EXISTS idx_track_artists_artist ON track_artists(artist);
                 CREATE INDEX IF NOT EXISTS idx_tracks_album_artist ON tracks(album_artist);
                 PRAGMA user_version = 7;",
            )?;
        }
        if version < 8 {
            // v8: user-uploaded artist pictures (override the album-art default).
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS artist_images (
                     artist TEXT PRIMARY KEY,
                     path   TEXT NOT NULL
                 );
                 PRAGMA user_version = 8;",
            )?;
        }
        if version < 9 {
            // v9: separate user-uploaded banner pictures.
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS artist_banners (
                     artist TEXT PRIMARY KEY,
                     path   TEXT NOT NULL
                 );
                 PRAGMA user_version = 9;",
            )?;
        }
        if version < 10 {
            // v10: cache of Deezer artist pictures. A NULL path records "Deezer has none".
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS artist_deezer (
                     artist     TEXT PRIMARY KEY,
                     path       TEXT,
                     fetched_at INTEGER NOT NULL
                 );
                 PRAGMA user_version = 10;",
            )?;
        }
        if version < 11 {
            // v11: optional cache of LRCLIB lyrics. `found = 0` records "LRCLIB has none".
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS lyrics_cache (
                     key          TEXT PRIMARY KEY,
                     found        INTEGER NOT NULL,
                     instrumental INTEGER NOT NULL,
                     plain        TEXT,
                     synced       TEXT,
                     fetched_at   INTEGER NOT NULL
                 );
                 PRAGMA user_version = 11;",
            )?;
        }
        if version < 12 {
            // v12: genre from file metadata (older rows stay NULL until rescanned).
            conn.execute_batch(
                "ALTER TABLE tracks ADD COLUMN genre TEXT;
                 PRAGMA user_version = 12;",
            )?;
        }
        Ok(())
    }

    /// Register a folder (idempotent) and stamp it as just scanned. Returns the stored path.
    pub fn record_folder_scan(&self, path: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO folders (path, last_scanned_at) VALUES (?1, strftime('%s','now'))
             ON CONFLICT(path) DO UPDATE SET last_scanned_at = excluded.last_scanned_at",
            [path],
        )?;
        Ok(())
    }

    pub fn list_folders(&self) -> rusqlite::Result<Vec<Folder>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, path, last_scanned_at FROM folders ORDER BY path COLLATE NOCASE")?;
        let rows: Vec<(i64, String, Option<i64>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        let mut count = conn.prepare("SELECT COUNT(*) FROM tracks WHERE substr(path, 1, length(?1)) = ?1")?;
        rows.into_iter()
            .map(|(id, path, last_scanned_at)| {
                let track_count = count.query_row([folder_prefix(&path)], |r| r.get(0))?;
                Ok(Folder { id, path, track_count, last_scanned_at })
            })
            .collect()
    }

    pub fn folder_path(&self, id: i64) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row("SELECT path FROM folders WHERE id = ?1", [id], |r| r.get(0))
            .optional()
    }

    /// Remove a folder and every track under it (plus those tracks' play history).
    /// Returns the number of tracks removed.
    pub fn remove_folder(&self, id: i64) -> rusqlite::Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let path: Option<String> = tx
            .query_row("SELECT path FROM folders WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(path) = path else { return Ok(0) };
        let prefix = folder_prefix(&path);
        let under = "substr(path, 1, length(?1)) = ?1";
        tx.execute(
            &format!("DELETE FROM play_history WHERE track_id IN (SELECT id FROM tracks WHERE {under})"),
            [&prefix],
        )?;
        tx.execute(
            &format!("DELETE FROM playlist_tracks WHERE track_id IN (SELECT id FROM tracks WHERE {under})"),
            [&prefix],
        )?;
        let removed = tx.execute(&format!("DELETE FROM tracks WHERE {under}"), [&prefix])?;
        tx.execute("DELETE FROM track_artists WHERE track_id NOT IN (SELECT id FROM tracks)", [])?;
        tx.execute("DELETE FROM folders WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(removed)
    }

    /// Delete tracks under `folder` whose files are confirmed gone. `seen` holds the paths the
    /// latest scan read. Anything doubtful is kept, since removing a track also removes its play
    /// history and playlist entries. Returns `(removed, kept)`, where `kept` counts the tracks
    /// that were not seen but were not removed either.
    pub fn prune_missing(&self, folder: &str, seen: &HashSet<&str>) -> rusqlite::Result<(usize, usize)> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let prefix = folder_prefix(folder);
        let unseen: Vec<(i64, String)> = {
            let mut stmt = tx.prepare("SELECT id, path FROM tracks WHERE substr(path, 1, length(?1)) = ?1")?;
            let rows = stmt.query_map([&prefix], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            rows.filter(|row| !matches!(row, Ok((_, path)) if seen.contains(path.as_str())))
                .collect::<Result<_, _>>()?
        };
        let mut removed = 0;
        // A scan that read nothing at all is more likely a drive that isn't mounted.
        if !seen.is_empty() {
            for (id, path) in &unseen {
                if !is_confirmed_gone(Path::new(path), Path::new(folder)) {
                    continue;
                }
                tx.execute("DELETE FROM play_history WHERE track_id = ?1", [id])?;
                tx.execute("DELETE FROM playlist_tracks WHERE track_id = ?1", [id])?;
                tx.execute("DELETE FROM tracks WHERE id = ?1", [id])?;
                tx.execute("DELETE FROM track_artists WHERE track_id = ?1", [id])?;
                removed += 1;
            }
        }
        tx.commit()?;
        Ok((removed, unseen.len() - removed))
    }

    /// Developer mode: adds `count` full listens of a track to the history. Returns how many were added.
    pub fn inflate_plays(&self, track_id: i64, count: u32, played_at: i64) -> rusqlite::Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut added = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO play_history (track_id, played_at, listened_ms)
                 SELECT id, ?2, duration_ms FROM tracks WHERE id = ?1",
            )?;
            for _ in 0..count {
                added += stmt.execute(params![track_id, played_at])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    /// Record a completed (or sufficiently long) listen. `played_at` is epoch seconds.
    pub fn log_play(&self, track_id: i64, played_at: i64, listened_ms: i64) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        // Only for tracks that still exist, so a listen that ends after the library was
        // cleared (or the track was removed) can't leave an orphan history row.
        conn.execute(
            "INSERT INTO play_history (track_id, played_at, listened_ms)
             SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM tracks WHERE id = ?1)",
            params![track_id, played_at, listened_ms],
        )?;
        Ok(())
    }

    /// Wipe the whole library: tracks, folders, play history, and every playlist's entries.
    /// Playlists themselves are kept (now empty). Returns the number of tracks removed.
    pub fn clear_library(&self) -> rusqlite::Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM play_history", [])?;
        tx.execute("DELETE FROM playlist_tracks", [])?;
        let removed = tx.execute("DELETE FROM tracks", [])?;
        tx.execute("DELETE FROM track_artists", [])?;
        tx.execute("DELETE FROM folders", [])?;
        tx.execute("DELETE FROM artist_deezer", [])?;
        tx.execute("DELETE FROM lyrics_cache", [])?;
        tx.execute("UPDATE playlists SET updated_at = strftime('%s','now')", [])?;
        tx.commit()?;
        Ok(removed)
    }

    /// Fetch tracks for the given ids, preserving the order of `ids` and skipping unknown ids.
    pub fn tracks_by_ids(&self, ids: &[i64]) -> rusqlite::Result<Vec<Track>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!("{TRACK_SELECT} WHERE id = ?1"))?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(t) = stmt.query_row([id], map_track).optional()? {
                out.push(t);
            }
        }
        Ok(out)
    }

    /// Insert or update scanned tracks in a single transaction. Returns the number written.
    pub fn upsert_tracks(&self, tracks: &[NewTrack]) -> rusqlite::Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO tracks (path, title, artist, album, duration_ms, track_no, year, art_path,
                                     codec, bit_depth, sample_rate, bitrate, channels, file_size,
                                     album_artist_tag, genre)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
                 ON CONFLICT(path) DO UPDATE SET
                     title = excluded.title, artist = excluded.artist, album = excluded.album,
                     duration_ms = excluded.duration_ms, track_no = excluded.track_no,
                     year = excluded.year,
                     art_path = COALESCE(excluded.art_path, tracks.art_path),
                     codec = excluded.codec, bit_depth = excluded.bit_depth,
                     sample_rate = excluded.sample_rate, bitrate = excluded.bitrate,
                     channels = excluded.channels, file_size = excluded.file_size,
                     album_artist_tag = excluded.album_artist_tag, genre = excluded.genre",
            )?;
            for t in tracks {
                stmt.execute(params![
                    t.path,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms as i64,
                    t.track_no,
                    t.year,
                    t.art_path,
                    t.audio.codec,
                    t.audio.bit_depth,
                    t.audio.sample_rate,
                    t.audio.bitrate,
                    t.audio.channels,
                    t.audio.file_size.map(|s| s as i64),
                    t.album_artist_tag,
                    t.genre
                ])?;
            }
        }
        tx.commit()?;
        artists::rebuild_track_artists(&mut conn)?;
        Ok(tracks.len())
    }

    pub fn list_tracks(&self) -> rusqlite::Result<Vec<Track>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "{TRACK_SELECT} ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE,
                      COALESCE(track_no, 0), title COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([], map_track)?;
        rows.collect()
    }

    pub fn stats(&self) -> rusqlite::Result<LibraryStats> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*), (SELECT COUNT(DISTINCT artist) FROM track_artists),
                    COUNT(DISTINCT COALESCE(album_artist, artist) || '|' || album) FROM tracks",
            [],
            |r| {
                Ok(LibraryStats {
                    tracks: r.get(0)?,
                    artists: r.get(1)?,
                    albums: r.get(2)?,
                })
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> (Db, std::path::PathBuf) {
        let p = std::env::temp_dir().join(format!("callatune_test_{name}_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&p);
        (Db::open(&p).unwrap(), p)
    }

    fn new_track(path: String) -> NewTrack {
        NewTrack {
            path,
            title: "t".into(),
            artist: "a".into(),
            album: "b".into(),
            duration_ms: 1000,
            track_no: None,
            year: None,
            art_path: None,
            audio: AudioInfo::default(),
            album_artist_tag: None,
            genre: None,
        }
    }

    fn p(folder: &str, file: &str) -> String {
        format!("{folder}{}{file}", std::path::MAIN_SEPARATOR)
    }

    #[test]
    fn remove_folder_only_touches_its_own_tracks() {
        let (db, file) = temp_db("remove");
        // "/m/a" must not swallow the sibling "/m/ab".
        let (a, ab) = ("/m/a", "/m/ab");
        db.upsert_tracks(&[new_track(p(a, "1.mp3")), new_track(p(a, "2.mp3")), new_track(p(ab, "3.mp3"))])
            .unwrap();
        db.record_folder_scan(a).unwrap();
        db.record_folder_scan(ab).unwrap();

        let folders = db.list_folders().unwrap();
        assert_eq!(folders.iter().map(|f| f.track_count).collect::<Vec<_>>(), vec![2, 1]);

        let id = folders[0].id;
        assert_eq!(db.remove_folder(id).unwrap(), 2);
        assert_eq!(db.list_tracks().unwrap().len(), 1);
        assert_eq!(db.list_folders().unwrap().len(), 1);
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn prune_missing_removes_only_confirmed_gone_tracks() {
        let (db, file) = temp_db("prune");
        let root = std::env::temp_dir().join(format!("callatune-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // "mount" stands in for the empty mount point of an unmounted drive.
        std::fs::create_dir_all(root.join("mount")).unwrap();
        std::fs::write(root.join("keep.mp3"), b"x").unwrap();
        std::fs::write(root.join("unreadable.mp3"), b"x").unwrap();
        let folder = root.to_str().unwrap();
        let keep = p(folder, "keep.mp3");
        db.upsert_tracks(&[
            new_track(keep.clone()),
            new_track(p(folder, "unreadable.mp3")),
            new_track(p(folder, "gone.mp3")),
            new_track(p(folder, "deleted-album/1.mp3")),
            new_track(p(folder, "mount/1.mp3")),
            new_track(p(folder, "mount/album/2.mp3")),
            new_track(p("/m/other", "x.mp3")),
        ])
        .unwrap();

        // Nothing read at all: remove nothing.
        assert_eq!(db.prune_missing(folder, &HashSet::new()).unwrap(), (0, 6));

        let seen: HashSet<&str> = [keep.as_str()].into_iter().collect();
        assert_eq!(db.prune_missing(folder, &seen).unwrap(), (2, 3));
        assert_eq!(db.list_tracks().unwrap().len(), 5);
        drop(db);
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_dir_all(root);
    }

    fn track(path: &str, title: &str, artist: &str, album: &str, no: u32) -> NewTrack {
        NewTrack {
            path: path.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_ms: 1000,
            track_no: Some(no),
            year: Some(2020),
            art_path: None,
            audio: AudioInfo::default(),
            album_artist_tag: None,
            genre: None,
        }
    }

    #[test]
    fn multi_artist_tracks_credit_every_artist_and_follow_settings() {
        let (db, file) = temp_db("multi");
        db.upsert_tracks(&[
            track("/m/1", "Duet", "Foo; Bar", "Alpha", 1),
            track("/m/2", "Solo (feat. Baz)", "Foo", "Alpha", 2),
            track("/m/3", "Other (with Qux)", "Foo", "Alpha", 3),
        ])
        .unwrap();

        // Defaults: ";" splits and ft./feat. is read from titles, but "with" is not.
        let names: Vec<String> = db.list_artists().unwrap().into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Bar", "Baz", "Foo"]);
        let tracks = db.list_tracks().unwrap();
        let duet = tracks.iter().find(|t| t.title == "Duet").unwrap();
        assert_eq!(duet.artists, ["Foo", "Bar"]);
        assert_eq!(duet.artist, "Foo; Bar");
        // Featured artists don't fragment the album: all three tracks share one album artist.
        assert_eq!(db.list_albums().unwrap().len(), 1);
        assert_eq!(db.artist_detail("Baz").unwrap().unwrap().all_tracks.len(), 1);
        assert_eq!(db.artist_detail("Foo").unwrap().unwrap().all_tracks.len(), 3);
        assert_eq!(db.stats().unwrap().artists, 3);

        // Adding a title tag re-splits without a rescan; an emptied separator list stops splitting.
        assert!(db.set_setting("titleFeatTags", r#"["ft.","feat.","with"]"#).unwrap());
        assert!(db.artist_detail("Qux").unwrap().is_some());
        assert!(db.set_setting("artistSeparators", "[]").unwrap());
        assert!(db.artist_detail("Bar").unwrap().is_none());
        assert!(db.artist_detail("Foo; Bar").unwrap().is_some());
        assert!(!db.set_setting("artistLayout", "banner").unwrap());

        // Removing tracks removes their artist rows.
        db.record_folder_scan("/m").unwrap();
        db.clear_library().unwrap();
        assert!(db.list_artists().unwrap().is_empty());
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn charts_rank_by_plays_filter_by_range_and_credit_every_artist() {
        let (db, file) = temp_db("charts");
        db.upsert_tracks(&[
            track("/m/1", "Duet", "Foo; Bar", "Alpha", 1),
            track("/m/2", "Solo", "Foo", "Alpha", 2),
            track("/m/3", "Other", "Qux", "Beta", 1),
        ])
        .unwrap();
        let id = |title: &str| db.list_tracks().unwrap().into_iter().find(|t| t.title == title).unwrap().id;
        let (duet, solo, other) = (id("Duet"), id("Solo"), id("Other"));
        assert_eq!(db.charts(None, 10).unwrap().summary.plays, 0);

        db.log_play(duet, 1000, 5000).unwrap();
        db.log_play(duet, 2000, 5000).unwrap();
        db.log_play(solo, 3000, 5000).unwrap();
        db.log_play(other, 100, 5000).unwrap();

        let all = db.charts(None, 10).unwrap();
        let titles: Vec<_> = all.tracks.iter().map(|t| (t.track.title.as_str(), t.plays)).collect();
        assert_eq!(titles, [("Duet", 2), ("Solo", 1), ("Other", 1)]);
        // Duet counts for both credited artists.
        let artists: Vec<_> = all.artists.iter().map(|a| (a.artist.name.as_str(), a.plays)).collect();
        assert_eq!(artists, [("Foo", 3), ("Bar", 2), ("Qux", 1)]);
        let albums: Vec<_> = all.albums.iter().map(|a| (a.album.album.as_str(), a.plays)).collect();
        assert_eq!(albums, [("Alpha", 3), ("Beta", 1)]);
        assert_eq!((all.summary.plays, all.summary.distinct_tracks, all.summary.listened_ms), (4, 3, 20000));

        // `since` drops older listens; `limit` truncates.
        let recent = db.charts(Some(500), 1).unwrap();
        assert_eq!((recent.summary.plays, recent.tracks.len()), (3, 1));
        assert!(recent.artists.iter().all(|a| a.artist.name != "Qux"));

        db.clear_library().unwrap();
        assert!(db.charts(None, 10).unwrap().tracks.is_empty());
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn listening_stats_recap_a_week_against_the_one_before() {
        let (db, file) = temp_db("stats");
        db.upsert_tracks(&[
            track("/m/1", "Old", "Foo", "Alpha", 1),
            track("/m/2", "Fresh", "Bar", "Beta", 1),
        ])
        .unwrap();
        let id = |title: &str| db.list_tracks().unwrap().into_iter().find(|t| t.title == title).unwrap().id;
        let (old, fresh) = (id("Old"), id("Fresh"));
        // Noon UTC keeps neighbouring plays on one local day in any timezone.
        const DAY: i64 = 86_400;
        let noon = |d: i64| 20_000 * DAY + d * DAY + DAY / 2;
        let bounds: Vec<i64> = (0..=7).map(|d| noon(d) - DAY / 2).collect();
        let prev_start = bounds[0] - 7 * DAY;
        let empty = db.listening_stats(&bounds, prev_start, noon(6)).unwrap();
        assert!(!empty.has_history && empty.top_tracks.is_empty() && empty.on_repeat.is_none());

        db.log_play(old, noon(-3), 1000).unwrap();
        db.log_play(old, noon(5), 1000).unwrap();
        db.log_play(fresh, noon(6), 4000).unwrap();
        db.log_play(fresh, noon(6) + 60, 4000).unwrap();

        let s = db.listening_stats(&bounds, prev_start, noon(6) + 120).unwrap();
        assert_eq!((s.totals.plays, s.totals.listened_ms, s.totals.distinct_artists), (3, 9000, 2));
        assert_eq!((s.previous.plays, s.previous.listened_ms), (1, 1000));
        assert_eq!(s.days, [0, 0, 0, 0, 0, 1000, 8000]);
        assert_eq!(s.hours.iter().sum::<i64>(), 9000);
        let tracks: Vec<_> = s.top_tracks.iter().map(|t| (t.track.id, t.plays, t.prev_rank)).collect();
        assert_eq!(tracks, [(fresh, 2, None), (old, 1, Some(1))]);
        assert_eq!(s.top_artists[0].artist.name, "Bar");
        assert_eq!(s.new_artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Bar"]);
        assert_eq!((s.new_artist_count, s.new_track_count), (1, 1));
        let repeat = s.on_repeat.unwrap();
        assert_eq!((repeat.track.id, repeat.plays), (fresh, 2));
        assert_eq!(s.streak_days, 2);
        // A quiet day so far doesn't end the streak; a whole missed day does.
        let later = |now| db.listening_stats(&bounds, prev_start, now).unwrap().streak_days;
        assert_eq!((later(noon(7)), later(noon(8))), (2, 0));
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn custom_artist_image_overrides_album_art_and_survives_clear_library() {
        let (db, file) = temp_db("artist_img");
        let mut t = track("/m/1", "One", "Foo", "Alpha", 1);
        t.art_path = Some("/cache/album.jpg".into());
        db.upsert_tracks(&[t]).unwrap();

        let foo = || db.artist_detail("Foo").unwrap().unwrap().summary;
        assert_eq!(foo().art_path.as_deref(), Some("/cache/album.jpg"));
        assert!(!foo().has_custom_image);

        assert_eq!(db.set_artist_image("Foo", "/img/a.jpg", ImageKind::Avatar).unwrap(), None);
        assert_eq!(foo().art_path.as_deref(), Some("/img/a.jpg"));
        assert!(foo().has_custom_image);
        assert_eq!(db.list_artists().unwrap()[0].art_path.as_deref(), Some("/img/a.jpg"));

        // Replacing returns the old file as deletable; clearing returns the current one.
        assert_eq!(foo().banner_path.as_deref(), Some("/img/a.jpg"), "banner falls back to the avatar");
        assert_eq!(db.set_artist_image("Foo", "/img/wide.jpg", ImageKind::Banner).unwrap(), None);
        assert_eq!(foo().banner_path.as_deref(), Some("/img/wide.jpg"));
        assert_eq!(foo().art_path.as_deref(), Some("/img/a.jpg"));
        assert!(foo().has_custom_banner);
        assert_eq!(db.clear_artist_image("Foo", ImageKind::Banner).unwrap().as_deref(), Some("/img/wide.jpg"));
        assert!(!foo().has_custom_banner);

        assert_eq!(
            db.set_artist_image("Foo", "/img/b.jpg", ImageKind::Avatar).unwrap().as_deref(),
            Some("/img/a.jpg")
        );
        db.clear_library().unwrap();
        db.upsert_tracks(&[track("/m/1", "One", "Foo", "Alpha", 1)]).unwrap();
        assert!(foo().has_custom_image, "uploaded pictures are kept when the library is cleared");
        assert_eq!(db.clear_artist_image("Foo", ImageKind::Avatar).unwrap().as_deref(), Some("/img/b.jpg"));
        assert!(!foo().has_custom_image);
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn deezer_avatar_is_opt_in_fetched_in_circle_layout_and_yields_to_uploads() {
        let (db, file) = temp_db("deezer");
        let mut t = track("/m/1", "One", "Foo", "Alpha", 1);
        t.art_path = Some("/cache/album.jpg".into());
        db.upsert_tracks(&[t]).unwrap();
        let art = || db.artist_detail("Foo").unwrap().unwrap().summary.art_path.unwrap();
        let wants = |now| db.wants_deezer_avatar("Foo", now).unwrap();

        assert!(!wants(0), "off by default");
        db.set_setting("deezerAvatars", "true").unwrap();
        assert!(wants(0));
        assert!(!db.wants_deezer_avatar("Nobody", 0).unwrap());
        db.set_setting("artistLayout", "banner").unwrap();
        assert!(!wants(0), "banner layout never fetches");
        db.set_setting("artistLayout", "circle").unwrap();

        // "No picture" is remembered, then retried once it is old.
        db.save_deezer_avatar("Foo", None, 1000).unwrap();
        assert!(!wants(1001));
        assert!(wants(1000 + 31 * 86_400));

        db.save_deezer_avatar("Foo", Some("/deezer/a.jpg"), 1000).unwrap();
        assert!(!wants(1000 + 365 * 86_400));
        assert_eq!(art(), "/deezer/a.jpg");
        let banner = || db.artist_detail("Foo").unwrap().unwrap().summary.banner_path.unwrap();
        db.set_setting("artistLayout", "banner").unwrap();
        assert_eq!((art().as_str(), banner().as_str()), ("/deezer/a.jpg", "/deezer/a.jpg"));
        db.set_setting("artistLayout", "circle").unwrap();
        db.set_setting("deezerAvatars", "false").unwrap();
        assert_eq!(art(), "/cache/album.jpg");

        db.set_setting("deezerAvatars", "true").unwrap();
        db.set_artist_image("Foo", "/img/mine.jpg", ImageKind::Avatar).unwrap();
        assert_eq!(art(), "/img/mine.jpg");
        assert!(!wants(0));
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn lyrics_are_cached_only_when_allowed() {
        let (db, file) = temp_db("lyrics");
        let record = crate::lrclib::Record { plain_lyrics: Some("la".into()), ..Default::default() };
        db.save_lyrics("k", Some(&record), 1000).unwrap();
        assert_eq!(db.cached_lyrics("k", 1000).unwrap(), None, "off by default");

        db.set_setting("cacheLyrics", "true").unwrap();
        db.save_lyrics("k", Some(&record), 1000).unwrap();
        assert_eq!(db.cached_lyrics("k", 1000).unwrap(), Some(Some(record)));
        // "No lyrics" is remembered for a while, then asked again.
        db.save_lyrics("none", None, 1000).unwrap();
        assert_eq!(db.cached_lyrics("none", 1001).unwrap(), Some(None));
        assert_eq!(db.cached_lyrics("none", 1000 + 8 * 86_400).unwrap(), None);
        assert_eq!(db.lyrics_cache_count().unwrap(), 1);

        db.clear_lyrics_cache().unwrap();
        assert_eq!(db.cached_lyrics("k", 1000).unwrap(), None);
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn groups_albums_and_artists() {
        let (db, file) = temp_db("browse");
        db.upsert_tracks(&[
            track("/m/1", "Two", "Foo", "Alpha", 2),
            track("/m/2", "One", "Foo", "Alpha", 1),
            track("/m/3", "Solo", "Foo", "Beta", 1),
            track("/m/4", "Other", "Bar", "Alpha", 1), // same album title, different artist
        ])
        .unwrap();

        assert_eq!(db.list_artists().unwrap().len(), 2);
        assert_eq!(db.list_albums().unwrap().len(), 3);

        let album = db.album_detail("Alpha", "Foo").unwrap().unwrap();
        assert_eq!(album.summary.track_count, 2);
        assert_eq!(album.tracks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), vec!["One", "Two"]);

        let artist = db.artist_detail("Foo").unwrap().unwrap();
        assert_eq!(artist.summary.album_count, 2);
        assert_eq!(artist.all_tracks.len(), 3);
        assert!(db.artist_detail("Nobody").unwrap().is_none());
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn top_tracks_rank_by_plays() {
        let (db, file) = temp_db("top");
        db.upsert_tracks(&[track("/m/1", "A", "Foo", "X", 1), track("/m/2", "B", "Foo", "X", 2)]).unwrap();
        let ids: Vec<i64> = db.list_tracks().unwrap().iter().map(|t| t.id).collect();
        db.log_play(ids[1], 100, 5000).unwrap();
        db.log_play(ids[1], 200, 5000).unwrap();
        let top = db.artist_detail("Foo").unwrap().unwrap().top_tracks;
        assert_eq!(top[0].id, ids[1]);
        let stats = db.track_stats(ids[1]).unwrap();
        assert_eq!((stats.play_count, stats.last_played_at, stats.total_listened_ms), (2, Some(200), 10000));
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn search_ranks_prefix_first_and_escapes_wildcards() {
        let (db, file) = temp_db("search");
        db.upsert_tracks(&[
            track("/m/1", "Dancing Queen", "Abba", "Arrival", 1),
            track("/m/2", "Queen of Hearts", "Juice", "Other", 1),
            track("/m/3", "100% Pure", "Someone", "Percent", 1),
        ])
        .unwrap();

        let r = db.search("queen", 10).unwrap();
        assert_eq!(r.tracks.len(), 2);
        assert_eq!(r.tracks[0].title, "Queen of Hearts"); // prefix match outranks substring
        assert!(db.search("zzz", 10).unwrap().tracks.is_empty());
        assert!(db.search("  ", 10).unwrap().tracks.is_empty());
        // A literal '%' must not behave as a wildcard.
        assert_eq!(db.search("%", 10).unwrap().tracks.len(), 1);
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn clear_library_wipes_everything_but_keeps_playlists() {
        let (db, file) = temp_db("clear");
        db.upsert_tracks(&[track("/m/1", "A", "Foo", "X", 1), track("/m/2", "B", "Bar", "Y", 1)]).unwrap();
        db.record_folder_scan("/m").unwrap();
        let ids: Vec<i64> = db.list_tracks().unwrap().iter().map(|t| t.id).collect();
        db.log_play(ids[0], 100, 5000).unwrap();
        let pl = db.create_playlist("Mix").unwrap();
        db.add_to_playlist(pl.id, &ids).unwrap();

        assert_eq!(db.clear_library().unwrap(), 2);
        let stats = db.stats().unwrap();
        assert_eq!((stats.tracks, stats.artists, stats.albums), (0, 0, 0));
        assert!(db.list_folders().unwrap().is_empty());
        assert!(db.list_artists().unwrap().is_empty());
        assert_eq!(db.track_stats(ids[0]).unwrap().play_count, 0);
        let kept = db.playlist_detail(pl.id).unwrap().unwrap();
        assert_eq!(kept.playlist.name, "Mix");
        assert!(kept.entries.is_empty());

        // A listen that finishes after the wipe must not leave an orphan history row.
        db.log_play(ids[0], 200, 5000).unwrap();
        assert_eq!(db.track_stats(ids[0]).unwrap().play_count, 0);
        drop(db);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn playlists_add_reorder_remove_and_cleanup() {
        let (db, file) = temp_db("playlists");
        db.upsert_tracks(&[track(&p("/m/a", "1"), "A", "Foo", "X", 1), track(&p("/m/a", "2"), "B", "Foo", "X", 2)])
            .unwrap();
        let ids: Vec<i64> = db.list_tracks().unwrap().iter().map(|t| t.id).collect();

        let pl = db.create_playlist("  Mix ").unwrap();
        assert_eq!(pl.name, "Mix");
        // Duplicates allowed, unknown ids skipped.
        assert_eq!(db.add_to_playlist(pl.id, &[ids[0], ids[1], ids[0], 9999]).unwrap(), 3);
        let detail = db.playlist_detail(pl.id).unwrap().unwrap();
        assert_eq!(detail.playlist.track_count, 3);
        assert_eq!(detail.entries.len(), 3);

        let mut order: Vec<i64> = detail.entries.iter().map(|e| e.entry_id).collect();
        order.reverse();
        db.reorder_playlist(pl.id, &order).unwrap();
        let after = db.playlist_detail(pl.id).unwrap().unwrap();
        assert_eq!(after.entries.iter().map(|e| e.entry_id).collect::<Vec<_>>(), order);

        assert!(db.remove_from_playlist(pl.id, order[0]).unwrap());
        assert_eq!(db.playlist_detail(pl.id).unwrap().unwrap().entries.len(), 2);

        assert!(db.rename_playlist(pl.id, "Renamed").unwrap());
        assert!(!db.rename_playlist(pl.id, "   ").unwrap());
        assert_eq!(db.search("renam", 5).unwrap().playlists.len(), 1);

        // Removing the folder drops the tracks' playlist entries too.
        db.record_folder_scan("/m/a").unwrap();
        let folder = db.list_folders().unwrap()[0].id;
        db.remove_folder(folder).unwrap();
        assert!(db.playlist_detail(pl.id).unwrap().unwrap().entries.is_empty());

        assert!(db.delete_playlist(pl.id).unwrap());
        assert!(db.list_playlists().unwrap().is_empty());
        drop(db);
        let _ = std::fs::remove_file(file);
    }
}
