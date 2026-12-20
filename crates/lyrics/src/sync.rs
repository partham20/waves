use std::path::{Path, PathBuf};

use crate::{decode, parse, Lyrics};

/// Lyrics for the playing track plus the user's timing nudge.
#[derive(Debug, Default, Clone)]
pub struct LyricsSync {
    pub lyrics: Lyrics,
    /// Plain lyrics (from tags or an unstamped file) when there are no timings.
    pub plain: Option<String>,
    /// User correction in ms; positive shows lines sooner.
    pub user_offset_ms: i64,
    current: Option<usize>,
}

impl LyricsSync {
    pub fn new(lyrics: Lyrics) -> Self {
        Self {
            lyrics,
            ..Default::default()
        }
    }

    pub fn plain(text: String) -> Self {
        Self {
            plain: Some(text),
            ..Default::default()
        }
    }

    /// Loads `<audio>.lrc` next to the file, if there is one.
    pub fn load_sidecar(audio: &Path) -> Option<Self> {
        let path = find_sidecar(audio)?;
        Self::from_text(&decode(&std::fs::read(path).ok()?))
    }

    /// Lyrics from LRC text, or plain text when it has no timings.
    pub fn from_text(text: &str) -> Option<Self> {
        let lyrics = parse(text);
        if lyrics.is_synced() {
            Some(Self::new(lyrics))
        } else if !text.trim().is_empty() {
            Some(Self::plain(text.trim().to_string()))
        } else {
            None
        }
    }

    /// Updates the current line for a playback position. Returns the new
    /// index when it changed, so the UI only redraws on a real change.
    pub fn update(&mut self, position_ms: u64) -> Option<Option<usize>> {
        let adjusted = (position_ms as i64 + self.user_offset_ms).max(0) as u64;
        let idx = self.lyrics.line_at(adjusted);
        (idx != self.current).then(|| {
            self.current = idx;
            idx
        })
    }

    /// Karaoke: the sung part of the current line at `position_ms`, when the
    /// lyrics time single words.
    pub fn sung(&self, position_ms: u64) -> Option<String> {
        let adjusted = (position_ms as i64 + self.user_offset_ms).max(0) as u64;
        self.lyrics.lines.get(self.current?)?.sung_at(adjusted)
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// Playback position for a line, for click-to-seek.
    pub fn time_of(&self, index: usize) -> Option<u64> {
        let line = self.lyrics.lines.get(index)?;
        Some((line.time_ms as i64 - self.user_offset_ms).max(0) as u64)
    }
}

/// `Song.lrc` for `Song.mp3`, matching the name without regard to case.
pub fn find_sidecar(audio: &Path) -> Option<PathBuf> {
    let stem = audio.file_stem()?.to_string_lossy().to_lowercase();
    let exact = audio.with_extension("lrc");
    if exact.is_file() {
        return Some(exact);
    }
    let dir = audio.parent()?;
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc"))
                && p.file_stem()
                    .is_some_and(|s| s.to_string_lossy().to_lowercase() == stem)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_reports_only_changes() {
        let mut s = LyricsSync::new(parse("[00:01.00]a\n[00:03.00]b"));
        assert_eq!(s.update(0), None); // still before the first line
        assert_eq!(s.update(1200), Some(Some(0)));
        assert_eq!(s.update(1500), None);
        assert_eq!(s.update(3000), Some(Some(1)));
        s.user_offset_ms = 2500;
        assert_eq!(s.time_of(1), Some(500));
        assert_eq!(s.update(0), Some(Some(0)));
    }

    #[test]
    fn sidecar_lookup_ignores_case() {
        let dir = std::env::temp_dir().join(format!("waves-lyrics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Song.mp3");
        std::fs::write(&audio, b"").unwrap();
        std::fs::write(dir.join("song.LRC"), b"[00:01.00]hi").unwrap();
        let sync = LyricsSync::load_sidecar(&audio).expect("found");
        assert_eq!(sync.lyrics.lines.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
