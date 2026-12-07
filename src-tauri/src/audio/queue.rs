//! Play queue: an ordered list of tracks with a current position, shuffle and repeat.
//! Pure logic (no audio, no IPC) so it can be unit-tested.

use crate::db::Track;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

const HISTORY_CAP: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Off,
    All,
    One,
}

/// Lightweight view of the queue sent to the frontend: ids only, never full tracks.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub ids: Vec<i64>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Default for QueueSnapshot {
    fn default() -> Self {
        Self { ids: Vec::new(), current_index: None, shuffle: false, repeat: Repeat::Off }
    }
}

/// Where auto-advance will go, decided ahead of time so the track can be preloaded.
#[derive(Debug, Clone, Copy)]
struct Plan {
    index: usize,
    /// Shuffle has played everything and repeat-all is starting a fresh pass.
    new_pass: bool,
}

pub struct Queue {
    items: Vec<Track>,
    current: Option<usize>,
    /// Indices played before the current one, most recent last. Drives Prev and
    /// "don't repeat tracks" while shuffling.
    history: Vec<usize>,
    shuffle: bool,
    repeat: Repeat,
    rng: u64,
    /// Cleared by anything that changes what comes next.
    plan: Option<Plan>,
}

impl Queue {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            items: Vec::new(),
            current: None,
            history: Vec::new(),
            shuffle: false,
            repeat: Repeat::Off,
            rng: seed | 1,
            plan: None,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current.and_then(|i| self.items.get(i))
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            ids: self.items.iter().map(|t| t.id).collect(),
            current_index: self.current,
            shuffle: self.shuffle,
            repeat: self.repeat,
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.plan = None;
        self.shuffle = on;
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.plan = None;
        self.repeat = repeat;
    }

    /// Replace the queue with `items`, positioned at `start`.
    pub fn set_context(&mut self, items: Vec<Track>, start: usize) -> Option<&Track> {
        self.history.clear();
        self.plan = None;
        if items.is_empty() {
            self.items.clear();
            self.current = None;
            return None;
        }
        self.current = Some(start.min(items.len() - 1));
        self.items = items;
        self.current_track()
    }

    /// If nothing is selected but the queue has items, select the first.
    pub fn start_if_idle(&mut self) -> Option<&Track> {
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
            self.plan = None;
            return self.current_track();
        }
        None
    }

    pub fn jump_to(&mut self, index: usize) -> Option<&Track> {
        if index >= self.items.len() {
            return None;
        }
        self.plan = None;
        self.push_history();
        self.current = Some(index);
        self.current_track()
    }

    /// Advance to the next track. `auto` is true when the previous track ended on its own
    /// (repeat-one only applies then). Returns `None` when the queue is exhausted.
    pub fn next(&mut self, auto: bool) -> Option<&Track> {
        self.current?;
        if !auto {
            self.plan = None;
        }
        let plan = self.plan_next(auto)?;
        self.plan = None;
        if auto && self.repeat == Repeat::One {
            return self.current_track();
        }
        if plan.new_pass {
            self.history.clear();
        }
        self.push_history();
        self.current = Some(plan.index);
        self.current_track()
    }

    /// The track auto-advance will move to, without moving. The following `next(true)` goes
    /// there, unless the queue is changed in between.
    pub fn peek_auto(&mut self) -> Option<&Track> {
        let plan = self.plan_next(true)?;
        self.plan = Some(plan);
        self.items.get(plan.index)
    }

    fn plan_next(&mut self, auto: bool) -> Option<Plan> {
        let cur = self.current?;
        let len = self.items.len();
        if let Some(plan) = self.plan {
            return Some(plan);
        }
        let straight = |index| Some(Plan { index, new_pass: false });
        if auto && self.repeat == Repeat::One {
            straight(cur)
        } else if self.shuffle && len > 1 {
            self.pick_shuffled(cur)
        } else if cur + 1 < len {
            straight(cur + 1)
        } else if self.repeat == Repeat::All {
            straight(0)
        } else {
            None
        }
    }

    /// Step back to the previously played track. `None` means there is nowhere to go
    /// (the caller should restart the current track instead).
    pub fn previous(&mut self) -> Option<&Track> {
        self.plan = None;
        while let Some(i) = self.history.pop() {
            if i < self.items.len() {
                self.current = Some(i);
                return self.current_track();
            }
        }
        let cur = self.current?;
        if !self.shuffle && cur > 0 {
            self.current = Some(cur - 1);
            return self.current_track();
        }
        None
    }

    /// Insert tracks right after the current one (or at the end if nothing is current).
    pub fn add_next(&mut self, tracks: Vec<Track>) {
        self.plan = None;
        let pos = self.current.map(|c| c + 1).unwrap_or(self.items.len());
        let n = tracks.len();
        for h in &mut self.history {
            if *h >= pos {
                *h += n;
            }
        }
        self.items.splice(pos..pos, tracks);
    }

    pub fn add_end(&mut self, tracks: Vec<Track>) {
        self.plan = None;
        self.items.extend(tracks);
    }

    /// Remove an upcoming/past entry. The currently playing entry cannot be removed.
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() || Some(index) == self.current {
            return false;
        }
        self.plan = None;
        self.items.remove(index);
        if let Some(c) = self.current {
            if index < c {
                self.current = Some(c - 1);
            }
        }
        self.history.retain(|&h| h != index);
        for h in &mut self.history {
            if *h > index {
                *h -= 1;
            }
        }
        true
    }

    /// Drop everything after the current track (everything, if nothing is current).
    pub fn clear_upcoming(&mut self) {
        self.plan = None;
        match self.current {
            Some(c) => self.items.truncate(c + 1),
            None => self.items.clear(),
        }
        let len = self.items.len();
        self.history.retain(|&h| h < len);
    }

    fn push_history(&mut self) {
        if let Some(c) = self.current {
            self.history.push(c);
            if self.history.len() > HISTORY_CAP {
                self.history.remove(0);
            }
        }
    }

    /// Choose a random track that hasn't been played yet. When everything has been
    /// played, repeat-all starts a fresh pass; otherwise the queue is exhausted.
    fn pick_shuffled(&mut self, cur: usize) -> Option<Plan> {
        let played: HashSet<usize> = self.history.iter().copied().collect();
        let mut candidates: Vec<usize> = (0..self.items.len())
            .filter(|i| *i != cur && !played.contains(i))
            .collect();
        let new_pass = candidates.is_empty();
        if new_pass {
            if self.repeat != Repeat::All {
                return None;
            }
            candidates = (0..self.items.len()).filter(|i| *i != cur).collect();
        }
        let r = self.next_rand() as usize;
        Some(Plan { index: candidates[r % candidates.len()], new_pass })
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64) -> Track {
        Track {
            id,
            path: format!("/music/{id}.mp3"),
            title: format!("t{id}"),
            artist: "a".into(),
            album_artist: "a".into(),
            artists: vec!["a".into()],
            album: "b".into(),
            duration_ms: 1000,
            track_no: None,
            year: None,
            art_path: None,
        }
    }

    fn queue_of(n: i64, start: usize) -> Queue {
        let mut q = Queue::new();
        q.set_context((1..=n).map(track).collect(), start);
        q
    }

    fn cur(q: &Queue) -> Option<i64> {
        q.current_track().map(|t| t.id)
    }

    #[test]
    fn sequential_next_and_end() {
        let mut q = queue_of(3, 0);
        assert_eq!(q.next(true).map(|t| t.id), Some(2));
        assert_eq!(q.next(true).map(|t| t.id), Some(3));
        assert!(q.next(true).is_none());
        assert_eq!(cur(&q), Some(3), "stays on last track when exhausted");
    }

    #[test]
    fn repeat_all_wraps() {
        let mut q = queue_of(2, 1);
        q.set_repeat(Repeat::All);
        assert_eq!(q.next(true).map(|t| t.id), Some(1));
    }

    #[test]
    fn repeat_one_only_on_auto_advance() {
        let mut q = queue_of(3, 0);
        q.set_repeat(Repeat::One);
        assert_eq!(q.next(true).map(|t| t.id), Some(1));
        assert_eq!(q.next(false).map(|t| t.id), Some(2));
    }

    #[test]
    fn previous_uses_history_then_falls_back() {
        let mut q = queue_of(4, 0);
        q.next(false);
        q.jump_to(3);
        assert_eq!(q.previous().map(|t| t.id), Some(2)); // came from index 1
        assert_eq!(q.previous().map(|t| t.id), Some(1));
        // history exhausted at index 0 -> nowhere to go
        assert!(q.previous().is_none());
    }

    #[test]
    fn add_next_inserts_after_current() {
        let mut q = queue_of(3, 0);
        q.add_next(vec![track(10), track(11)]);
        assert_eq!(q.snapshot().ids, vec![1, 10, 11, 2, 3]);
        assert_eq!(q.next(false).map(|t| t.id), Some(10));
    }

    #[test]
    fn remove_adjusts_current_and_refuses_playing() {
        let mut q = queue_of(4, 2);
        assert!(!q.remove(2));
        assert!(q.remove(0));
        assert_eq!(cur(&q), Some(3));
        assert_eq!(q.snapshot().current_index, Some(1));
    }

    #[test]
    fn clear_upcoming_keeps_current() {
        let mut q = queue_of(5, 1);
        q.clear_upcoming();
        assert_eq!(q.snapshot().ids, vec![1, 2]);
        assert_eq!(cur(&q), Some(2));
    }

    #[test]
    fn shuffle_plays_each_once_then_ends() {
        let mut q = queue_of(6, 0);
        q.set_shuffle(true);
        let mut seen = vec![cur(&q).unwrap()];
        while let Some(t) = q.next(true) {
            seen.push(t.id);
        }
        seen.sort();
        assert_eq!(seen, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn shuffle_with_repeat_all_never_ends() {
        let mut q = queue_of(3, 0);
        q.set_shuffle(true);
        q.set_repeat(Repeat::All);
        for _ in 0..20 {
            assert!(q.next(true).is_some());
        }
    }

    #[test]
    fn peek_matches_the_following_auto_advance() {
        let mut q = queue_of(8, 0);
        q.set_shuffle(true);
        q.set_repeat(Repeat::All);
        for _ in 0..30 {
            let peeked = q.peek_auto().map(|t| t.id);
            assert_eq!(q.peek_auto().map(|t| t.id), peeked, "peeking twice is stable");
            assert_eq!(q.next(true).map(|t| t.id), peeked);
        }
    }

    #[test]
    fn peek_follows_queue_edits() {
        let mut q = queue_of(3, 0);
        assert_eq!(q.peek_auto().map(|t| t.id), Some(2));
        q.add_next(vec![track(10)]);
        assert_eq!(q.peek_auto().map(|t| t.id), Some(10));
        q.set_repeat(Repeat::One);
        assert_eq!(q.peek_auto().map(|t| t.id), Some(1));
        assert_eq!(cur(&q), Some(1), "peeking doesn't move");
    }

    #[test]
    fn start_if_idle_selects_first() {
        let mut q = Queue::new();
        q.add_end(vec![track(7), track(8)]);
        assert_eq!(q.start_if_idle().map(|t| t.id), Some(7));
        assert!(q.start_if_idle().is_none());
    }
}
