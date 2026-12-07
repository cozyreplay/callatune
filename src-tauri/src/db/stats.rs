//! "Listening Stats": a recap of one week of `play_history`, compared with the week before.
//! The caller supplies the day boundaries (local midnights), so DST is its concern; the other
//! local-time questions (hour of day, streaks) use SQLite's `localtime`.

use super::library::{map_artist, ArtistSummary, ARTIST_SELECT};
use super::{map_track, map_track_at, Db, Track, TRACK_SELECT};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;

const TOP: usize = 5;
const NEW_ARTISTS_SHOWN: usize = 6;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatTotals {
    pub plays: i64,
    pub listened_ms: i64,
    pub distinct_tracks: i64,
    pub distinct_artists: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatTrack {
    pub track: Track,
    pub plays: i64,
    /// 1-based position in the previous week's ranking, if it was played then.
    pub prev_rank: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatArtist {
    pub artist: ArtistSummary,
    pub plays: i64,
    pub listened_ms: i64,
    pub prev_rank: Option<usize>,
}

/// The most times one song was played within a single day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnRepeat {
    pub track: Track,
    pub plays: i64,
    /// Epoch seconds of the last of those plays (identifies the day).
    pub played_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStats {
    pub totals: StatTotals,
    pub previous: StatTotals,
    /// Milliseconds listened in each `bounds[i]..bounds[i + 1]` window.
    pub days: Vec<i64>,
    /// Milliseconds listened by local hour of day (24 entries).
    pub hours: Vec<i64>,
    pub top_tracks: Vec<StatTrack>,
    pub top_artists: Vec<StatArtist>,
    /// Artists and songs heard for the first time ever during this week.
    pub new_artists: Vec<ArtistSummary>,
    pub new_artist_count: usize,
    pub new_track_count: i64,
    pub on_repeat: Option<OnRepeat>,
    /// Consecutive days with a listen, ending today (or yesterday, if nothing yet today).
    pub streak_days: i64,
    /// Whether there is any listening history at all.
    pub has_history: bool,
}

fn totals(conn: &Connection, start: i64, end: i64) -> rusqlite::Result<StatTotals> {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(listened_ms), 0), COUNT(DISTINCT track_id),
                (SELECT COUNT(DISTINCT a.artist) FROM track_artists a
                   JOIN play_history q ON q.track_id = a.track_id
                  WHERE q.played_at >= ?1 AND q.played_at < ?2)
         FROM play_history WHERE played_at >= ?1 AND played_at < ?2",
        params![start, end],
        |r| {
            Ok(StatTotals {
                plays: r.get(0)?,
                listened_ms: r.get(1)?,
                distinct_tracks: r.get(2)?,
                distinct_artists: r.get(3)?,
            })
        },
    )
}

/// Every track played in the window as `(id, plays)`, best first.
fn rank_tracks(conn: &Connection, start: i64, end: i64) -> rusqlite::Result<Vec<(i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT track_id, COUNT(*) FROM play_history
         WHERE played_at >= ?1 AND played_at < ?2
         GROUP BY track_id
         ORDER BY COUNT(*) DESC, SUM(listened_ms) DESC, MAX(played_at) DESC, track_id",
    )?;
    let rows = stmt.query_map(params![start, end], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Every artist played in the window as `(name, plays, listened_ms)`, best first.
/// Ranked by time listened; each credited artist gets the whole listen.
fn rank_artists(conn: &Connection, start: i64, end: i64) -> rusqlite::Result<Vec<(String, i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT a.artist, COUNT(*), SUM(p.listened_ms) FROM track_artists a
         JOIN play_history p ON p.track_id = a.track_id
         WHERE p.played_at >= ?1 AND p.played_at < ?2
         GROUP BY a.artist
         ORDER BY SUM(p.listened_ms) DESC, COUNT(*) DESC, a.artist COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![start, end], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    rows.collect()
}

fn artist_summary(conn: &Connection, name: &str) -> rusqlite::Result<ArtistSummary> {
    conn.prepare_cached(&format!("{ARTIST_SELECT} WHERE a.artist = ?1 GROUP BY a.artist"))?
        .query_row([name], map_artist)
}

/// Consecutive local days with at least one listen, counting back from `now`.
fn streak(conn: &Connection, now: i64) -> rusqlite::Result<i64> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT CAST(julianday(date(?1, 'unixepoch', 'localtime'))
                            - julianday(date(played_at, 'unixepoch', 'localtime')) AS INTEGER) AS ago
         FROM play_history ORDER BY ago",
    )?;
    let mut rows = stmt.query([now])?;
    let mut streak = 0;
    let mut expected = None;
    while let Some(row) = rows.next()? {
        let ago: i64 = row.get(0)?;
        if ago < 0 {
            continue;
        }
        // The run may start today or yesterday; after that it has to be unbroken.
        if ago != expected.unwrap_or(ago.min(1)) {
            break;
        }
        expected = Some(ago + 1);
        streak += 1;
    }
    Ok(streak)
}

