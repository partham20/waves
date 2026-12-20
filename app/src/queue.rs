//! The play queue: order, shuffle and repeat. No I/O, so it is easy to test.
//!
//! The queue keeps a fixed play order (`order`, a list of indexes into
//! `tracks`), so "next up" is always a real list the user can see and edit.
//! Shuffle reorders everything after the current song.

use waves_library::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    tracks: Vec<Track>,
    order: Vec<usize>,
    pos: Option<usize>,
    shuffle: bool,
    pub repeat: Repeat,
    seed: u64,
}

impl Queue {
    pub fn current(&self) -> Option<&Track> {
        self.tracks.get(*self.order.get(self.pos?)?)
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    /// Replaces the queue. `start` is an index into `tracks`.
    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        self.order = (0..tracks.len()).collect();
        self.tracks = tracks;
        if self.tracks.is_empty() {
            self.pos = None;
            return;
        }
        let start = start.min(self.tracks.len() - 1);
        if self.shuffle {
            self.order.swap(0, start);
            self.pos = Some(0);
            self.shuffle_rest();
        } else {
            self.pos = Some(start);
        }
    }

    /// Plays the list in a random order, from a random song.
    pub fn set_shuffled(&mut self, tracks: Vec<Track>) {
        self.shuffle = true;
        let n = tracks.len();
        let start = if n > 0 { self.random(n) } else { 0 };
        self.set(tracks, start);
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        let Some(pos) = self.pos else { return };
        let current = self.order[pos];
        if on {
            // Keep what was already played, shuffle what's left.
            self.shuffle_rest();
        } else {
            // Back to list order, carrying on from the current song.
            self.order = (0..self.tracks.len()).collect();
            self.pos = Some(current);
        }
    }

    fn shuffle_rest(&mut self) {
        let Some(pos) = self.pos else { return };
        let rest = pos + 1;
        for i in (rest + 1..self.order.len()).rev() {
            let j = rest + self.random(i - rest + 1);
            self.order.swap(i, j);
        }
    }

