//! Waves desktop app: Slint UI over the Waves library and playback engine.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod log;
mod media_keys;
mod models;
mod queue;
mod single_instance;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use waves_library::{
    cover_tint, find_video, format_duration, Album, Library, Paths, Playlist, Sort, Track,
    TrackFilter,
};
use waves_lyrics::LyricsSync;
use waves_online::{is_web_link, Stream};
use waves_player::{
    AudioDevice, Equalizer, EqualizerInfo, MediaEngine, PlaybackState, TrackInfo, VideoFrame,
    VlcEngine,
};

use models::{
    album_card, album_key, artist_card, liked_card, playlist_card, ImageCache, SongModel,
};
use queue::{Queue, Repeat};

slint::include_modules!();

const MEDIA_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "ogg", "opus", "wav", "wma", "mp4", "mkv", "avi", "mov", "webm",
    "wmv", "m4v", "mpg", "ts",
];

struct App {
    engine: VlcEngine,
    lib: Library,
    paths: Paths,
    images: Rc<ImageCache>,
    songs: Rc<SongModel>,
    detail: Rc<SongModel>,
    search_results: Rc<SongModel>,
    liked: Rc<RefCell<std::collections::HashSet<PathBuf>>>,
    /// What the detail page shows: (kind, key), like ("album", "Name\u{1f}Artist").
    detail_ctx: Option<(String, String)>,
    library_filter: String,
    upcoming: Rc<SongModel>,
    tints: HashMap<PathBuf, slint::Color>,
    last_pointer: Instant,
    toast_until: Option<Instant>,
    /// The last message shown, for the smoke-test report.
    last_message: String,
    has_ytdlp: bool,
    /// Web streams found for links and for songs' videos, by link or song path.
    streams: HashMap<String, Stream>,
    /// A web lookup that finished on a worker thread, waiting for the UI thread.
    stream_slot: StreamSlot,
    looking: bool,
    /// Files next to songs that looked like videos but had no picture
    /// (like an audio-only .webm left over from a download).
    not_videos: std::collections::HashSet<PathBuf>,
    /// A local video just opened: check by then that it shows a picture.
    local_check: Option<(Instant, PathBuf)>,
    /// Playing the current song's video instead of the song.
    watching: bool,
    /// Where to seek once the newly opened media starts playing.
    pending_seek: Option<u64>,
    /// Song position when the video started, to come back to if it fails.
    watch_from: u64,
    albums: Vec<waves_library::Album>,
    artists: Vec<waves_library::Artist>,
    videos: Vec<Track>,
    thumbnailing: Arc<AtomicBool>,
    /// Videos already tried, so one that can't be read isn't tried forever.
    thumbs_tried: Arc<Mutex<std::collections::HashSet<PathBuf>>>,
    playlists: Vec<Playlist>,
    /// The playlist shown on the playlist page.
    open_playlist: Option<i64>,
    /// A song waiting to go into a playlist that's being created.
    pending_add: Option<PathBuf>,
    eq_info: EqualizerInfo,
    eq: Equalizer,
    eq_on: bool,
    eq_preset: i32,
    devices: Vec<AudioDevice>,
    device: String,
    /// Settings changed at this time, to be saved once things settle.
    settings_dirty: Option<Instant>,
    media: Option<media_keys::MediaKeys>,
    audio_tracks: Vec<TrackInfo>,
    online_lyrics: bool,
    /// Online lyrics found on a worker thread: (song, text or None).
    lyrics_slot: LyricsSlot,
    subtitle_tracks: Vec<TrackInfo>,
    search: String,
    queue: Queue,
    lyrics: LyricsSync,
    last_state: PlaybackState,
    scanning: bool,
    /// A change came in while a scan was running: scan again after it.
    rescan_pending: bool,
    /// Watches the music folders; a change there starts a rescan.
    watcher: Option<waves_library::FolderWatcher>,
    /// The theme file chosen in Settings > Appearance, if any.
    theme_path: Option<PathBuf>,
    /// The last version of it that read cleanly.
    theme: Option<waves_theme::ThemeFile>,
    /// When the theme file was last changed and last looked at, so saving
    /// it in an editor shows the change at once.
    theme_mtime: Option<std::time::SystemTime>,
    theme_checked: Instant,
}

/// What a web lookup was for.
enum StreamFor {
    SongVideo(PathBuf),
    Link(String),
}

/// Where a worker thread leaves lyrics it found online: (song, text).
type LyricsSlot = Arc<Mutex<Option<(PathBuf, Option<String>)>>>;

/// Where a worker thread leaves a finished web lookup.
type StreamSlot = Arc<Mutex<Option<(StreamFor, Result<Stream, String>)>>>;

fn path_key(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Accent colours to choose from in Settings > Appearance.
const ACCENTS: [(u8, u8, u8); 8] = [
    (0x22, 0xD3, 0xEE), // cyan
    (0x34, 0xD3, 0x99), // emerald
    (0xA7, 0x8B, 0xFA), // violet
    (0xF4, 0x72, 0xB6), // pink
    (0xFB, 0x92, 0x3C), // orange
    (0x60, 0xA5, 0xFA), // blue
    (0xF8, 0x71, 0x71), // red
    (0xFA, 0xCC, 0x15), // yellow
];
const TEXT_SCALES: [f32; 3] = [0.9, 1.0, 1.15];

/// The sizes the theme editor shows, by theme-file key, with their labels.
const THEME_NUMBERS: [(&str, &str); 6] = [
    ("scale", "Text size"),
    ("lyrics-size", "Lyrics size"),
    ("radius", "Corners"),
    ("panel-radius", "Panel corners"),
    ("cover-radius", "Cover corners"),
    ("player-bar-height", "Player bar height"),
];

/// A dark cover tint made bright enough to use as the accent colour.
fn bright_accent(c: slint::Color) -> slint::Color {
    let (r, g, b) = (
        c.red() as f32 / 255.0,
        c.green() as f32 / 255.0,
        c.blue() as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 0.05 {
        return slint::Color::from_rgb_u8(0xD0, 0xD6, 0xDE);
    }
    // Stretch the channels so the strongest reaches about 95%, and lift the rest.
    let k = 0.95 / max;
    let lift = |v: f32| ((v * k) * 0.8 + 0.2).clamp(0.0, 1.0);
    slint::Color::from_rgb_f32(lift(r), lift(g), lift(b))
}

fn rgba(c: slint::Color) -> waves_theme::Rgba {
    waves_theme::Rgba {
        r: c.red(),
        g: c.green(),
        b: c.blue(),
        a: c.alpha(),
    }
}

fn color(c: waves_theme::Rgba) -> slint::Color {
    slint::Color::from_argb_u8(c.a, c.r, c.g, c.b)
}

/// What Settings shows under the theme list after reading a file.
fn theme_status(name: &str, warnings: &[String]) -> String {
    match warnings.len() {
        0 => format!("Using {name}. Save it in any text editor and Waves updates at once."),
        n => format!(
            "Using {name}, skipping {n} {}: {}",
            if n == 1 { "line" } else { "lines" },
            warnings.join("; ")
        ),
    }
}

/// Sets every value the window draws with.
fn push_palette(t: &Theme, p: &waves_theme::Palette) {
    t.set_light(p.light);
    t.set_cover_tint(p.cover_colours);
    t.set_accent(color(p.accent));
    t.set_on_accent(color(p.on_accent));
    t.set_base(color(p.base));
    t.set_background(color(p.background));
    t.set_sidebar(color(p.sidebar));
    t.set_surface(color(p.surface));
    t.set_surface_hover(color(p.surface_hover));
    t.set_surface_active(color(p.surface_active));
    t.set_player_bar(color(p.player_bar));
    t.set_border(color(p.border));
    t.set_text_primary(color(p.text_primary));
    t.set_text_secondary(color(p.text_secondary));
    t.set_text_muted(color(p.text_muted));
    t.set_scrim(color(p.scrim));
    t.set_placeholder_top(color(p.placeholder_top));
    t.set_placeholder_bottom(color(p.placeholder_bottom));
    t.set_lyric_current(color(p.lyric_current));
    t.set_lyric_sung(color(p.lyric_sung));
    t.set_lyric_past(color(p.lyric_past));
    t.set_lyric_upcoming(color(p.lyric_upcoming));
    t.set_font_family(p.font_family.clone().into());
    t.set_scale(p.scale);
    t.set_lyrics_size(p.lyrics_size);
    t.set_player_bar_height(p.player_bar_height);
    t.set_radius(p.radius);
    t.set_panel_radius(p.panel_radius);
    t.set_cover_radius(p.cover_radius);
}

/// The values on screen now, to write them out as a theme file.
fn read_palette(t: &Theme) -> waves_theme::Palette {
    waves_theme::Palette {
        light: t.get_light(),
        accent: rgba(t.get_accent()),
        on_accent: rgba(t.get_on_accent()),
        base: rgba(t.get_base()),
        background: rgba(t.get_background()),
        sidebar: rgba(t.get_sidebar()),
        surface: rgba(t.get_surface()),
        surface_hover: rgba(t.get_surface_hover()),
        surface_active: rgba(t.get_surface_active()),
        player_bar: rgba(t.get_player_bar()),
        border: rgba(t.get_border()),
        text_primary: rgba(t.get_text_primary()),
        text_secondary: rgba(t.get_text_secondary()),
        text_muted: rgba(t.get_text_muted()),
        scrim: rgba(t.get_scrim()),
        placeholder_top: rgba(t.get_placeholder_top()),
        placeholder_bottom: rgba(t.get_placeholder_bottom()),
        lyric_current: rgba(t.get_lyric_current()),
        lyric_sung: rgba(t.get_lyric_sung()),
        lyric_past: rgba(t.get_lyric_past()),
        lyric_upcoming: rgba(t.get_lyric_upcoming()),
        font_family: t.get_font_family().to_string(),
        scale: t.get_scale(),
        lyrics_size: t.get_lyrics_size(),
        radius: t.get_radius(),
        panel_radius: t.get_panel_radius(),
        cover_radius: t.get_cover_radius(),
        player_bar_height: t.get_player_bar_height(),
        cover_colours: t.get_cover_tint(),
    }
}

const DEFAULT_TINT: slint::Color = slint::Color::from_rgb_u8(40, 48, 64);

/// Opens the system file manager with the file selected.
fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }
}

/// Opens a folder in the system file manager.
fn open_folder(dir: &Path) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    let _ = std::process::Command::new(program).arg(dir).spawn();
}

fn library_error(ui: &AppWindow, e: impl std::fmt::Display) {
    ui.set_status_message(format!("{e}").into());
}

