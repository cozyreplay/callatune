//! Simple key/value app settings. Values are plain strings; structured values are stored
//! as JSON by the frontend.

use super::artists::{is_artist_setting, rebuild_track_artists};
use super::Db;
use rusqlite::{params, Connection};
use std::collections::HashMap;

pub(super) fn read_settings(conn: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    rows.collect()
}

impl Db {
    pub fn get_settings(&self) -> rusqlite::Result<HashMap<String, String>> {
        read_settings(&self.conn.lock().unwrap())
    }

    /// Saves one setting. Returns true when the change affects how tracks are split into artists
    /// (the artist data was re-derived, so open views should reload).
    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<bool> {
        let mut conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        if is_artist_setting(key) {
            rebuild_track_artists(&mut conn)?;
            return Ok(true);
        }
        Ok(false)
    }
}
