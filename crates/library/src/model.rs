use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub mtime: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track_no: u32,
    pub disc_no: u32,
    pub year: u32,
    pub duration_ms: u64,
    /// Cached cover image file, if the song has art.
    pub cover: Option<PathBuf>,
    pub is_video: bool,
}

impl Track {
    pub fn display_title(&self) -> String {
        if self.title.is_empty() {
            self.path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            self.title.clone()
        }
    }

    pub fn display_artist(&self) -> String {
        if !self.artist.is_empty() {
            self.artist.clone()
        } else if !self.album_artist.is_empty() {
            self.album_artist.clone()
        } else {
            "Unknown artist".into()
        }
    }

    /// The artist an album is filed under.
    pub fn album_owner(&self) -> &str {
        if self.album_artist.is_empty() {
            &self.artist
        } else {
            &self.album_artist
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: u32,
    pub cover: Option<PathBuf>,
    pub track_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub name: String,
    pub track_count: u32,
    pub album_count: u32,
    pub cover: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub track_count: u32,
    pub duration_ms: u64,
    pub cover: Option<PathBuf>,
}

pub fn format_duration(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