impl App {
    fn reload_library(&mut self, ui: &AppWindow) {
        let filter = TrackFilter {
            search: (!self.search.trim().is_empty()).then(|| self.search.clone()),
            sort: Sort::Artist,
            ..Default::default()
        };
        match self.lib.tracks(&filter) {
            Ok(tracks) => {
                let total: u64 = tracks.iter().map(|t| t.duration_ms).sum();
                ui.set_songs_summary(
                    format!("{} songs · {}", tracks.len(), format_duration(total)).into(),
                );
                self.songs.set_tracks(tracks);
            }
            Err(e) => library_error(ui, e),
        }
        self.albums = self.lib.albums(None).unwrap_or_default();
        self.artists = self.lib.artists().unwrap_or_default();
        let albums: Vec<CardRow> = self
            .albums
            .iter()
            .map(|a| album_card(&self.images, a))
            .collect();
        let artists: Vec<CardRow> = self
            .artists
            .iter()
            .map(|a| artist_card(&self.images, a))
            .collect();
        ui.set_album_cards(ModelRc::new(VecModel::from(albums)));
        ui.set_artist_cards(ModelRc::new(VecModel::from(artists)));
        self.reload_videos(ui);
        let count = self.lib.track_count().unwrap_or(0);
        ui.set_library_empty(
            count == 0 && self.lib.folders().map(|f| f.is_empty()).unwrap_or(true),
        );
        let folders: Vec<SharedString> = self
            .lib
            .folders()
            .unwrap_or_default()
            .iter()
            .map(|f| f.to_string_lossy().into_owned().into())
            .collect();
        ui.set_folders(ModelRc::new(VecModel::from(folders)));
        self.reload_playlists(ui);
        self.songs
            .set_playing(self.queue.current().map(|t| t.path.as_path()));
    }

    // --- cards: library panel, home page, search ---------------------------