impl Db {
    /// Stats for the week split into days by `bounds` (ascending epoch seconds, one more than
    /// the number of days), compared against `prev_start..bounds[0]`.
    pub fn listening_stats(&self, bounds: &[i64], prev_start: i64, now: i64) -> rusqlite::Result<ListeningStats> {
        let conn = self.conn.lock().unwrap();
        let start = bounds.first().copied().unwrap_or(0);
        let end = bounds.last().copied().unwrap_or(0);

        let days = {
            let mut stmt = conn.prepare(
                "SELECT COALESCE(SUM(listened_ms), 0) FROM play_history
                 WHERE played_at >= ?1 AND played_at < ?2",
            )?;
            bounds
                .windows(2)
                .map(|w| stmt.query_row(params![w[0], w[1]], |r| r.get(0)))
                .collect::<rusqlite::Result<Vec<i64>>>()?
        };

        let mut hours = vec![0i64; 24];
        {
            let mut stmt = conn.prepare(
                "SELECT CAST(strftime('%H', played_at, 'unixepoch', 'localtime') AS INTEGER), SUM(listened_ms)
                 FROM play_history WHERE played_at >= ?1 AND played_at < ?2 GROUP BY 1",
            )?;
            let mut rows = stmt.query(params![start, end])?;
            while let Some(r) = rows.next()? {
                let hour: i64 = r.get(0)?;
                if let Some(slot) = hours.get_mut(hour as usize) {
                    *slot = r.get(1)?;
                }
            }
        }

        let top_tracks = {
            let before: HashMap<i64, usize> = rank_tracks(&conn, prev_start, start)?
                .into_iter()
                .enumerate()
                .map(|(i, (id, _))| (id, i + 1))
                .collect();
            let mut stmt = conn.prepare(&format!("{TRACK_SELECT} WHERE t.id = ?1"))?;
            let mut out = Vec::with_capacity(TOP);
            for (id, plays) in rank_tracks(&conn, start, end)? {
                if out.len() == TOP {
                    break;
                }
                if let Some(track) = stmt.query_row([id], map_track).optional()? {
                    out.push(StatTrack { track, plays, prev_rank: before.get(&id).copied() });
                }
            }
            out
        };

        let top_artists = {
            let before: HashMap<String, usize> = rank_artists(&conn, prev_start, start)?
                .into_iter()
                .enumerate()
                .map(|(i, (name, ..))| (name, i + 1))
                .collect();
            rank_artists(&conn, start, end)?
                .into_iter()
                .take(TOP)
                .map(|(name, plays, listened_ms)| {
                    Ok(StatArtist {
                        artist: artist_summary(&conn, &name)?,
                        plays,
                        listened_ms,
                        prev_rank: before.get(&name).copied(),
                    })
                })
                .collect::<rusqlite::Result<Vec<_>>>()?
        };

        let new_names: Vec<String> = {
            let mut stmt = conn.prepare(
                "SELECT a.artist FROM track_artists a JOIN play_history p ON p.track_id = a.track_id
                 GROUP BY a.artist
                 HAVING MIN(p.played_at) >= ?1 AND MIN(p.played_at) < ?2
                 ORDER BY SUM(CASE WHEN p.played_at < ?2 THEN p.listened_ms ELSE 0 END) DESC,
                          a.artist COLLATE NOCASE",
            )?;
            let rows = stmt.query_map(params![start, end], |r| r.get(0))?;
            rows.collect::<Result<_, _>>()?
        };
        let new_artists = new_names
            .iter()
            .take(NEW_ARTISTS_SHOWN)
            .map(|n| artist_summary(&conn, n))
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let new_track_count = conn.query_row(
            "SELECT COUNT(*) FROM (SELECT track_id FROM play_history GROUP BY track_id
                 HAVING MIN(played_at) >= ?1 AND MIN(played_at) < ?2)",
            params![start, end],
            |r| r.get(0),
        )?;

        let on_repeat = conn
            .query_row(
                // Track columns, then the day's play count and latest play as the last two.
                concat!(
                    "SELECT ",
                    track_cols!(),
                    ", COUNT(p.id), MAX(p.played_at) FROM tracks t JOIN play_history p ON p.track_id = t.id
                     WHERE p.played_at >= ?1 AND p.played_at < ?2
                     GROUP BY t.id, date(p.played_at, 'unixepoch', 'localtime')
                     HAVING COUNT(p.id) >= 2
                     ORDER BY COUNT(p.id) DESC, MAX(p.played_at) DESC
                     LIMIT 1"
                ),
                params![start, end],
                |r| {
                    let n = r.as_ref().column_count();
                    Ok(OnRepeat { track: map_track_at(r, 0)?, plays: r.get(n - 2)?, played_at: r.get(n - 1)? })
                },
            )
            .optional()?;

        Ok(ListeningStats {
            totals: totals(&conn, start, end)?,
            previous: totals(&conn, prev_start, start)?,
            days,
            hours,
            top_tracks,
            top_artists,
            new_artists,
            new_artist_count: new_names.len(),
            new_track_count,
            on_repeat,
            streak_days: streak(&conn, now)?,
            has_history: conn.query_row("SELECT EXISTS(SELECT 1 FROM play_history)", [], |r| r.get(0))?,
        })
    }
}
