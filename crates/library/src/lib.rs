//! Waves' music library: folders to watch (notify), tags and cover art (lofty), and
//! the SQLite database the UI reads from.

mod color;
mod db;
mod model;
mod scan;
mod video;
mod watch;

pub use color::{cover_tint, tint_from_pixels, Rgb};
pub use db::{Library, LibraryError, Sort, TrackFilter};
pub use model::{format_duration, Album, Artist, Playlist, Track};
pub use scan::{
    read_cover, read_track, save_thumbnail, scan, thumbnail_path, ScanReport, AUDIO_EXTENSIONS,
};
pub use video::{find_video, VIDEO_EXTENSIONS};
pub use watch::{is_relevant, watch_folders, FolderWatcher};

/// Where Waves keeps its database and caches.
pub struct Paths {
    pub database: std::path::PathBuf,
    pub covers: std::path::PathBuf,
    /// Lyrics found online, kept so they're only looked up once.
    pub lyrics: std::path::PathBuf,
    /// Theme files (`*.toml`) to pick from in Settings > Appearance.
    pub themes: std::path::PathBuf,
}

/// Where lyrics found online for a song are kept: `<sha1>.lrc`, or
/// `<sha1>.none` when nothing was found.
pub fn lyrics_cache_path(
    dir: &std::path::Path,
    song: &std::path::Path,
    found: bool,
) -> std::path::PathBuf {
    let key = sha1_smol::Sha1::from(song.to_string_lossy().as_bytes())
        .digest()
        .to_string();
    dir.join(format!("{key}.{}", if found { "lrc" } else { "none" }))
}

impl Paths {
    pub fn default_for_user() -> Self {
        let dirs = directories::ProjectDirs::from("", "", "Waves");
        let (data, cache) = match &dirs {
            Some(d) => (d.data_dir().to_path_buf(), d.cache_dir().to_path_buf()),
            None => (
                std::env::temp_dir().join("Waves"),
                std::env::temp_dir().join("Waves"),
            ),
        };
        let _ = std::fs::create_dir_all(&data);
        let _ = std::fs::create_dir_all(cache.join("covers"));
        let _ = std::fs::create_dir_all(data.join("lyrics"));
        let _ = std::fs::create_dir_all(data.join("themes"));
        Paths {
            database: data.join("library.sqlite"),
            covers: cache.join("covers"),
            lyrics: data.join("lyrics"),
            themes: data.join("themes"),
        }
    }
}