    fn card_for(&self, kind: &str, key: &str) -> Option<CardRow> {
        match kind {
            "album" => self
                .albums
                .iter()
                .find(|a| album_key(a) == key)
                .map(|a| album_card(&self.images, a)),
            "artist" => self
                .artists
                .iter()
                .find(|a| a.name == key)
                .map(|a| artist_card(&self.images, a)),
            "playlist" => {
                let id: i64 = key.parse().ok()?;
                self.playlists
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| playlist_card(&self.images, p))
            }
            "liked" => Some(liked_card(self.liked.borrow().len())),
            _ => None,
        }
    }

    fn tracks_for(&self, kind: &str, key: &str) -> Vec<Track> {
        match kind {
            "album" => self
                .albums
                .iter()
                .find(|a| album_key(a) == key)
                .map(|a| {
                    let f = TrackFilter {
                        album: Some((a.name.clone(), a.artist.clone())),
                        ..Default::default()
                    };
                    self.lib.tracks(&f).unwrap_or_default()
                })
                .unwrap_or_default(),
            "artist" => {
                let f = TrackFilter {
                    artist: Some(key.to_string()),
                    sort: Sort::Album,
                    ..Default::default()
                };
                self.lib.tracks(&f).unwrap_or_default()
            }
            "playlist" => key
                .parse()
                .ok()
                .map(|id| self.lib.playlist_tracks(id).unwrap_or_default())
                .unwrap_or_default(),
            "liked" => self.lib.liked_tracks().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The library panel's list, for the chosen filter.
    fn reload_library_panel(&self, ui: &AppWindow) {
        let f = self.library_filter.as_str();
        let mut items = Vec::new();
        if f == "all" || f == "playlists" {
            items.push(liked_card(self.liked.borrow().len()));
            items.extend(
                self.playlists
                    .iter()
                    .map(|p| playlist_card(&self.images, p)),
            );
        }
        if f == "all" || f == "albums" {
            items.extend(self.albums.iter().map(|a| album_card(&self.images, a)));
        }
        if f == "all" || f == "artists" {
            items.extend(self.artists.iter().map(|a| artist_card(&self.images, a)));
        }
        ui.set_library_items(ModelRc::new(VecModel::from(items)));
    }

    /// The home page: greeting, quick picks, what was played lately.
    fn reload_home(&self, ui: &AppWindow) {
        use chrono::Timelike;
        let hour = chrono::Local::now().hour();
        ui.set_greeting(
            match hour {
                5..=11 => "Good morning",
                12..=16 => "Good afternoon",
                _ => "Good evening",
            }
            .into(),
        );
        let recents: Vec<CardRow> = self
            .lib
            .recents(12)
            .unwrap_or_default()
            .iter()
            .filter_map(|(k, key)| self.card_for(k, key))
            .collect();
        // Quick picks: Liked Songs, then recent things, then playlists and albums.
        let mut quick = vec![liked_card(self.liked.borrow().len())];
        let fill = recents
            .iter()
            .cloned()
            .chain(
                self.playlists
                    .iter()
                    .map(|p| playlist_card(&self.images, p)),
            )
            .chain(self.albums.iter().map(|a| album_card(&self.images, a)));
        for c in fill {
            if quick.len() >= 8 {
                break;
            }
            if !quick.iter().any(|q| q.kind == c.kind && q.key == c.key) {
                quick.push(c);
            }
        }
        let empty = self.lib.track_count().unwrap_or(0) == 0;
        ui.set_quick_picks(ModelRc::new(VecModel::from(if empty {
            Vec::new()
        } else {
            quick
        })));
        ui.set_home_recent(ModelRc::new(VecModel::from(recents)));
        let pls: Vec<CardRow> = self
            .playlists
            .iter()
            .map(|p| playlist_card(&self.images, p))
            .collect();
        ui.set_home_playlists(ModelRc::new(VecModel::from(pls)));
    }

    fn open_card(&mut self, ui: &AppWindow, kind: &str, key: &str) {
        match kind {
            "album" => {
                if let Some(a) = self.albums.iter().find(|a| album_key(a) == key).cloned() {
                    self.open_album(ui, a);
                }
            }
            "artist" => {
                if let Some(a) = self.artists.iter().find(|a| a.name == key).cloned() {
                    self.open_artist(ui, a);
                }
            }
            "playlist" => {
                if let Ok(id) = key.parse() {
                    self.show_playlist(ui, id);
                }
            }
            "liked" => self.show_liked(ui),
            _ => {}
        }
    }

    fn play_card(&mut self, ui: &AppWindow, kind: &str, key: &str) {
        let tracks = self.tracks_for(kind, key);
        if tracks.is_empty() {
            return;
        }
        let _ = self.lib.touch_recent(kind, key);
        self.play_list(ui, tracks, 0);
    }

    fn show_liked(&mut self, ui: &AppWindow) {
        let tracks = self.lib.liked_tracks().unwrap_or_default();
        let subtitle = format!(
            "{} {} · {}",
            tracks.len(),
            if tracks.len() == 1 { "song" } else { "songs" },
            format_duration(tracks.iter().map(|t| t.duration_ms).sum())
        );
        self.show_detail(
            ui,
            ("liked", "liked"),
            "PLAYLIST",
            "Liked Songs".into(),
            subtitle,
            tracks,
            None,
        );
        ui.set_detail_tint(slint::Color::from_rgb_u8(70, 60, 140));
        ui.set_page("liked".into());
    }

    fn toggle_like(&mut self, ui: &AppWindow, path: &Path) {
        let now = !self.liked.borrow().contains(path);
        if self.lib.set_liked(path, now).is_err() {
            return;
        }
        if now {
            self.liked.borrow_mut().insert(path.to_path_buf());
        } else {
            self.liked.borrow_mut().remove(path);
        }
        for m in [
            &self.songs,
            &self.detail,
            &self.upcoming,
            &self.search_results,
        ] {
            m.song_changed(path);
        }
        if self.queue.current().is_some_and(|t| t.path == path) {
            ui.set_track_liked(now);
        }
        if ui.get_page() == "liked" {
            self.show_liked(ui);
        }
        self.reload_library_panel(ui);
        self.toast(
            ui,
            if now {
                "Added to Liked Songs"
            } else {
                "Removed from Liked Songs"
            },
        );
    }

    fn global_search(&self, ui: &AppWindow, text: &str) {
        let q = text.trim().to_lowercase();
        if q.is_empty() {
            self.search_results.set_tracks(Vec::new());
            ui.set_search_albums(ModelRc::default());
            ui.set_search_artists(ModelRc::default());
            return;
        }
        let f = TrackFilter {
            search: Some(q.clone()),
            sort: Sort::Title,
            ..Default::default()
        };
        let mut songs = self.lib.tracks(&f).unwrap_or_default();
        songs.truncate(6);
        self.search_results.set_tracks(songs);
        self.search_results
            .set_playing(self.queue.current().map(|t| t.path.as_path()));
        let albums: Vec<CardRow> = self
            .albums
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q))
            .take(12)
            .map(|a| album_card(&self.images, a))
            .collect();
        let artists: Vec<CardRow> = self
            .artists
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&q))
            .take(12)
            .map(|a| artist_card(&self.images, a))
            .collect();
        ui.set_search_albums(ModelRc::new(VecModel::from(albums)));
        ui.set_search_artists(ModelRc::new(VecModel::from(artists)));
    }

    #[allow(clippy::too_many_arguments)]
    fn show_detail(
        &mut self,
        ui: &AppWindow,
        ctx: (&str, &str),
        kind: &str,
        title: String,
        subtitle: String,
        tracks: Vec<Track>,
        cover: Option<PathBuf>,
    ) {
        self.detail_ctx = Some((ctx.0.to_string(), ctx.1.to_string()));
        ui.set_detail_key(format!("{}:{}", ctx.0, ctx.1).into());
        let image = self.images.get(cover.as_deref());
        ui.set_detail_kind(kind.into());
        ui.set_detail_title(title.into());
        ui.set_detail_subtitle(subtitle.into());
        ui.set_detail_has_cover(image.is_some());
        ui.set_detail_cover(image.unwrap_or_default());
        ui.set_detail_tint(self.tint(cover.as_deref()));
        self.detail.set_tracks(tracks);
        self.detail
            .set_playing(self.queue.current().map(|t| t.path.as_path()));
    }

    fn reload_videos(&mut self, ui: &AppWindow) {
        let filter = TrackFilter {
            videos: true,
            sort: Sort::Title,
            ..Default::default()
        };
        self.videos = self.lib.tracks(&filter).unwrap_or_default();
        let rows: Vec<VideoRow> = self
            .videos
            .iter()
            .map(|v| {
                let thumb = self.images.get(v.cover.as_deref());
                VideoRow {
                    title: v.display_title().into(),
                    duration: format_duration(v.duration_ms).into(),
                    has_thumb: thumb.is_some(),
                    thumb: thumb.unwrap_or_default(),
                }
            })
            .collect();
        ui.set_videos(ModelRc::new(VecModel::from(rows)));
    }

    /// Makes thumbnails for videos that have none, on a worker thread with
    /// its own silent player. The Videos page refreshes as they appear.
    fn start_thumbnails(&self, ui: &AppWindow) {
        if self.thumbnailing.swap(true, Ordering::AcqRel) {
            return;
        }
        let busy = self.thumbnailing.clone();
        let tried = self.thumbs_tried.clone();
        let db = self.paths.database.clone();
        let covers = self.paths.covers.clone();
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let work = || -> Option<()> {
                let lib = Library::open(&db).ok()?;
                let todo: Vec<PathBuf> = {
                    let mut tried = tried.lock().unwrap();
                    lib.videos_without_thumbnail()
                        .ok()?
                        .into_iter()
                        .filter(|p| tried.insert(p.clone()))
                        .collect()
                };
                if todo.is_empty() {
                    return Some(());
                }
                let mut grabber = waves_player::FrameGrabber::new().ok()?;
                for (n, video) in todo.iter().enumerate() {
                    let frame = grabber.grab(video);
                    if grabber.duration_ms() > 0 {
                        let _ = lib.set_duration_if_unknown(video, grabber.duration_ms());
                    }
                    let Some(frame) = frame else { continue };
                    let file = waves_library::thumbnail_path(&covers, video);
                    if waves_library::save_thumbnail(&frame.rgba, frame.width, frame.height, &file)
                    {
                        let _ = lib.set_cover(video, &file);
                    }
                    if n % 4 == 3 || n + 1 == todo.len() {
                        let weak = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = weak.upgrade() {
                                ui.invoke_thumbnails_updated_internal();
                            }
                        });
                    }
                }
                Some(())
            };
            work();
            busy.store(false, Ordering::Release);
        });
    }

    fn reload_playlists(&mut self, ui: &AppWindow) {
        self.playlists = self.lib.playlists().unwrap_or_default();
        let names: Vec<SharedString> = self
            .playlists
            .iter()
            .map(|p| p.name.clone().into())
            .collect();
        ui.set_playlist_names(ModelRc::new(VecModel::from(names)));
        let current = self
            .open_playlist
            .and_then(|id| self.playlists.iter().position(|p| p.id == id));
        ui.set_current_playlist(current.map(|i| i as i32).unwrap_or(-1));
        self.reload_library_panel(ui);
        self.reload_home(ui);
    }

    fn show_playlist(&mut self, ui: &AppWindow, id: i64) {
        self.open_playlist = Some(id);
        self.reload_playlists(ui);
        let Some(pl) = self.playlists.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let tracks = self.lib.playlist_tracks(id).unwrap_or_default();
        let subtitle = format!(
            "{} {} · {}",
            tracks.len(),
            if tracks.len() == 1 { "song" } else { "songs" },
            format_duration(tracks.iter().map(|t| t.duration_ms).sum())
        );
        self.show_detail(
            ui,
            ("playlist", &id.to_string()),
            "PLAYLIST",
            pl.name.clone(),
            subtitle,
            tracks,
            pl.cover.clone(),
        );
        ui.set_page("playlist".into());
    }

    /// Re-reads the open playlist after a change, if it's on screen.
    fn refresh_open_playlist(&mut self, ui: &AppWindow) {
        self.reload_playlists(ui);
        if ui.get_page() == "playlist" {
            if let Some(id) = self.open_playlist {
                self.show_playlist(ui, id);
            }
        }
    }

    fn add_to_playlist(&mut self, ui: &AppWindow, id: i64, paths: &[PathBuf]) {
        match self.lib.add_to_playlist(id, paths) {
            Ok(()) => {
                let name = self
                    .playlists
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                self.refresh_open_playlist(ui);
                let what = if paths.len() == 1 {
                    "Added".to_string()
                } else {
                    format!("Added {} songs", paths.len())
                };
                self.toast(ui, format!("{what} to {name}"));
            }
            Err(e) => library_error(ui, e),
        }
    }

    /// The name dialog was confirmed.
    fn name_entered(&mut self, ui: &AppWindow, name: &str) {
        let kind = ui.get_name_dialog();
        ui.set_name_dialog(SharedString::new());
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        match kind.as_str() {
            "rename" => {
                if let Some(id) = self.open_playlist {
                    let _ = self.lib.rename_playlist(id, name);
                    self.show_playlist(ui, id);
                }
            }
            "new" | "save-queue" => match self.lib.create_playlist(name) {
                Ok(id) => {
                    self.reload_playlists(ui);
                    let paths: Vec<PathBuf> = if kind == "save-queue" {
                        self.queue
                            .current()
                            .into_iter()
                            .cloned()
                            .chain(self.queue.upcoming())
                            .map(|t| t.path)
                            .collect()
                    } else {
                        self.pending_add.take().into_iter().collect()
                    };
                    if paths.is_empty() {
                        self.show_playlist(ui, id);
                    } else {
                        self.add_to_playlist(ui, id, &paths);
                    }
                }
                Err(e) => library_error(ui, e),
            },
            _ => {}
        }
        self.pending_add = None;
    }

    /// Lyrics for a song without an .lrc file: from the cache of earlier
    /// online finds, or looked up on LRCLIB in the background.
    fn cached_or_fetch_lyrics(&mut self, ui: &AppWindow, track: &Track) -> LyricsSync {
        if is_web_link(&path_key(&track.path)) || track.is_video || track.title.is_empty() {
            return LyricsSync::default();
        }
        let found = waves_library::lyrics_cache_path(&self.paths.lyrics, &track.path, true);
        if let Some(l) = std::fs::read_to_string(&found)
            .ok()
            .and_then(|t| LyricsSync::from_text(&t))
        {
            return l;
        }
        let none = waves_library::lyrics_cache_path(&self.paths.lyrics, &track.path, false);
        // Look again a week after finding nothing: LRCLIB keeps growing.
        let recently_missing = std::fs::metadata(&none)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(7 * 24 * 3600));
        if !self.online_lyrics || recently_missing {
            return LyricsSync::default();
        }
        ui.set_lyrics_status("Looking for lyrics online…".into());
        let slot = self.lyrics_slot.clone();
        let weak = ui.as_weak();
        let (artist, title, album, dur, song) = (
            track.display_artist(),
            track.title.clone(),
            track.album.clone(),
            track.duration_ms,
            track.path.clone(),
        );
        std::thread::spawn(move || {
            let text = match waves_online::lrclib::find(&artist, &title, &album, dur) {
                Ok(Some(l)) => {
                    let text = l.text().map(str::to_string);
                    if let Some(t) = &text {
                        let _ = std::fs::write(&found, t);
                    }
                    text
                }
                Ok(None) => {
                    let _ = std::fs::write(&none, b"");
                    None
                }
                Err(_) => None, // offline: try again next time
            };
            *slot.lock().unwrap() = Some((song, text));
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_lyrics_ready_internal();
                }
            });
        });
        LyricsSync::default()
    }

    fn lyrics_ready(&mut self, ui: &AppWindow) {
        let Some((song, text)) = self.lyrics_slot.lock().unwrap().take() else {
            return;
        };
        if self.queue.current().map(|t| &t.path) != Some(&song) {
            return;
        }
        ui.set_lyrics_status(SharedString::new());
        if let Some(l) = text.as_deref().and_then(LyricsSync::from_text) {
            self.lyrics = l;
            self.restore_lyrics_offset(ui, &song);
            self.show_lyrics(ui);
        }
    }

    /// Puts back the timing the listener chose for this song's lyrics.
    fn restore_lyrics_offset(&mut self, ui: &AppWindow, song: &Path) {
        self.lyrics.user_offset_ms = self.lib.lyrics_offset(song).unwrap_or(0);
        ui.set_lyrics_offset_ms(self.lyrics.user_offset_ms as i32);
    }

    /// Moves the playing song's lyrics sooner (positive) or later by
    /// `delta_ms`, or back to the file's own timing when `delta_ms` is 0,
    /// and remembers it for the song.
    fn nudge_lyrics(&mut self, ui: &AppWindow, delta_ms: i64) {
        let Some(song) = self.queue.current().map(|t| t.path.clone()) else {
            return;
        };
        if !self.lyrics.lyrics.is_synced() {
            return;
        }
        let offset = nudged_offset(self.lyrics.user_offset_ms, delta_ms);
        self.lyrics.user_offset_ms = offset;
        ui.set_lyrics_offset_ms(offset as i32);
        if let Err(e) = self.lib.set_lyrics_offset(&song, offset) {
            wlog!("saving lyrics timing failed: {e}");
        }
    }

    fn show_lyrics(&self, ui: &AppWindow) {
        let rows: Vec<LyricRow> = self
            .lyrics
            .lyrics
            .lines
            .iter()
            .map(|l| LyricRow {
                text: l.text.clone().into(),
            })
            .collect();
        ui.set_lyrics(ModelRc::new(VecModel::from(rows)));
        ui.set_plain_lyrics(self.lyrics.plain.clone().unwrap_or_default().into());
        ui.set_current_line(-1);
        ui.set_current_lyric(SharedString::new());
    }

    fn tint(&mut self, cover: Option<&Path>) -> slint::Color {
        let Some(path) = cover else {
            return DEFAULT_TINT;
        };
        *self.tints.entry(path.to_path_buf()).or_insert_with(|| {
            cover_tint(path)
                .map(|[r, g, b]| slint::Color::from_rgb_u8(r, g, b))
                .unwrap_or(DEFAULT_TINT)
        })
    }

    fn refresh_queue(&self) {
        self.upcoming.set_tracks(self.queue.upcoming());
    }

    fn open_album(&mut self, ui: &AppWindow, album: Album) {
        let filter = TrackFilter {
            album: Some((album.name.clone(), album.artist.clone())),
            ..Default::default()
        };
        let tracks = self.lib.tracks(&filter).unwrap_or_default();
        let total: u64 = tracks.iter().map(|t| t.duration_ms).sum();
        let year = if album.year > 0 {
            format!(" · {}", album.year)
        } else {
            String::new()
        };
        let subtitle = format!(
            "{}{} · {} songs · {}",
            album.artist,
            year,
            tracks.len(),
            format_duration(total)
        );
        self.show_detail(
            ui,
            ("album", &album_key(&album)),
            "ALBUM",
            album.name.clone(),
            subtitle,
            tracks,
            album.cover.clone(),
        );
        ui.set_page("album".into());
    }

    fn open_artist(&mut self, ui: &AppWindow, artist: waves_library::Artist) {
        let filter = TrackFilter {
            artist: Some(artist.name.clone()),
            sort: Sort::Album,
            ..Default::default()
        };
        let tracks = self.lib.tracks(&filter).unwrap_or_default();
        let subtitle = format!("{} albums · {} songs", artist.album_count, tracks.len());
        self.show_detail(
            ui,
            ("artist", &artist.name),
            "ARTIST",
            artist.name.clone(),
            subtitle,
            tracks,
            artist.cover.clone(),
        );
        ui.set_page("artist".into());
    }

    /// A right-click menu choice on a song in one of the lists.
    fn song_action(&mut self, ui: &AppWindow, list: &str, i: usize, action: &str) {
        let track = match list {
            "songs" => self.songs.track(i),
            "detail" => self.detail.track(i),
            "queue" => self.upcoming.track(i),
            "search" => self.search_results.track(i),
            _ => None,
        };
        let Some(track) = track else { return };
        match action {
            "play" => {
                // A song picked from search plays on its own.
                self.play_list(ui, vec![track], 0);
            }
            "like" => self.toggle_like(ui, &track.path),
            "play-next" | "add" => {
                let start = if action == "add" {
                    self.queue.add(track.clone())
                } else {
                    self.queue.play_next(track.clone())
                };
                if start {
                    self.play_current(ui);
                } else {
                    let msg = if action == "add" {
                        "Added to the queue"
                    } else {
                        "Plays next"
                    };
                    self.toast(ui, format!("{msg}: {}", track.display_title()));
                }
                self.refresh_queue();
            }
            "remove" if list == "queue" => {
                self.queue.remove_upcoming(i);
                self.refresh_queue();
            }
            "album" => {
                let owner = track.album_owner().to_string();
                let found = self
                    .albums
                    .iter()
                    .find(|a| {
                        a.name.eq_ignore_ascii_case(&track.album)
                            && a.artist.eq_ignore_ascii_case(&owner)
                    })
                    .cloned();
                match found {
                    Some(album) => self.open_album(ui, album),
                    None => {
                        ui.set_status_message("This song isn't on an album in your library".into())
                    }
                }
            }
            "artist" => {
                let owner = track.album_owner().to_string();
                match self
                    .artists
                    .iter()
                    .find(|a| a.name.eq_ignore_ascii_case(&owner))
                    .cloned()
                {
                    Some(artist) => self.open_artist(ui, artist),
                    None => ui.set_status_message("This artist isn't in your library".into()),
                }
            }
            "folder" => show_in_folder(&track.path),
            "new-pl" => {
                self.pending_add = Some(track.path.clone());
                ui.set_name_dialog_initial(SharedString::new());
                ui.set_name_dialog("new".into());
            }
            a if a.starts_with("pl:") => {
                let n: usize = a[3..].parse().unwrap_or(usize::MAX);
                if let Some(id) = self.playlists.get(n).map(|p| p.id) {
                    self.add_to_playlist(ui, id, std::slice::from_ref(&track.path));
                }
            }
            "pl-remove" | "pl-up" | "pl-down" if list == "detail" => {
                let Some(id) = self.open_playlist else { return };
                let _ = match action {
                    "pl-remove" => self.lib.remove_from_playlist(id, i),
                    "pl-up" if i > 0 => self.lib.move_in_playlist(id, i, i - 1),
                    "pl-down" => self.lib.move_in_playlist(id, i, i + 1),
                    _ => Ok(()),
                };
                self.refresh_open_playlist(ui);
            }
            _ => {}
        }
    }

    fn toast(&mut self, ui: &AppWindow, text: impl Into<SharedString>) {
        let text = text.into();
        wlog!("{text}");
        self.last_message = text.to_string();
        ui.set_status_message(text);
        self.toast_until = Some(Instant::now() + Duration::from_secs(4));
    }

    /// Runs yt-dlp off the UI thread; the answer comes back through
    /// `stream-ready-internal`.
    fn lookup(&mut self, ui: &AppWindow, target: String, what: StreamFor) {
        self.looking = true;
        ui.set_video_busy(true);
        let slot = self.stream_slot.clone();
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let result = waves_online::resolve(&target).map_err(|e| e.to_string());
            *slot.lock().unwrap() = Some((what, result));
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_stream_ready_internal();
                }
            });
        });
    }

    fn stream_ready(&mut self, ui: &AppWindow) {
        let Some((what, result)) = self.stream_slot.lock().unwrap().take() else {
            return;
        };
        self.looking = false;
        ui.set_video_busy(false);
        match &result {
            Ok(s) => wlog!(
                "lookup found \"{}\" (audio separate: {})",
                s.title,
                s.audio.is_some()
            ),
            Err(e) => wlog!("lookup failed: {e}"),
        }
        match (what, result) {
            (StreamFor::SongVideo(song), Ok(stream)) => {
                self.streams.insert(path_key(&song), stream);
                // Only if that song is still the one playing.
                if self.queue.current().is_some_and(|t| t.path == song) {
                    self.start_song_video(ui);
                }
            }
            (StreamFor::SongVideo(_), Err(e)) => {
                self.toast(ui, format!("Couldn't find the video: {e}"))
            }
            (StreamFor::Link(link), result) => {
                let track = match &result {
                    Ok(s) => Track {
                        title: if s.title.is_empty() {
                            link.clone()
                        } else {
                            s.title.clone()
                        },
                        artist: s.uploader.clone(),
                        duration_ms: s.duration_ms,
                        path: PathBuf::from(&link),
                        ..Default::default()
                    },
                    // Not something yt-dlp knows: libVLC may still play the address itself.
                    Err(_) => Track {
                        title: link.clone(),
                        path: PathBuf::from(&link),
                        ..Default::default()
                    },
                };
                if let Ok(s) = result {
                    self.streams.insert(link, s);
                }
                self.play_list(ui, vec![track], 0);
                ui.set_page("now".into());
            }
        }
    }

    /// Switches from the current song to its video, at the same moment.
    fn watch_video(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current().cloned() else {
            wlog!("watch video: nothing is playing");
            return;
        };
        if let Some(video) = self.local_video(&track.path) {
            wlog!("watch video: local file {}", video.display());
            let pos = self.engine.position_ms();
            match self.engine.open(&video) {
                Ok(()) => {
                    self.engine.play();
                    self.pending_seek = Some(pos);
                    self.set_watching(ui, true);
                    self.local_check = Some((Instant::now() + Duration::from_secs(4), video));
                }
                Err(e) => {
                    wlog!("watch video: couldn't open it: {e}");
                    self.not_videos.insert(video);
                    self.watch_video(ui);
                }
            }
        } else if self.streams.contains_key(&path_key(&track.path)) {
            wlog!("watch video: already found, starting it");
            self.start_song_video(ui);
        } else if self.looking {
            wlog!("watch video: a YouTube lookup is still running");
            self.toast(ui, "Still looking on YouTube…");
        } else {
            let query = waves_online::song_search(&track.display_artist(), &track.display_title());
            wlog!("watch video: looking up {query}");
            self.toast(ui, "Looking for the video on YouTube…");
            self.lookup(ui, query, StreamFor::SongVideo(track.path.clone()));
        }
    }

    /// The video file next to a song, unless it turned out to have no picture.
    fn local_video(&self, song: &Path) -> Option<PathBuf> {
        find_video(song).filter(|v| !self.not_videos.contains(v))
    }

    /// A local video that shows no picture after a few seconds isn't a real
    /// video: go back to the song and look on YouTube instead.
    fn check_local_video(&mut self, ui: &AppWindow) {
        let Some((when, video)) = self.local_check.clone() else {
            return;
        };
        if Instant::now() < when {
            return;
        }
        self.local_check = None;
        if !self.watching || self.engine.has_video() {
            return;
        }
        wlog!("watch video: {} has no picture", video.display());
        self.not_videos.insert(video);
        self.back_to_song(ui);
        ui.set_song_video(if self.has_ytdlp { "online" } else { "" }.into());
        if self.has_ytdlp {
            self.watch_video(ui);
        } else {
            self.toast(ui, "The video file next to this song has no picture");
        }
    }

    fn start_song_video(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current() else {
            return;
        };
        let Some(stream) = self.streams.get(&path_key(&track.path)).cloned() else {
            wlog!("start video: no stream for this song");
            return;
        };
        wlog!("start video: opening the stream");
        let pos = self.engine.position_ms();
        match self
            .engine
            .open_location(&stream.video, stream.audio.as_deref())
        {
            Ok(()) => {
                self.engine.play();
                self.pending_seek = Some(pos);
                self.set_watching(ui, true);
            }
            Err(e) => self.toast(ui, e.to_string()),
        }
    }

    fn back_to_song(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        let pos = match self.engine.position_ms() {
            0 => self.watch_from,
            p => p,
        };
        if self.engine.open(&track.path).is_ok() {
            self.engine.play();
            self.pending_seek = Some(pos);
        }
        self.set_watching(ui, false);
    }

    fn set_watching(&mut self, ui: &AppWindow, on: bool) {
        if on {
            self.watch_from = self.pending_seek.unwrap_or(0);
        }
        self.watching = on;
        ui.set_watching_video(on);
        self.last_state = PlaybackState::Opening;
    }

    fn open_link(&mut self, ui: &AppWindow, link: &str) {
        let link = link.trim().to_string();
        if !is_web_link(&link) {
            self.toast(
                ui,
                "That doesn't look like a web link (it should start with https://)",
            );
            return;
        }
        if self.has_ytdlp {
            self.toast(ui, "Opening the link…");
            self.lookup(ui, link.clone(), StreamFor::Link(link));
        } else {
            let track = Track {
                title: link.clone(),
                path: PathBuf::from(&link),
                ..Default::default()
            };
            self.play_list(ui, vec![track], 0);
            ui.set_page("now".into());
        }
    }

    fn set_fullscreen(&mut self, ui: &AppWindow, on: bool) {
        ui.window().set_fullscreen(on);
        ui.set_fullscreen(on);
        ui.set_controls_shown(true);
        self.last_pointer = Instant::now();
    }

    fn play_current(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        let key = path_key(&track.path);
        let opened = if is_web_link(&key) {
            match self.streams.get(&key) {
                Some(s) => self.engine.open_location(&s.video, s.audio.as_deref()),
                None => self.engine.open_location(&key, None),
            }
        } else {
            self.engine.open(&track.path)
        };
        self.watching = false;
        self.pending_seek = None;
        self.local_check = None;
        ui.set_watching_video(false);
        let song_video = if is_web_link(&key) {
            ""
        } else if self.local_video(&track.path).is_some() {
            "local"
        } else if self.has_ytdlp
            && waves_library::AUDIO_EXTENSIONS.iter().any(|e| {
                track
                    .path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case(e))
            })
        {
            "online"
        } else {
            ""
        };
        ui.set_song_video(song_video.into());
        match opened {
            Ok(()) => {
                self.engine.play();
                if !self.device.is_empty() {
                    self.engine.set_audio_device(&self.device);
                }
                self.engine.set_rate(ui.get_rate());
                ui.set_status_message(SharedString::new());
            }
            Err(e) => {
                ui.set_status_message(e.to_string().into());
                return;
            }
        }
        ui.set_has_track(true);
        ui.set_track_title(track.display_title().into());
        ui.set_track_artist(track.display_artist().into());
        ui.set_track_album(track.album.clone().into());
        let cover = self.images.get(track.cover.as_deref());
        ui.set_track_has_cover(cover.is_some());
        ui.set_track_cover(cover.unwrap_or_default());
        ui.set_tint(self.tint(track.cover.as_deref()));
        ui.set_track_liked(self.liked.borrow().contains(&track.path));
        self.search_results.set_playing(Some(&track.path));
        if self.accent_from_cover(ui) {
            self.apply_theme(ui);
        }
        if let Some(m) = &mut self.media {
            m.set_track(
                &track.display_title(),
                &track.display_artist(),
                &track.album,
                track.cover.as_deref(),
                track.duration_ms,
            );
        }

        ui.set_lyrics_status(SharedString::new());
        self.lyrics = match LyricsSync::load_sidecar(&track.path) {
            Some(l) => l,
            None => self.cached_or_fetch_lyrics(ui, &track),
        };
        self.restore_lyrics_offset(ui, &track.path);
        self.show_lyrics(ui);

        self.songs.set_playing(Some(&track.path));
        self.detail.set_playing(Some(&track.path));
        self.refresh_queue();
        self.last_state = PlaybackState::Opening;
    }

    fn play_list(&mut self, ui: &AppWindow, tracks: Vec<Track>, start: usize) {
        self.queue.set(tracks, start);
        self.play_current(ui);
    }

    /// Opens what came on the command line: files play, a web link opens
    /// like Open link….
    fn open_args(&mut self, ui: &AppWindow, items: &[PathBuf]) {
        let link = items
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .find(|s| is_web_link(s));
        let files: Vec<PathBuf> = items.iter().filter(|p| p.is_file()).cloned().collect();
        if let Some(link) = link {
            self.open_link(ui, &link);
        } else if !files.is_empty() {
            self.open_files(ui, &files);
            ui.set_page("now".into());
        }
    }

    fn open_files(&mut self, ui: &AppWindow, paths: &[PathBuf]) {
        let tracks: Vec<Track> = paths
            .iter()
            .map(|p| {
                self.lib
                    .track_by_path(p)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| waves_library::read_track(p))
            })
            .collect();
        self.play_list(ui, tracks, 0);
    }

    fn accent_from_cover(&self, ui: &AppWindow) -> bool {
        ui.get_accent_choice() as usize >= ACCENTS.len()
            || self.theme.as_ref().is_some_and(|t| t.accent_from_cover())
    }

    /// Turns the Appearance choices, and then the theme file over them,
    /// into the values everything draws with.
    fn apply_theme(&self, ui: &AppWindow) {
        let theme = ui.global::<Theme>();
        let cover = rgba(bright_accent(ui.get_tint()));
        let mut p = waves_theme::Palette::preset(waves_theme::Base::from_index(theme.get_mode()));
        let choice = ui.get_accent_choice().max(0) as usize;
        p.accent = match ACCENTS.get(choice) {
            Some(&(r, g, b)) => waves_theme::Rgba::rgb(r, g, b),
            None => cover,
        };
        p.scale = TEXT_SCALES[ui.get_text_size_choice().clamp(0, 2) as usize];
        if !theme.get_rounded() {
            p.square_corners();
        }
        p.cover_colours = theme.get_cover_colours();
        if let Some(file) = &self.theme {
            file.apply(&mut p, cover);
        } else {
            p.lyric_sung = p.accent;
        }
        push_palette(&theme, &p);
    }

    /// The theme files in the themes folder, by name.
    fn theme_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.paths.themes)
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        files
    }

    /// Fills the Theme file list in Settings: "None", then each file.
    fn refresh_theme_list(&self, ui: &AppWindow) {
        let files = self.theme_files();
        let names: Vec<SharedString> = std::iter::once("None".into())
            .chain(files.iter().map(|p| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into()
            }))
            .collect();
        let index = self
            .theme_path
            .as_ref()
            .and_then(|t| files.iter().position(|p| p == t))
            .map(|i| i as i32 + 1)
            .unwrap_or(0);
        ui.set_theme_files(ModelRc::new(VecModel::from(names)));
        ui.set_theme_file_index(index);
    }

    /// Reads the chosen theme file again. A file with a mistake in its
    /// syntax keeps the last good version showing, and says where.
    fn load_theme(&mut self, ui: &AppWindow) {
        let Some(path) = self.theme_path.clone() else {
            self.theme = None;
            self.theme_mtime = None;
            ui.set_theme_status(SharedString::new());
            return;
        };
        self.theme_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                ui.set_theme_status(format!("Couldn't read {name}: {e}").into());
                return;
            }
        };
        match waves_theme::ThemeFile::parse(&text) {
            Ok(t) => {
                let status = theme_status(&name, &t.warnings);
                self.theme = Some(t);
                ui.set_theme_status(status.into());
            }
            Err(e) => ui.set_theme_status(
                format!("{name}, {e}. Showing the last version that worked.").into(),
            ),
        }
    }

    /// Picks up a theme file saved in an editor; looks about once a second.
    fn check_theme_file(&mut self, ui: &AppWindow) {
        if self.theme_checked.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.theme_checked = Instant::now();
        let Some(path) = &self.theme_path else { return };
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if mtime != self.theme_mtime {
            self.load_theme(ui);
            self.apply_theme(ui);
        }
    }

    /// Writes the current look as a new theme file, chooses it and opens
    /// the themes folder, so it's ready to edit.
    fn new_theme_file(&mut self, ui: &AppWindow) {
        if let Some(path) = self.write_new_theme_file(ui) {
            show_in_folder(&path);
        }
    }

    /// Writes the current look into a new `my-theme*.toml`, chooses it and
    /// returns where it went.
    fn write_new_theme_file(&mut self, ui: &AppWindow) -> Option<PathBuf> {
        let theme = ui.global::<Theme>();
        let base = waves_theme::Base::from_index(theme.get_mode());
        let text = read_palette(&theme).to_theme_file(base);
        let _ = std::fs::create_dir_all(&self.paths.themes);
        let path = (1..)
            .map(|n| {
                self.paths.themes.join(if n == 1 {
                    "my-theme.toml".to_string()
                } else {
                    format!("my-theme-{n}.toml")
                })
            })
            .find(|p| !p.exists())
            .unwrap();
        if let Err(e) = std::fs::write(&path, text) {
            ui.set_theme_status(format!("Couldn't write the theme file: {e}").into());
            return None;
        }
        self.theme_path = Some(path.clone());
        self.load_theme(ui);
        self.refresh_theme_list(ui);
        self.apply_theme(ui);
        self.mark_settings();
        Some(path)
    }

    /// Opens the theme editor on the chosen theme file, making one from the
    /// current look when none is chosen.
    fn open_theme_editor(&mut self, ui: &AppWindow) {
        if self.theme_path.is_none() && self.write_new_theme_file(ui).is_none() {
            return;
        }
        self.refresh_theme_editor(ui);
        ui.set_page("theme".into());
    }

    /// Fills the editor from what's on screen now.
    fn refresh_theme_editor(&self, ui: &AppWindow) {
        let p = read_palette(&ui.global::<Theme>());
        let colors: Vec<ThemeColorRow> = waves_theme::COLOR_KEYS
            .iter()
            .map(|(key, note)| {
                let c = p.color(key).unwrap_or(waves_theme::Rgba::rgb(0, 0, 0));
                ThemeColorRow {
                    key: (*key).into(),
                    note: (*note).into(),
                    value: color(c),
                    hex: c.to_hex().into(),
                }
            })
            .collect();
        let numbers: Vec<ThemeNumberRow> = THEME_NUMBERS
            .iter()
            .filter_map(|(key, label)| {
                let (value, minimum, maximum) = p.number(key)?;
                Some(ThemeNumberRow {
                    key: (*key).into(),
                    label: (*label).into(),
                    value,
                    minimum,
                    maximum,
                })
            })
            .collect();
        ui.set_theme_colors(ModelRc::new(VecModel::from(colors)));
        ui.set_theme_numbers(ModelRc::new(VecModel::from(numbers)));
        ui.set_theme_font(p.font_family.into());
        ui.set_theme_accent_cover(self.theme.as_ref().is_some_and(|t| t.accent_from_cover()));
        ui.set_theme_editing_name(
            self.theme_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
    }

    /// One change from the editor: takes the look on screen, changes it,
    /// writes the whole theme file and shows it.
    /// `refresh` redraws the editor's lists; a slider being dragged passes
    /// false, so the list under it isn't rebuilt mid-drag.
    fn edit_theme(
        &mut self,
        ui: &AppWindow,
        refresh: bool,
        change: impl FnOnce(&mut waves_theme::Palette, &mut bool),
    ) {
        let Some(path) = self.theme_path.clone() else {
            return;
        };
        let theme = ui.global::<Theme>();
        let mut p = read_palette(&theme);
        let mut accent_cover = self.theme.as_ref().is_some_and(|t| t.accent_from_cover());
        change(&mut p, &mut accent_cover);
        let base = self
            .theme
            .as_ref()
            .and_then(|t| t.base)
            .unwrap_or(waves_theme::Base::from_index(theme.get_mode()));
        if let Err(e) = std::fs::write(&path, p.to_theme_file_opts(base, accent_cover)) {
            ui.set_theme_status(format!("Couldn't save the theme: {e}").into());
            return;
        }
        self.load_theme(ui);
        self.apply_theme(ui);
        if refresh {
            self.refresh_theme_editor(ui);
        }
    }

    fn mark_settings(&mut self) {
        self.settings_dirty = Some(Instant::now());
    }

    fn save_settings(&mut self, ui: &AppWindow) {
        self.settings_dirty = None;
        let repeat = match self.queue.repeat {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        };
        let bands: Vec<String> = self.eq.bands.iter().map(|b| format!("{b:.1}")).collect();
        let eq = format!(
            "{}|{:.1}|{}|{}",
            self.eq_on as u8,
            self.eq.preamp,
            bands.join(","),
            self.eq_preset
        );
        let pairs = [
            ("volume", format!("{:.0}", ui.get_volume())),
            ("shuffle", (self.queue.shuffle() as u8).to_string()),
            ("repeat", repeat.to_string()),
            ("equalizer", eq),
            ("audio_device", self.device.clone()),
            ("online_lyrics", (self.online_lyrics as u8).to_string()),
            ("theme_mode", ui.global::<Theme>().get_mode().to_string()),
            ("accent", ui.get_accent_choice().to_string()),
            ("text_size", ui.get_text_size_choice().to_string()),
            (
                "rounded",
                (ui.global::<Theme>().get_rounded() as u8).to_string(),
            ),
            (
                "cover_colours",
                (ui.global::<Theme>().get_cover_colours() as u8).to_string(),
            ),
            ("right_panel", (ui.get_right_panel() as u8).to_string()),
            (
                "theme_file",
                self.theme_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
        ];
        let _ = self.lib.transaction(|lib| {
            for (k, v) in &pairs {
                lib.set_setting(k, v)?;
            }
            Ok(())
        });
    }

    /// Restores volume, shuffle, repeat, equalizer and output from last time.
    fn load_settings(&mut self, ui: &AppWindow) {
        let saved: HashMap<&str, String> = [
            "volume",
            "shuffle",
            "repeat",
            "equalizer",
            "audio_device",
            "online_lyrics",
            "theme_mode",
            "accent",
            "text_size",
            "rounded",
            "cover_colours",
            "right_panel",
            "theme_file",
        ]
        .into_iter()
        .filter_map(|k| self.lib.setting(k).ok().flatten().map(|v| (k, v)))
        .collect();
        let get = |k: &str| saved.get(k).cloned();
        let volume = get("volume")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(80.0)
            .clamp(0.0, 100.0);
        ui.set_volume(volume);
        self.engine.set_volume(volume.round() as u32);
        self.queue
            .set_shuffle(get("shuffle").as_deref() == Some("1"));
        self.queue.repeat = match get("repeat").as_deref() {
            Some("all") => Repeat::All,
            Some("one") => Repeat::One,
            _ => Repeat::Off,
        };
        self.sync_ui_flags(ui);

        self.eq_info = self.engine.equalizer_info();
        let n = self.eq_info.band_hz.len();
        self.eq = Equalizer {
            preamp: 0.0,
            bands: vec![0.0; n],
        };
        if let Some(saved) = get("equalizer") {
            let parts: Vec<&str> = saved.split('|').collect();
            if parts.len() == 4 {
                self.eq_on = parts[0] == "1";
                self.eq.preamp = parts[1].parse().unwrap_or(0.0);
                let bands: Vec<f32> = parts[2].split(',').filter_map(|b| b.parse().ok()).collect();
                if bands.len() == n {
                    self.eq.bands = bands;
                }
                self.eq_preset = parts[3].parse().unwrap_or(-1);
            }
        }
        // "Custom" first: what the sliders show after you move one.
        let names: Vec<SharedString> = std::iter::once("Custom".into())
            .chain(
                self.eq_info
                    .presets
                    .iter()
                    .map(|(name, _)| name.clone().into()),
            )
            .collect();
        let labels: Vec<SharedString> = self
            .eq_info
            .band_hz
            .iter()
            .map(|&hz| {
                if hz >= 1000.0 {
                    format!("{}K", (hz / 1000.0).round())
                } else {
                    format!("{}", hz.round())
                }
                .into()
            })
            .collect();
        ui.set_eq_presets(ModelRc::new(VecModel::from(names)));
        ui.set_eq_band_labels(ModelRc::new(VecModel::from(labels)));
        ui.set_eq_enabled(self.eq_on);
        ui.set_eq_preset_index(self.eq_preset + 1);
        self.show_eq(ui);
        self.apply_eq();

        let accents: Vec<slint::Color> = ACCENTS
            .iter()
            .map(|&(r, g, b)| slint::Color::from_rgb_u8(r, g, b))
            .collect();
        ui.set_accent_colours(ModelRc::new(VecModel::from(accents)));
        let theme = ui.global::<Theme>();
        theme.set_mode(
            get("theme_mode")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
                .clamp(0, 2),
        );
        theme.set_rounded(get("rounded").as_deref() != Some("0"));
        theme.set_cover_colours(get("cover_colours").as_deref() != Some("0"));
        ui.set_accent_choice(
            get("accent")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
                .clamp(0, ACCENTS.len() as i32),
        );
        ui.set_text_size_choice(
            get("text_size")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1)
                .clamp(0, 2),
        );
        ui.set_right_panel(get("right_panel").as_deref() != Some("0"));
        self.theme_path = get("theme_file")
            .filter(|n| !n.is_empty())
            .map(|n| self.paths.themes.join(n))
            .filter(|p| p.is_file());
        self.load_theme(ui);
        self.refresh_theme_list(ui);
        self.apply_theme(ui);
        self.online_lyrics = get("online_lyrics").as_deref() != Some("0");
        ui.set_online_lyrics(self.online_lyrics);
        self.device = get("audio_device").unwrap_or_default();
        self.refresh_devices(ui);
    }

    fn show_eq(&self, ui: &AppWindow) {
        ui.set_eq_preamp(self.eq.preamp);
        ui.set_eq_values(ModelRc::new(VecModel::from(self.eq.bands.clone())));
    }

    fn apply_eq(&mut self) {
        let eq = self.eq_on.then(|| self.eq.clone());
        self.engine.set_equalizer(eq.as_ref());
    }

    fn refresh_devices(&mut self, ui: &AppWindow) {
        self.devices = self.engine.audio_devices();
        let names: Vec<SharedString> = self.devices.iter().map(|d| d.name.clone().into()).collect();
        ui.set_audio_devices(ModelRc::new(VecModel::from(names)));
        let index = self
            .devices
            .iter()
            .position(|d| d.id == self.device)
            .unwrap_or(0);
        ui.set_audio_device_index(index as i32);
    }

    /// Fills the options panel with the tracks of what's playing.
    fn refresh_tracks(&mut self, ui: &AppWindow) {
        self.audio_tracks = self.engine.audio_tracks();
        self.subtitle_tracks = self.engine.subtitle_tracks();
        let names = |v: &[TrackInfo]| -> ModelRc<SharedString> {
            ModelRc::new(VecModel::from(
                v.iter()
                    .map(|t| SharedString::from(t.name.as_str()))
                    .collect::<Vec<_>>(),
            ))
        };
        ui.set_audio_tracks(names(&self.audio_tracks));
        ui.set_subtitle_tracks(names(&self.subtitle_tracks));
        let cur = self.engine.audio_track();
        ui.set_audio_track_index(
            self.audio_tracks
                .iter()
                .position(|t| t.id == cur)
                .map(|i| i as i32)
                .unwrap_or(-1),
        );
        let cur = self.engine.subtitle_track();
        ui.set_subtitle_track_index(
            self.subtitle_tracks
                .iter()
                .position(|t| t.id == cur)
                .map(|i| i as i32)
                .unwrap_or(-1),
        );
    }

    fn sync_ui_flags(&self, ui: &AppWindow) {
        ui.set_shuffle(self.queue.shuffle());
        ui.set_repeat_mode(match self.queue.repeat {
            Repeat::Off => 0,
            Repeat::All => 1,
            Repeat::One => 2,
        });
    }
}