    fn random(&mut self, n: usize) -> usize {
        // xorshift: good enough to pick a song
        if self.seed == 0 {
            self.seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1)
                | 1;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n.max(1) as u64) as usize
    }

    /// Moves to the next track. `by_user` ignores repeat-one (the Next button).
    pub fn advance(&mut self, by_user: bool) -> Option<&Track> {
        let pos = self.pos?;
        let next = if self.repeat == Repeat::One && !by_user {
            pos
        } else if pos + 1 < self.order.len() {
            pos + 1
        } else if self.repeat != Repeat::Off {
            if self.shuffle && self.order.len() > 2 {
                // A fresh order for the next round, not starting with the song just heard.
                let last = self.order[pos];
                self.order.swap(0, pos);
                self.pos = Some(0);
                self.shuffle_rest();
                self.order.swap(0, 1);
                debug_assert_ne!(self.order[0], last);
            }
            0
        } else {
            return None;
        };
        self.pos = Some(next);
        self.current()
    }

    pub fn back(&mut self) -> Option<&Track> {
        let pos = self.pos?.checked_sub(1)?;
        self.pos = Some(pos);
        self.current()
    }

    /// The songs that will play after the current one, in order.
    pub fn upcoming(&self) -> Vec<Track> {
        let Some(pos) = self.pos else {
            return Vec::new();
        };
        self.order[pos + 1..]
            .iter()
            .map(|&i| self.tracks[i].clone())
            .collect()
    }

    /// Jumps to the `i`th song of `upcoming()`.
    pub fn jump(&mut self, i: usize) -> Option<&Track> {
        let target = self.pos? + 1 + i;
        if target >= self.order.len() {
            return None;
        }
        self.pos = Some(target);
        self.current()
    }

    /// Removes the `i`th song of `upcoming()`.
    pub fn remove_upcoming(&mut self, i: usize) {
        if let Some(pos) = self.pos {
            if pos + 1 + i < self.order.len() {
                self.order.remove(pos + 1 + i);
            }
        }
    }

    /// Clears everything after the current song.
    pub fn clear_upcoming(&mut self) {
        if let Some(pos) = self.pos {
            self.order.truncate(pos + 1);
        }
    }

    fn push_track(&mut self, track: Track) -> usize {
        self.tracks.push(track);
        self.tracks.len() - 1
    }

    /// Puts a song right after the current one. Returns true if the queue
    /// was empty, so the caller should start playing.
    pub fn play_next(&mut self, track: Track) -> bool {
        let idx = self.push_track(track);
        match self.pos {
            Some(pos) => {
                self.order.insert(pos + 1, idx);
                false
            }
            None => {
                self.order.push(idx);
                self.pos = Some(self.order.len() - 1);
                true
            }
        }
    }

    /// Adds a song at the end. Returns true if the queue was empty.
    pub fn add(&mut self, track: Track) -> bool {
        let idx = self.push_track(track);
        self.order.push(idx);
        if self.pos.is_none() {
            self.pos = Some(self.order.len() - 1);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracks(n: usize) -> Vec<Track> {
        (0..n)
            .map(|i| Track {
                title: i.to_string(),
                ..Default::default()
            })
            .collect()
    }

    fn q(n: usize) -> Queue {
        let mut q = Queue::default();
        q.set(tracks(n), 0);
        q
    }

    fn titles(v: Vec<Track>) -> Vec<String> {
        v.into_iter().map(|t| t.title).collect()
    }

    #[test]
    fn plays_in_order_then_stops() {
        let mut q = q(3);
        assert_eq!(q.advance(false).unwrap().title, "1");
        assert_eq!(q.advance(false).unwrap().title, "2");
        assert!(q.advance(false).is_none());
        assert_eq!(q.back().unwrap().title, "1");
    }

    #[test]
    fn repeat_modes() {
        let mut q = q(2);
        q.repeat = Repeat::All;
        q.advance(false);
        assert_eq!(q.advance(false).unwrap().title, "0");
        q.repeat = Repeat::One;
        assert_eq!(q.advance(false).unwrap().title, "0");
        assert_eq!(q.advance(true).unwrap().title, "1");
    }

    #[test]
    fn shuffle_keeps_every_song_once_and_goes_back() {
        let mut q = q(8);
        q.set_shuffle(true);
        let first = q.current().unwrap().title.clone();
        let mut seen = vec![first.clone()];
        seen.extend(titles(q.upcoming()));
        seen.sort();
        let mut all = titles(tracks(8));
        all.sort();
        assert_eq!(seen, all);
        q.advance(true);
        assert_eq!(q.back().unwrap().title, first);
    }

    #[test]
    fn shuffle_repeat_all_starts_a_new_round() {
        let mut q = Queue::default();
        q.repeat = Repeat::All;
        q.set_shuffled(tracks(6));
        for _ in 0..5 {
            q.advance(false);
        }
        let last = q.current().unwrap().title.clone();
        let next = q.advance(false).unwrap().title.clone();
        assert_ne!(last, next);
        assert_eq!(q.upcoming().len(), 5);
    }

    #[test]
    fn shuffle_off_continues_in_list_order() {
        let mut q = q(5);
        q.set_shuffle(true);
        q.advance(true);
        let now = q.current().unwrap().title.clone();
        q.set_shuffle(false);
        assert_eq!(q.current().unwrap().title, now);
        let n: usize = now.parse().unwrap();
        assert_eq!(q.upcoming().len(), 4 - n);
    }

    #[test]
    fn upcoming_edits() {
        let mut q = q(4);
        assert_eq!(titles(q.upcoming()), ["1", "2", "3"]);
        q.play_next(Track {
            title: "x".into(),
            ..Default::default()
        });
        assert_eq!(titles(q.upcoming()), ["x", "1", "2", "3"]);
        q.add(Track {
            title: "y".into(),
            ..Default::default()
        });
        q.remove_upcoming(1);
        assert_eq!(titles(q.upcoming()), ["x", "2", "3", "y"]);
        assert_eq!(q.jump(2).unwrap().title, "3");
        assert_eq!(titles(q.upcoming()), ["y"]);
        q.clear_upcoming();
        assert!(q.upcoming().is_empty());
    }

    #[test]
    fn adding_to_an_empty_queue_starts_it() {
        let mut q = Queue::default();
        assert!(q.add(Track {
            title: "a".into(),
            ..Default::default()
        }));
        assert_eq!(q.current().unwrap().title, "a");
        assert!(!q.play_next(Track {
            title: "b".into(),
            ..Default::default()
        }));
        assert_eq!(titles(q.upcoming()), ["b"]);
    }
}
