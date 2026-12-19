//! Waves' music library: folders to watch, tags and cover art (lofty), and
//! the SQLite database the UI reads from.

mod color;
mod db;
mod model;
mod scan;
mod video;

pub use color::{cover_tint, tint_from_pixels, Rgb};
pub use db::{Library, LibraryError, Sort, TrackFilter};
pub use model::{format_duration, Album, Artist, Playlist, Track};
pub use video::{find_video, VIDEO_EXTENSIONS};
pub use scan::{read_cover, read_track, save_thumbnail, scan, thumbnail_path, ScanReport, AUDIO_EXTENSIONS};

/// Where Waves keeps its database and caches.
pub struct Paths {
    pub database: std::path::PathBuf,
    pub covers: std::path::PathBuf,
}

impl Paths {
    pub fn default_for_user() -> Self {
        let dirs = directories::ProjectDirs::from("", "", "Waves");
        let (data, cache) = match &dirs {
            Some(d) => (d.data_dir().to_path_buf(), d.cache_dir().to_path_buf()),
            None => (std::env::temp_dir().join("Waves"), std::env::temp_dir().join("Waves")),
        };
        let _ = std::fs::create_dir_all(&data);
        let _ = std::fs::create_dir_all(cache.join("covers"));
        Paths { database: data.join("library.sqlite"), covers: cache.join("covers") }
    }
}