/// Scans the music folders on a background thread, then refreshes the UI.
fn start_scan(app: &Rc<RefCell<App>>, ui: &AppWindow) {
    let mut a = app.borrow_mut();
    if a.scanning {
        a.rescan_pending = true;
        return;
    }
    let folders = a.lib.folders().unwrap_or_default();
    if folders.is_empty() {
        return;
    }
    a.scanning = true;
    ui.set_scan_status("Scanning your music…".into());
    let db = a.paths.database.clone();
    let covers = a.paths.covers.clone();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = Library::open(&db).and_then(|lib| {
            waves_library::scan(&lib, &folders, &covers, |seen| {
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_scan_status(format!("Scanning your music… {seen} files").into());
                    }
                });
            })
        });
        let message = match result {
            Ok(r) => format!("{} songs", r.total),
            Err(e) => format!("Scan failed: {e}"),
        };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_scan_status(message.into());
                ui.invoke_rescan_finished_internal();
            }
        });
    });
}

/// The lyrics timing after a nudge: 0 resets, otherwise added and kept
/// within ten seconds either way.
fn nudged_offset(current: i64, delta_ms: i64) -> i64 {
    if delta_ms == 0 {
        0
    } else {
        (current + delta_ms).clamp(-10_000, 10_000)
    }
}

