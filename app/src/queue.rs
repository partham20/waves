//! The play queue: order, shuffle and repeat. No I/O, so it is easy to test.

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
    pub tracks: Vec<Track>,
    pub index: Option<usize>,
    pub shuffle: bool,
    pub repeat: Repeat,
    history: Vec<usize>,
    seed: u64,
}

impl Queue {
    pub fn current(&self) -> Option<&Track> {
        self.tracks.get(self.index?)
    }

    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        self.tracks = tracks;
        self.history.clear();
        self.index = (!self.tracks.is_empty()).then(|| start.min(self.tracks.len() - 1));
    }

    fn random(&mut self, n: usize) -> usize {
        // xorshift: good enough to pick a song
        if self.seed == 0 {
            self.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n as u64) as usize
    }

    pub fn random_start(&mut self) -> usize {
        let n = self.tracks.len().max(1);
        self.random(n)
    }

    /// Moves to the next track. `by_user` ignores repeat-one (the Next button).
    pub fn advance(&mut self, by_user: bool) -> Option<&Track> {
        let n = self.tracks.len();
        let cur = self.index?;
        let next = if self.repeat == Repeat::One && !by_user {
            Some(cur)
        } else if self.shuffle && n > 1 {
            let mut i = cur;
            while i == cur {
                i = self.random(n);
            }
            Some(i)
        } else if cur + 1 < n {
            Some(cur + 1)
        } else if self.repeat != Repeat::Off {
            Some(0)
        } else {
            None
        };
        if let Some(i) = next {
            if i != cur {
                self.history.push(cur);
            }
            self.index = Some(i);
        }
        next.and_then(|i| self.tracks.get(i))
    }

    pub fn back(&mut self) -> Option<&Track> {
        let cur = self.index?;
        let prev = if self.shuffle { self.history.pop() } else { cur.checked_sub(1) }?;
        self.index = Some(prev);
        self.tracks.get(prev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: usize) -> Queue {
        let mut q = Queue::default();
        q.set((0..n).map(|i| Track { title: i.to_string(), ..Default::default() }).collect(), 0);
        q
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
    fn shuffle_never_repeats_current_and_goes_back() {
        let mut q = q(5);
        q.shuffle = true;
        let first = q.index;
        let next = q.advance(true).map(|t| t.title.clone());
        assert_ne!(q.index, first);
        assert!(next.is_some());
        q.back();
        assert_eq!(q.index, first);
    }
}
