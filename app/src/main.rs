//! Waves desktop app: Slint UI over the Waves library and playback engine.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod models;
mod queue;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use waves_library::{cover_tint, find_video, format_duration, Album, Library, Paths, Sort, Track, TrackFilter};
use waves_online::{is_web_link, Stream};
use waves_lyrics::LyricsSync;
use waves_player::{MediaEngine, PlaybackState, VideoFrame, VlcEngine};

use models::{album_row, artist_row, ImageCache, SongModel};
use queue::{Queue, Repeat};

slint::include_modules!();

const MEDIA_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "ogg", "opus", "wav", "wma", "mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "mpg", "ts",
];

struct App {
    engine: VlcEngine,
    lib: Library,
    paths: Paths,
    images: Rc<ImageCache>,
    songs: Rc<SongModel>,
    detail: Rc<SongModel>,
    upcoming: Rc<SongModel>,
    tints: HashMap<PathBuf, slint::Color>,
    last_pointer: Instant,
    toast_until: Option<Instant>,
    has_ytdlp: bool,
    /// Web streams found for links and for songs' videos, by link or song path.
    streams: HashMap<String, Stream>,
    /// A web lookup that finished on a worker thread, waiting for the UI thread.
    stream_slot: StreamSlot,
    looking: bool,
    /// Playing the current song's video instead of the song.
    watching: bool,
    /// Where to seek once the newly opened media starts playing.
    pending_seek: Option<u64>,
    /// Song position when the video started, to come back to if it fails.
    watch_from: u64,
    albums: Vec<waves_library::Album>,
    artists: Vec<waves_library::Artist>,
    search: String,
    queue: Queue,
    lyrics: LyricsSync,
    last_state: PlaybackState,
    scanning: bool,
}

/// What a web lookup was for.
enum StreamFor {
    SongVideo(PathBuf),
    Link(String),
}

/// Where a worker thread leaves a finished web lookup.
type StreamSlot = Arc<Mutex<Option<(StreamFor, Result<Stream, String>)>>>;