/// Watches the music folders (again, after they change), so files added,
/// changed or removed outside Waves are picked up by a rescan once things
/// have been quiet for a couple of seconds.
fn watch_music_folders(app: &Rc<RefCell<App>>, ui: &AppWindow) {
    let mut a = app.borrow_mut();
    a.watcher = None;
    let folders = a.lib.folders().unwrap_or_default();
    if folders.is_empty() {
        return;
    }
    let weak = ui.as_weak();
    match waves_library::watch_folders(&folders, Duration::from_secs(2), move || {
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_rescan());
    }) {
        Ok(w) => a.watcher = Some(w),
        // Not fatal: Rescan still works by hand.
        Err(e) => wlog!("folder watch failed: {e}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --smoke-test <seconds>: run, then quit and report (used by CI).
    let smoke_secs: Option<u64> = args
        .iter()
        .position(|a| a == "--smoke-test")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok());
    // Files to play, and web links (a YouTube link opens like Open link…).
    let files: Vec<PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with("--") && (Path::new(a).is_file() || is_web_link(a)))
        .map(PathBuf::from)
        .collect();

    // A Waves window is already open: give it the files and stop here.
    let single = smoke_secs.is_none() && !args.iter().any(|a| a == "--new-window");
    if single && single_instance::hand_over(&files) {
        return Ok(());
    }

    let ui = AppWindow::new()?;
    let engine = VlcEngine::new()?;
    ui.set_engine_version(engine.version().into());

    let paths = Paths::default_for_user();
    if let Some(dir) = paths.database.parent() {
        log::init(dir);
    }
    wlog!("Waves {} started", env!("CARGO_PKG_VERSION"));
    let lib = Library::open(&paths.database)?;
    let images = Rc::new(ImageCache::default());
    let liked = Rc::new(RefCell::new(lib.liked_paths().unwrap_or_default()));
    let songs = SongModel::new(images.clone(), liked.clone());
    let detail = SongModel::new(images.clone(), liked.clone());
    let upcoming = SongModel::new(images.clone(), liked.clone());
    let search_results = SongModel::new(images.clone(), liked.clone());
    ui.set_search_songs(ModelRc::from(
        search_results.clone() as Rc<dyn Model<Data = SongRow>>
    ));
    ui.set_upcoming(ModelRc::from(
        upcoming.clone() as Rc<dyn Model<Data = SongRow>>
    ));
    ui.set_songs(ModelRc::from(songs.clone() as Rc<dyn Model<Data = SongRow>>));
    ui.set_detail_songs(ModelRc::from(
        detail.clone() as Rc<dyn Model<Data = SongRow>>
    ));

    let app = Rc::new(RefCell::new(App {
        engine,
        lib,
        paths,
        images,
        songs,
        detail,
        search_results,
        liked,
        detail_ctx: None,
        library_filter: "all".into(),
        upcoming,
        tints: HashMap::new(),
        last_pointer: Instant::now(),
        toast_until: None,
        last_message: String::new(),
        has_ytdlp: waves_online::find_ytdlp().is_some(),
        streams: HashMap::new(),
        stream_slot: Arc::default(),
        looking: false,
        not_videos: Default::default(),
        local_check: None,
        watching: false,
        pending_seek: None,
        watch_from: 0,
        albums: Vec::new(),
        artists: Vec::new(),
        videos: Vec::new(),
        thumbnailing: Arc::default(),
        thumbs_tried: Arc::default(),
        playlists: Vec::new(),
        open_playlist: None,
        pending_add: None,
        eq_info: EqualizerInfo::default(),
        eq: Equalizer {
            preamp: 0.0,
            bands: Vec::new(),
        },
        eq_on: false,
        eq_preset: -1,
        devices: Vec::new(),
        device: String::new(),
        settings_dirty: None,
        media: None,
        audio_tracks: Vec::new(),
        online_lyrics: true,
        lyrics_slot: Arc::default(),
        subtitle_tracks: Vec::new(),
        search: String::new(),
        queue: Queue::default(),
        lyrics: LyricsSync::default(),
        last_state: PlaybackState::Idle,
        scanning: false,
        rescan_pending: false,
        watcher: None,
        theme_path: None,
        theme: None,
        theme_mtime: None,
        theme_checked: Instant::now(),
    }));
    app.borrow_mut().reload_library(&ui);

    // Video frames: engine thread -> UI thread, coalesced to the newest one.
    let frames_seen = Arc::new(AtomicU64::new(0));
    {
        let weak = ui.as_weak();
        let slot: Arc<Mutex<Option<VideoFrame>>> = Arc::default();
        let pending = Arc::new(AtomicBool::new(false));
        let frames_seen = frames_seen.clone();
        app.borrow_mut()
            .engine
            .set_video_sink(Box::new(move |frame: VideoFrame| {
                frames_seen.fetch_add(1, Ordering::Relaxed);
                *slot.lock().unwrap() = Some(frame);
                if pending.swap(true, Ordering::AcqRel) {
                    return;
                }
                let (slot, pending, weak) = (slot.clone(), pending.clone(), weak.clone());
                let _ = slint::invoke_from_event_loop(move || {
                    pending.store(false, Ordering::Release);
                    let frame = slot.lock().unwrap().take();
                    if let (Some(ui), Some(f)) = (weak.upgrade(), frame) {
                        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                            &f.rgba, f.width, f.height,
                        );
                        ui.set_video_frame(Image::from_rgba8(buffer));
                    }
                });
            }));
    }

    // --- callbacks ------------------------------------------------------
    macro_rules! with_app {
        ($ui:ident, $app:ident, $body:expr) => {{
            let app = app.clone();
            let weak = ui.as_weak();
            move || {
                if let Some($ui) = weak.upgrade() {
                    let mut $app = app.borrow_mut();
                    $body
                }
            }
        }};
    }

    ui.on_navigate({
        let app = app.clone();
        let weak = ui.as_weak();
        move |page| {
            if let Some(ui) = weak.upgrade() {
                if page == "settings" {
                    app.borrow_mut().refresh_devices(&ui);
                }
                if page == "home" {
                    app.borrow().reload_home(&ui);
                }
                ui.set_page(page);
            }
        }
    });
    ui.on_search_changed({
        let app = app.clone();
        let weak = ui.as_weak();
        move |text| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                a.search = text.to_string();
                a.reload_library(&ui);
            }
        }
    });
    ui.on_play_songs({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                let tracks = a.songs.tracks();
                a.play_list(&ui, tracks, i.max(0) as usize);
            }
        }
    });
    ui.on_shuffle_songs(with_app!(ui, a, {
        let tracks = a.songs.tracks();
        a.queue.set_shuffled(tracks);
        a.play_current(&ui);
        a.sync_ui_flags(&ui);
    }));
    ui.on_play_detail({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                let tracks = a.detail.tracks();
                if let Some((kind, key)) = a.detail_ctx.clone() {
                    let _ = a.lib.touch_recent(&kind, &key);
                }
                a.play_list(&ui, tracks, i.max(0) as usize);
            }
        }
    });
    ui.on_shuffle_detail(with_app!(ui, a, {
        let tracks = a.detail.tracks();
        a.queue.set_shuffled(tracks);
        a.play_current(&ui);
        a.sync_ui_flags(&ui);
    }));
    ui.on_open_card({
        let app = app.clone();
        let weak = ui.as_weak();
        move |kind, key| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().open_card(&ui, &kind, &key);
            }
        }
    });
    ui.on_play_card({
        let app = app.clone();
        let weak = ui.as_weak();
        move |kind, key| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().play_card(&ui, &kind, &key);
            }
        }
    });
    ui.on_library_filter_changed({
        let app = app.clone();
        let weak = ui.as_weak();
        move |f| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                a.library_filter = f.to_string();
                a.reload_library_panel(&ui);
            }
        }
    });
    ui.on_global_search({
        let app = app.clone();
        let weak = ui.as_weak();
        move |text| {
            if let Some(ui) = weak.upgrade() {
                app.borrow().global_search(&ui, &text);
            }
        }
    });
    ui.on_toggle_like(with_app!(ui, a, {
        if let Some(path) = a.queue.current().map(|t| t.path.clone()) {
            a.toggle_like(&ui, &path);
        }
    }));
    ui.on_appearance_changed(with_app!(ui, a, {
        a.apply_theme(&ui);
        a.mark_settings();
    }));
    ui.on_thumbnails_updated_internal(with_app!(ui, a, {
        a.images.clear();
        a.reload_videos(&ui);
    }));
    ui.on_play_video({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                let videos = a.videos.clone();
                a.play_list(&ui, videos, i.max(0) as usize);
                ui.set_page("now".into());
            }
        }
    });
    ui.on_song_action({
        let app = app.clone();
        let weak = ui.as_weak();
        move |list, i, action| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut()
                    .song_action(&ui, &list, i.max(0) as usize, &action);
            }
        }
    });
    ui.on_queue_jump({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                if a.queue.jump(i.max(0) as usize).is_some() {
                    a.play_current(&ui);
                }
            }
        }
    });
    ui.on_queue_clear(with_app!(ui, a, {
        a.queue.clear_upcoming();
        a.refresh_queue();
        let _ = &ui;
    }));
    ui.on_toggle_fullscreen(with_app!(ui, a, {
        let on = !ui.get_fullscreen();
        if on && ui.get_has_video() {
            ui.set_page("now".into());
            ui.set_video_hidden(false);
        }
        a.set_fullscreen(&ui, on);
    }));
    ui.on_exit_fullscreen(with_app!(ui, a, {
        if ui.get_fullscreen() {
            a.set_fullscreen(&ui, false);
        }
    }));
    ui.on_pointer_moved(with_app!(ui, a, {
        a.last_pointer = Instant::now();
        if !ui.get_controls_shown() {
            ui.set_controls_shown(true);
        }
    }));
    ui.on_name_entered({
        let app = app.clone();
        let weak = ui.as_weak();
        move |name| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().name_entered(&ui, &name);
            }
        }
    });
    ui.on_delete_playlist(with_app!(ui, a, {
        if let Some(id) = a.open_playlist.take() {
            let _ = a.lib.delete_playlist(id);
            a.reload_playlists(&ui);
            ui.set_page("home".into());
        }
    }));
    ui.on_watch_video(with_app!(ui, a, {
        wlog!("video button pressed");
        a.watch_video(&ui);
    }));
    ui.on_back_to_song(with_app!(ui, a, {
        a.back_to_song(&ui);
    }));
    ui.on_stream_ready_internal(with_app!(ui, a, {
        a.stream_ready(&ui);
    }));
    ui.on_open_link({
        let app = app.clone();
        let weak = ui.as_weak();
        move |link| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().open_link(&ui, &link);
            }
        }
    });
    ui.on_update_ytdlp({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_ytdlp_status("Updating yt-dlp…".into());
            }
            let weak = weak.clone();
            std::thread::spawn(move || {
                let text = match waves_online::update_ytdlp() {
                    Ok(line) => format!(
                        "{line}. Version {}.",
                        waves_online::ytdlp_version().unwrap_or_default()
                    ),
                    Err(e) => format!("Couldn't update yt-dlp: {e}"),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_ytdlp_status(text.into());
                    }
                });
            });
        }
    });
    ui.on_options_opened(with_app!(ui, a, {
        a.refresh_tracks(&ui);
    }));
    ui.on_rate_chosen({
        let app = app.clone();
        move |r| app.borrow_mut().engine.set_rate(r)
    });
    ui.on_audio_track_chosen({
        let app = app.clone();
        move |i| {
            let mut a = app.borrow_mut();
            if let Some(id) = a.audio_tracks.get(i as usize).map(|t| t.id) {
                a.engine.set_audio_track(id);
            }
        }
    });
    ui.on_subtitle_track_chosen({
        let app = app.clone();
        move |i| {
            let mut a = app.borrow_mut();
            if let Some(id) = a.subtitle_tracks.get(i as usize).map(|t| t.id) {
                a.engine.set_subtitle_track(id);
            }
        }
    });
    ui.on_load_subtitle({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            let start = app
                .borrow()
                .queue
                .current()
                .and_then(|t| t.path.parent().map(Path::to_path_buf));
            let mut dialog = rfd::FileDialog::new()
                .set_title("Choose a subtitle file")
                .add_filter(
                    "Subtitles",
                    &["srt", "ass", "ssa", "vtt", "sub", "idx", "smi"],
                );
            if let Some(dir) = start.filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            let Some(path) = dialog.pick_file() else {
                return;
            };
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                match a.engine.add_subtitle_file(&path) {
                    Ok(()) => {
                        a.toast(&ui, "Subtitles loaded");
                        // libVLC adds the track a moment later.
                        let weak = ui.as_weak();
                        let app = app.clone();
                        slint::Timer::single_shot(Duration::from_millis(700), move || {
                            if let Some(ui) = weak.upgrade() {
                                app.borrow_mut().refresh_tracks(&ui);
                            }
                        });
                    }
                    Err(e) => a.toast(&ui, e.to_string()),
                }
            }
        }
    });
    ui.on_lyrics_ready_internal(with_app!(ui, a, {
        a.lyrics_ready(&ui);
    }));
    ui.on_online_lyrics_toggled({
        let app = app.clone();
        move |on| {
            let mut a = app.borrow_mut();
            a.online_lyrics = on;
            a.mark_settings();
        }
    });
    ui.on_media_key({
        let app = app.clone();
        let weak = ui.as_weak();
        move |key| {
            let Some(ui) = weak.upgrade() else { return };
            let playing = ui.get_playing();
            match key.as_str() {
                "play" if !playing => ui.invoke_toggle_play(),
                "pause" if playing => ui.invoke_toggle_play(),
                "toggle" => ui.invoke_toggle_play(),
                "next" => ui.invoke_next(),
                "previous" => ui.invoke_previous(),
                k => {
                    if let Some(ms) = k
                        .strip_prefix("seek-by:")
                        .and_then(|v| v.parse::<i32>().ok())
                    {
                        ui.invoke_seek_by(ms);
                    } else if let Some(ms) = k
                        .strip_prefix("seek-to:")
                        .and_then(|v| v.parse::<u64>().ok())
                    {
                        app.borrow_mut().engine.seek(ms);
                    }
                }
            }
        }
    });
    ui.on_seek_by({
        let app = app.clone();
        move |delta| {
            let mut a = app.borrow_mut();
            let pos = a.engine.position_ms() as i64 + delta as i64;
            a.engine.seek(pos.max(0) as u64);
        }
    });
    ui.on_volume_by({
        let app = app.clone();
        let weak = ui.as_weak();
        move |delta| {
            if let Some(ui) = weak.upgrade() {
                let v = (ui.get_volume() + delta as f32).clamp(0.0, 100.0);
                ui.set_volume(v);
                let mut a = app.borrow_mut();
                a.engine.set_volume(v.round() as u32);
                a.mark_settings();
            }
        }
    });
    ui.on_add_folder({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            let Some(folder) = rfd::FileDialog::new()
                .set_title("Choose your music folder")
                .pick_folder()
            else {
                return;
            };
            if let Some(ui) = weak.upgrade() {
                {
                    let a = app.borrow();
                    let mut folders = a.lib.folders().unwrap_or_default();
                    if !folders.contains(&folder) {
                        folders.push(folder);
                        if let Err(e) = a.lib.set_folders(&folders) {
                            library_error(&ui, e);
                        }
                    }
                }
                app.borrow_mut().reload_library(&ui);
                start_scan(&app, &ui);
                watch_music_folders(&app, &ui);
            }
        }
    });
    ui.on_remove_folder({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let a = app.borrow();
                    let mut folders = a.lib.folders().unwrap_or_default();
                    if (i as usize) < folders.len() {
                        folders.remove(i as usize);
                        let _ = a.lib.set_folders(&folders);
                    }
                }
                start_scan(&app, &ui);
                app.borrow_mut().reload_library(&ui);
                watch_music_folders(&app, &ui);
            }
        }
    });
    ui.on_rescan({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                start_scan(&app, &ui);
            }
        }
    });
    ui.on_rescan_finished_internal({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let again = {
                    let mut a = app.borrow_mut();
                    a.scanning = false;
                    a.images.clear();
                    a.reload_library(&ui);
                    a.start_thumbnails(&ui);
                    std::mem::take(&mut a.rescan_pending)
                };
                if again {
                    start_scan(&app, &ui);
                }
            }
        }
    });
    ui.on_toggle_play(with_app!(ui, a, {
        if a.queue.current().is_none() {
            let tracks = a.songs.tracks();
            if !tracks.is_empty() {
                a.play_list(&ui, tracks, 0);
            }
        } else if matches!(
            a.engine.state(),
            PlaybackState::Ended | PlaybackState::Stopped | PlaybackState::Idle
        ) {
            a.play_current(&ui);
        } else {
            a.engine.toggle();
        }
    }));
    ui.on_next(with_app!(ui, a, {
        if a.queue.advance(true).is_some() {
            a.play_current(&ui);
        }
    }));
    ui.on_previous(with_app!(ui, a, {
        if a.engine.position_ms() > 3000 {
            a.engine.seek(0);
        } else if a.queue.back().is_some() {
            a.play_current(&ui);
        } else {
            a.engine.seek(0);
        }
    }));
    ui.on_seek({
        let app = app.clone();
        move |ms| app.borrow_mut().engine.seek(ms.max(0.0) as u64)
    });
    ui.on_toggle_shuffle(with_app!(ui, a, {
        let on = !a.queue.shuffle();
        a.queue.set_shuffle(on);
        a.refresh_queue();
        a.sync_ui_flags(&ui);
        a.mark_settings();
    }));
    ui.on_cycle_repeat(with_app!(ui, a, {
        a.queue.repeat = a.queue.repeat.next();
        a.sync_ui_flags(&ui);
        a.mark_settings();
    }));
    ui.on_volume_changed({
        let app = app.clone();
        move |v| {
            let mut a = app.borrow_mut();
            a.engine.set_volume(v.round() as u32);
            a.mark_settings();
        }
    });
    ui.on_eq_toggled({
        let app = app.clone();
        move |on| {
            let mut a = app.borrow_mut();
            a.eq_on = on;
            a.apply_eq();
            a.mark_settings();
        }
    });
    ui.on_eq_preset_chosen({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let mut a = app.borrow_mut();
            let preset = i - 1;
            if let Some((_, values)) = usize::try_from(preset)
                .ok()
                .and_then(|p| a.eq_info.presets.get(p).cloned())
            {
                a.eq = values;
                a.eq_preset = preset;
                a.show_eq(&ui);
                a.apply_eq();
                a.mark_settings();
            }
        }
    });
    ui.on_eq_band_changed({
        let app = app.clone();
        let weak = ui.as_weak();
        move |band, value| {
            let Some(ui) = weak.upgrade() else { return };
            let mut a = app.borrow_mut();
            if let Some(b) = a.eq.bands.get_mut(band as usize) {
                *b = value;
            }
            // Moving a band makes it a custom setting.
            a.eq_preset = -1;
            ui.set_eq_preset_index(0);
            a.apply_eq();
            a.mark_settings();
        }
    });
    ui.on_eq_preamp_changed({
        let app = app.clone();
        move |value| {
            let mut a = app.borrow_mut();
            a.eq.preamp = value;
            a.apply_eq();
            a.mark_settings();
        }
    });
    ui.on_audio_device_chosen({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let mut a = app.borrow_mut();
            if let Some(d) = a.devices.get(i as usize).cloned() {
                a.device = d.id.clone();
                a.engine.set_audio_device(&d.id);
                a.mark_settings();
                a.toast(&ui, format!("Sound goes to {}", d.name));
            }
        }
    });
    ui.on_theme_file_chosen(with_app!(ui, a, {
        let i = ui.get_theme_file_index();
        let files = a.theme_files();
        a.theme_path = (i > 0)
            .then(|| files.get(i as usize - 1).cloned())
            .flatten();
        a.load_theme(&ui);
        a.apply_theme(&ui);
        a.mark_settings();
    }));
    ui.on_new_theme_file(with_app!(ui, a, {
        a.new_theme_file(&ui);
    }));
    ui.on_open_theme_editor(with_app!(ui, a, {
        a.open_theme_editor(&ui);
    }));
    ui.on_theme_color_edited({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i, text| {
            let Some(ui) = weak.upgrade() else { return };
            let Some(&(key, _)) = waves_theme::COLOR_KEYS.get(i as usize) else {
                return;
            };
            let mut a = app.borrow_mut();
            match waves_theme::Rgba::parse(&text) {
                Some(c) => a.edit_theme(&ui, true, |p, _| {
                    p.set_color(key, c);
                }),
                None => {
                    ui.set_theme_status(
                        format!("{key}: \"{text}\" isn't a colour like #22d3ee").into(),
                    );
                    a.refresh_theme_editor(&ui);
                }
            }
        }
    });
    ui.on_theme_number_edited({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i, value| {
            let Some(ui) = weak.upgrade() else { return };
            let Some(&(key, _)) = THEME_NUMBERS.get(i as usize) else {
                return;
            };
            app.borrow_mut().edit_theme(&ui, false, |p, _| {
                p.set_number(key, value);
            });
        }
    });
    ui.on_theme_font_edited({
        let app = app.clone();
        let weak = ui.as_weak();
        move |family| {
            let Some(ui) = weak.upgrade() else { return };
            app.borrow_mut()
                .edit_theme(&ui, true, |p, _| p.font_family = family.trim().to_string());
        }
    });
    ui.on_theme_flag_edited({
        let app = app.clone();
        let weak = ui.as_weak();
        move |flag, on| {
            let Some(ui) = weak.upgrade() else { return };
            app.borrow_mut()
                .edit_theme(&ui, true, |p, cover| match flag.as_str() {
                    "accent-cover" => *cover = on,
                    "cover-colours" => p.cover_colours = on,
                    "light-controls" => p.light = on,
                    _ => {}
                });
        }
    });
    ui.on_open_themes_folder({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let a = app.borrow();
                let _ = std::fs::create_dir_all(&a.paths.themes);
                a.refresh_theme_list(&ui);
                match &a.theme_path {
                    Some(p) => show_in_folder(p),
                    None => open_folder(&a.paths.themes),
                }
            }
        }
    });
    ui.on_nudge_lyrics({
        let app = app.clone();
        let weak = ui.as_weak();
        move |delta| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().nudge_lyrics(&ui, delta as i64);
            }
        }
    });
    ui.on_lyric_clicked({
        let app = app.clone();
        move |i| {
            let mut a = app.borrow_mut();
            if let Some(t) = a.lyrics.time_of(i as usize) {
                a.engine.seek(t);
            }
        }
    });
    ui.on_open_file({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Media", MEDIA_EXTENSIONS)
                .add_filter("All files", &["*"])
                .pick_files();
            if let (Some(paths), Some(ui)) = (picked, weak.upgrade()) {
                app.borrow_mut().open_files(&ui, &paths);
            }
        }
    });

    app.borrow_mut().load_settings(&ui);
    app.borrow_mut().open_args(&ui, &files);
    if let Ok(page) = std::env::var("WAVES_START_PAGE") {
        ui.set_page(page.into());
    }
    start_scan(&app, &ui);
    watch_music_folders(&app, &ui);
    {
        // yt-dlp takes a moment to start, so ask for its version off the UI thread.
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let text = match waves_online::ytdlp_version() {
                Some(v) => format!("Waves finds song videos on YouTube with yt-dlp, version {v}. If videos stop being found, update it."),
                None => "yt-dlp wasn't found, so Waves can't look for videos on YouTube. It comes with the Windows download, next to Waves.exe.".to_string(),
            };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_ytdlp_status(text.into());
                }
            });
        });
    }

    // Poll the engine for the clock and state; lyrics follow the player's time.
    let timer = slint::Timer::default();
    {
        let app = app.clone();
        let weak = ui.as_weak();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(50),
            move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut a = app.borrow_mut();
                let pos = a.engine.position_ms();
                let dur = a
                    .engine
                    .duration_ms()
                    .max(a.queue.current().map(|t| t.duration_ms).unwrap_or(0));
                let state = a.engine.state();
                ui.set_position_ms(pos as f32);
                ui.set_duration_ms(dur as f32);
                ui.set_position_text(format_duration(pos).into());
                ui.set_duration_text(format_duration(dur).into());
                let playing = matches!(state, PlaybackState::Playing | PlaybackState::Opening);
                ui.set_playing(playing);
                if let Some(m) = &mut a.media {
                    m.set_playing(playing, pos);
                }
                if a.settings_dirty
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(600))
                {
                    a.save_settings(&ui);
                }
                a.check_theme_file(&ui);
                if a.toast_until.is_some_and(|t| Instant::now() > t) {
                    a.toast_until = None;
                    ui.set_status_message(SharedString::new());
                }
                if state == PlaybackState::Playing {
                    if let Some(t) = a.pending_seek.take() {
                        a.engine.seek(t);
                    }
                }
                let has_video = a.engine.has_video();
                if has_video && !ui.get_has_video() {
                    // A video just started: bring it to the front.
                    ui.set_page("now".into());
                    ui.set_video_hidden(false);
                }
                ui.set_has_video(has_video);
                if ui.get_fullscreen() {
                    if !has_video && !matches!(state, PlaybackState::Opening) {
                        a.set_fullscreen(&ui, false);
                    } else if ui.get_controls_shown()
                        && matches!(state, PlaybackState::Playing)
                        && a.last_pointer.elapsed() > Duration::from_millis(2500)
                    {
                        ui.set_controls_shown(false);
                    }
                }
                if let Some(changed) = a.lyrics.update(pos) {
                    ui.set_current_line(changed.map(|i| i as i32).unwrap_or(-1));
                    let text = changed
                        .and_then(|i| a.lyrics.lyrics.lines.get(i))
                        .map(|l| l.text.trim().to_string())
                        .unwrap_or_default();
                    ui.set_current_lyric(if text == "♪" { String::new() } else { text }.into());
                }
                // Recompute after the line moved, so a new line starts unsung.
                let sung = a.lyrics.sung(pos).unwrap_or_default();
                if ui.get_current_sung().as_str() != sung {
                    ui.set_current_sung(sung.into());
                }
                a.check_local_video(&ui);
                // Go on to the next song when one ends (or can't be played).
                if state != a.last_state {
                    a.last_state = state;
                    // A song's video that won't play: carry on with the song.
                    if a.watching && state == PlaybackState::Error {
                        a.back_to_song(&ui);
                        a.toast(&ui, "The video couldn't be played, so the song carries on");
                        return;
                    }
                    if matches!(state, PlaybackState::Ended | PlaybackState::Error)
                        && a.queue.advance(false).is_some()
                    {
                        a.play_current(&ui);
                    }
                }
            },
        );
    }

    if single {
        let weak = ui.as_weak();
        single_instance::listen(move |files| {
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    let list: Vec<SharedString> = files
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned().into())
                        .collect();
                    ui.invoke_open_paths_internal(ModelRc::new(VecModel::from(list)));
                }
            });
        });
    }
    ui.on_open_paths_internal({
        let app = app.clone();
        let weak = ui.as_weak();
        move |list| {
            let Some(ui) = weak.upgrade() else { return };
            let files: Vec<PathBuf> = list.iter().map(|s| PathBuf::from(s.as_str())).collect();
            app.borrow_mut().open_args(&ui, &files);
            // Bring the window forward.
            let _ = ui.show();
        }
    });

    // Media keys need the window on screen first.
    let media_timer = slint::Timer::default();
    {
        let app = app.clone();
        let weak = ui.as_weak();
        media_timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(300),
            move || {
                if let Some(ui) = weak.upgrade() {
                    app.borrow_mut().media = media_keys::MediaKeys::new(&ui);
                }
            },
        );
    }

    // WAVES_TEST_WATCH_VIDEO=<seconds>: press "Watch the video" after that
    // long, the same as the button (for checking YouTube from a console).
    let _watch_timer = std::env::var("WAVES_TEST_WATCH_VIDEO")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .map(|secs| {
            let t = slint::Timer::default();
            let weak = ui.as_weak();
            t.start(
                slint::TimerMode::SingleShot,
                Duration::from_secs(secs),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.invoke_watch_video();
                    }
                },
            );
            t
        });

    let _quit_timer = smoke_secs.map(|secs| {
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::SingleShot,
            Duration::from_secs(secs),
            || {
                let _ = slint::quit_event_loop();
            },
        );
        t
    });

    ui.run()?;
    if app.borrow().settings_dirty.is_some() {
        app.borrow_mut().save_settings(&ui);
    }

    if smoke_secs.is_some() {
        let a = app.borrow();
        let report = format!(
            "smoke-test: engine=libVLC {} frames={} position_ms={} lyric_line={:?} library_songs={} video={} message={:?}",
            a.engine.version(),
            frames_seen.load(Ordering::Relaxed),
            a.engine.position_ms(),
            a.lyrics.current(),
            a.songs.len(),
            a.engine.has_video(),
            a.last_message
        );
        println!("{report}");
        if let Ok(path) = std::env::var("WAVES_SMOKE_OUT") {
            let _ = std::fs::write(path, &report);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::nudged_offset;

    #[test]
    fn lyrics_nudge_adds_resets_and_stays_in_range() {
        assert_eq!(nudged_offset(0, 500), 500);
        assert_eq!(nudged_offset(500, -1000), -500);
        assert_eq!(nudged_offset(-500, 0), 0);
        assert_eq!(nudged_offset(9_800, 500), 10_000);
        assert_eq!(nudged_offset(-9_800, -500), -10_000);
    }
}