fn path_key(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

const DEFAULT_TINT: slint::Color = slint::Color::from_rgb_u8(40, 48, 64);

/// Opens the system file manager with the file selected.
fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }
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
                ui.set_songs_summary(format!("{} songs · {}", tracks.len(), format_duration(total)).into());
                self.songs.set_tracks(tracks);
            }
            Err(e) => library_error(ui, e),
        }
        self.albums = self.lib.albums(None).unwrap_or_default();
        self.artists = self.lib.artists().unwrap_or_default();
        let albums: Vec<AlbumRow> = self.albums.iter().map(|a| album_row(&self.images, a)).collect();
        let artists: Vec<ArtistRow> = self.artists.iter().map(|a| artist_row(&self.images, a)).collect();
        ui.set_albums(ModelRc::new(VecModel::from(albums)));
        ui.set_artists(ModelRc::new(VecModel::from(artists)));
        let count = self.lib.track_count().unwrap_or(0);
        ui.set_library_empty(count == 0 && self.lib.folders().map(|f| f.is_empty()).unwrap_or(true));
        let folders: Vec<SharedString> =
            self.lib.folders().unwrap_or_default().iter().map(|f| f.to_string_lossy().into_owned().into()).collect();
        ui.set_folders(ModelRc::new(VecModel::from(folders)));
        self.songs.set_playing(self.queue.current().map(|t| t.path.as_path()));
    }

    fn show_detail(&mut self, ui: &AppWindow, kind: &str, title: String, subtitle: String, tracks: Vec<Track>, cover: Option<PathBuf>) {
        let image = self.images.get(cover.as_deref());
        ui.set_detail_kind(kind.into());
        ui.set_detail_title(title.into());
        ui.set_detail_subtitle(subtitle.into());
        ui.set_detail_has_cover(image.is_some());
        ui.set_detail_cover(image.unwrap_or_default());
        ui.set_detail_tint(self.tint(cover.as_deref()));
        self.detail.set_tracks(tracks);
        self.detail.set_playing(self.queue.current().map(|t| t.path.as_path()));
    }

    fn tint(&mut self, cover: Option<&Path>) -> slint::Color {
        let Some(path) = cover else { return DEFAULT_TINT };
        *self.tints.entry(path.to_path_buf()).or_insert_with(|| {
            cover_tint(path).map(|[r, g, b]| slint::Color::from_rgb_u8(r, g, b)).unwrap_or(DEFAULT_TINT)
        })
    }

    fn refresh_queue(&self) {
        self.upcoming.set_tracks(self.queue.upcoming());
    }

    fn open_album(&mut self, ui: &AppWindow, album: Album) {
        let filter = TrackFilter { album: Some((album.name.clone(), album.artist.clone())), ..Default::default() };
        let tracks = self.lib.tracks(&filter).unwrap_or_default();
        let total: u64 = tracks.iter().map(|t| t.duration_ms).sum();
        let year = if album.year > 0 { format!(" · {}", album.year) } else { String::new() };
        let subtitle = format!("{}{} · {} songs · {}", album.artist, year, tracks.len(), format_duration(total));
        self.show_detail(ui, "ALBUM", album.name.clone(), subtitle, tracks, album.cover.clone());
        ui.set_page("album".into());
    }

    fn open_artist(&mut self, ui: &AppWindow, artist: waves_library::Artist) {
        let filter = TrackFilter { artist: Some(artist.name.clone()), sort: Sort::Album, ..Default::default() };
        let tracks = self.lib.tracks(&filter).unwrap_or_default();
        let subtitle = format!("{} albums · {} songs", artist.album_count, tracks.len());
        self.show_detail(ui, "ARTIST", artist.name.clone(), subtitle, tracks, artist.cover.clone());
        ui.set_page("artist".into());
    }

    /// A right-click menu choice on a song in one of the lists.
    fn song_action(&mut self, ui: &AppWindow, list: &str, i: usize, action: &str) {
        let track = match list {
            "songs" => self.songs.track(i),
            "detail" => self.detail.track(i),
            "queue" => self.upcoming.track(i),
            _ => None,
        };
        let Some(track) = track else { return };
        match action {
            "play-next" | "add" => {
                let start = if action == "add" { self.queue.add(track.clone()) } else { self.queue.play_next(track.clone()) };
                if start {
                    self.play_current(ui);
                } else {
                    let msg = if action == "add" { "Added to the queue" } else { "Plays next" };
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
                    .find(|a| a.name.eq_ignore_ascii_case(&track.album) && a.artist.eq_ignore_ascii_case(&owner))
                    .cloned();
                match found {
                    Some(album) => self.open_album(ui, album),
                    None => ui.set_status_message("This song isn't on an album in your library".into()),
                }
            }
            "artist" => {
                let owner = track.album_owner().to_string();
                match self.artists.iter().find(|a| a.name.eq_ignore_ascii_case(&owner)).cloned() {
                    Some(artist) => self.open_artist(ui, artist),
                    None => ui.set_status_message("This artist isn't in your library".into()),
                }
            }
            "folder" => show_in_folder(&track.path),
            _ => {}
        }
    }

    fn toast(&mut self, ui: &AppWindow, text: impl Into<SharedString>) {
        ui.set_status_message(text.into());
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
        let Some((what, result)) = self.stream_slot.lock().unwrap().take() else { return };
        self.looking = false;
        ui.set_video_busy(false);
        match (what, result) {
            (StreamFor::SongVideo(song), Ok(stream)) => {
                self.streams.insert(path_key(&song), stream);
                // Only if that song is still the one playing.
                if self.queue.current().is_some_and(|t| t.path == song) {
                    self.start_song_video(ui);
                }
            }
            (StreamFor::SongVideo(_), Err(e)) => self.toast(ui, format!("Couldn't find the video: {e}")),
            (StreamFor::Link(link), result) => {
                let track = match &result {
                    Ok(s) => Track {
                        title: if s.title.is_empty() { link.clone() } else { s.title.clone() },
                        artist: s.uploader.clone(),
                        duration_ms: s.duration_ms,
                        path: PathBuf::from(&link),
                        ..Default::default()
                    },
                    // Not something yt-dlp knows: libVLC may still play the address itself.
                    Err(_) => Track { title: link.clone(), path: PathBuf::from(&link), ..Default::default() },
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
        let Some(track) = self.queue.current().cloned() else { return };
        if let Some(video) = find_video(&track.path) {
            let pos = self.engine.position_ms();
            if self.engine.open(&video).is_ok() {
                self.engine.play();
                self.pending_seek = Some(pos);
                self.set_watching(ui, true);
            }
        } else if self.streams.contains_key(&path_key(&track.path)) {
            self.start_song_video(ui);
        } else if !self.looking {
            let query = waves_online::song_search(&track.display_artist(), &track.display_title());
            self.lookup(ui, query, StreamFor::SongVideo(track.path.clone()));
        }
    }

    fn start_song_video(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current() else { return };
        let Some(stream) = self.streams.get(&path_key(&track.path)).cloned() else { return };
        let pos = self.engine.position_ms();
        match self.engine.open_location(&stream.video, stream.audio.as_deref()) {
            Ok(()) => {
                self.engine.play();
                self.pending_seek = Some(pos);
                self.set_watching(ui, true);
            }
            Err(e) => self.toast(ui, e.to_string()),
        }
    }

    fn back_to_song(&mut self, ui: &AppWindow) {
        let Some(track) = self.queue.current().cloned() else { return };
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
            self.toast(ui, "That doesn't look like a web link (it should start with https://)");
            return;
        }
        if self.has_ytdlp {
            self.toast(ui, "Opening the link…");
            self.lookup(ui, link.clone(), StreamFor::Link(link));
        } else {
            let track = Track { title: link.clone(), path: PathBuf::from(&link), ..Default::default() };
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
        let Some(track) = self.queue.current().cloned() else { return };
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
        ui.set_watching_video(false);
        let song_video = if is_web_link(&key) {
            ""
        } else if find_video(&track.path).is_some() {
            "local"
        } else if self.has_ytdlp && waves_library::AUDIO_EXTENSIONS.iter().any(|e| {
            track.path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e))
        }) {
            "online"
        } else {
            ""
        };
        ui.set_song_video(song_video.into());
        match opened {
            Ok(()) => {
                self.engine.play();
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

        self.lyrics = LyricsSync::load_sidecar(&track.path).unwrap_or_default();
        let rows: Vec<LyricRow> = self.lyrics.lyrics.lines.iter().map(|l| LyricRow { text: l.text.clone().into() }).collect();
        ui.set_lyrics(ModelRc::new(VecModel::from(rows)));
        ui.set_plain_lyrics(self.lyrics.plain.clone().unwrap_or_default().into());
        ui.set_current_line(-1);
        ui.set_current_lyric(SharedString::new());

        self.songs.set_playing(Some(&track.path));
        self.detail.set_playing(Some(&track.path));
        self.refresh_queue();
        self.last_state = PlaybackState::Opening;
    }

    fn play_list(&mut self, ui: &AppWindow, tracks: Vec<Track>, start: usize) {
        self.queue.set(tracks, start);
        self.play_current(ui);
    }

    fn open_files(&mut self, ui: &AppWindow, paths: &[PathBuf]) {
        let tracks: Vec<Track> = paths
            .iter()
            .map(|p| self.lib.track_by_path(p).ok().flatten().unwrap_or_else(|| waves_library::read_track(p)))
            .collect();
        self.play_list(ui, tracks, 0);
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --smoke-test <seconds>: run, then quit and report (used by CI).
    let smoke_secs: Option<u64> =
        args.iter().position(|a| a == "--smoke-test").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
    let files: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with("--") && Path::new(a).is_file()).map(PathBuf::from).collect();

    let ui = AppWindow::new()?;
    let engine = VlcEngine::new()?;
    ui.set_engine_version(engine.version().into());

    let paths = Paths::default_for_user();
    let lib = Library::open(&paths.database)?;
    let images = Rc::new(ImageCache::default());
    let songs = SongModel::new(images.clone());
    let detail = SongModel::new(images.clone());
    let upcoming = SongModel::new(images.clone());
    ui.set_upcoming(ModelRc::from(upcoming.clone() as Rc<dyn Model<Data = SongRow>>));
    ui.set_songs(ModelRc::from(songs.clone() as Rc<dyn Model<Data = SongRow>>));
    ui.set_detail_songs(ModelRc::from(detail.clone() as Rc<dyn Model<Data = SongRow>>));

    let app = Rc::new(RefCell::new(App {
        engine,
        lib,
        paths,
        images,
        songs,
        detail,
        upcoming,
        tints: HashMap::new(),
        last_pointer: Instant::now(),
        toast_until: None,
        has_ytdlp: waves_online::find_ytdlp().is_some(),
        streams: HashMap::new(),
        stream_slot: Arc::default(),
        looking: false,
        watching: false,
        pending_seek: None,
        watch_from: 0,
        albums: Vec::new(),
        artists: Vec::new(),
        search: String::new(),
        queue: Queue::default(),
        lyrics: LyricsSync::default(),
        last_state: PlaybackState::Idle,
        scanning: false,
    }));
    app.borrow_mut().reload_library(&ui);

    // Video frames: engine thread -> UI thread, coalesced to the newest one.
    let frames_seen = Arc::new(AtomicU64::new(0));
    {
        let weak = ui.as_weak();
        let slot: Arc<Mutex<Option<VideoFrame>>> = Arc::default();
        let pending = Arc::new(AtomicBool::new(false));
        let frames_seen = frames_seen.clone();
        app.borrow_mut().engine.set_video_sink(Box::new(move |frame: VideoFrame| {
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
                    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&f.rgba, f.width, f.height);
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
                // Leaving the video view stops showing it, but keeps playing.
                let _ = &app;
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
    ui.on_open_album({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                if let Some(album) = a.albums.get(i as usize).cloned() {
                    a.open_album(&ui, album);
                }
            }
        }
    });
    ui.on_open_artist({
        let app = app.clone();
        let weak = ui.as_weak();
        move |i| {
            if let Some(ui) = weak.upgrade() {
                let mut a = app.borrow_mut();
                if let Some(artist) = a.artists.get(i as usize).cloned() {
                    a.open_artist(&ui, artist);
                }
            }
        }
    });
    ui.on_song_action({
        let app = app.clone();
        let weak = ui.as_weak();
        move |list, i, action| {
            if let Some(ui) = weak.upgrade() {
                app.borrow_mut().song_action(&ui, &list, i.max(0) as usize, &action);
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
    ui.on_watch_video(with_app!(ui, a, { a.watch_video(&ui); }));
    ui.on_back_to_song(with_app!(ui, a, { a.back_to_song(&ui); }));
    ui.on_stream_ready_internal(with_app!(ui, a, { a.stream_ready(&ui); }));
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
                    Ok(line) => format!("{line}. Version {}.", waves_online::ytdlp_version().unwrap_or_default()),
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
                app.borrow_mut().engine.set_volume(v.round() as u32);
            }
        }
    });
    ui.on_add_folder({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            let Some(folder) = rfd::FileDialog::new().set_title("Choose your music folder").pick_folder() else { return };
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
                let mut a = app.borrow_mut();
                a.scanning = false;
                a.images.clear();
                a.reload_library(&ui);
            }
        }
    });
    ui.on_toggle_play(with_app!(ui, a, {
        if a.queue.current().is_none() {
            let tracks = a.songs.tracks();
            if !tracks.is_empty() {
                a.play_list(&ui, tracks, 0);
            }
        } else if matches!(a.engine.state(), PlaybackState::Ended | PlaybackState::Stopped | PlaybackState::Idle) {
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
    }));
    ui.on_cycle_repeat(with_app!(ui, a, {
        a.queue.repeat = a.queue.repeat.next();
        a.sync_ui_flags(&ui);
    }));
    ui.on_volume_changed({
        let app = app.clone();
        move |v| app.borrow_mut().engine.set_volume(v.round() as u32)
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
            let picked = rfd::FileDialog::new().add_filter("Media", MEDIA_EXTENSIONS).add_filter("All files", &["*"]).pick_files();
            if let (Some(paths), Some(ui)) = (picked, weak.upgrade()) {
                app.borrow_mut().open_files(&ui, &paths);
            }
        }
    });

    app.borrow_mut().engine.set_volume(80);
    if !files.is_empty() {
        app.borrow_mut().open_files(&ui, &files);
        ui.set_page("now".into());
    }
    if let Ok(page) = std::env::var("WAVES_START_PAGE") {
        ui.set_page(page.into());
    }
    start_scan(&app, &ui);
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
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut a = app.borrow_mut();
            let pos = a.engine.position_ms();
            let dur = a.engine.duration_ms().max(a.queue.current().map(|t| t.duration_ms).unwrap_or(0));
            let state = a.engine.state();
            ui.set_position_ms(pos as f32);
            ui.set_duration_ms(dur as f32);
            ui.set_position_text(format_duration(pos).into());
            ui.set_duration_text(format_duration(dur).into());
            ui.set_playing(matches!(state, PlaybackState::Playing | PlaybackState::Opening));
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
                let text = changed.and_then(|i| a.lyrics.lyrics.lines.get(i)).map(|l| l.text.trim().to_string()).unwrap_or_default();
                ui.set_current_lyric(if text == "♪" { String::new() } else { text }.into());
            }
            // Go on to the next song when one ends (or can't be played).
            if state != a.last_state {
                a.last_state = state;
                // A song's video that won't play: carry on with the song.
                if a.watching && state == PlaybackState::Error {
                    a.back_to_song(&ui);
                    a.toast(&ui, "The video couldn't be played, so the song carries on");
                    return;
                }
                if matches!(state, PlaybackState::Ended | PlaybackState::Error) && a.queue.advance(false).is_some() {
                    a.play_current(&ui);
                }
            }
        });
    }

    let _quit_timer = smoke_secs.map(|secs| {
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_secs(secs), || {
            let _ = slint::quit_event_loop();
        });
        t
    });

    ui.run()?;

    if smoke_secs.is_some() {
        let a = app.borrow();
        let report = format!(
            "smoke-test: engine=libVLC {} frames={} position_ms={} lyric_line={:?} library_songs={}",
            a.engine.version(),
            frames_seen.load(Ordering::Relaxed),
            a.engine.position_ms(),
            a.lyrics.current(),
            a.songs.len()
        );
        println!("{report}");
        if let Ok(path) = std::env::var("WAVES_SMOKE_OUT") {
            let _ = std::fs::write(path, &report);
        }
    }
    Ok(())
}
