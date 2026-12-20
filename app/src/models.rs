//! Slint models built from the library, with covers loaded only when a row
//! is shown.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{Image, Model, ModelNotify, ModelTracker};
use waves_library::{format_duration, Track};

use crate::{CardRow, SongRow};

/// Decoded cover images, shared by every model.
#[derive(Default)]
pub struct ImageCache(RefCell<HashMap<PathBuf, Option<Image>>>);

impl ImageCache {
    pub fn get(&self, path: Option<&Path>) -> Option<Image> {
        let path = path?;
        self.0
            .borrow_mut()
            .entry(path.to_path_buf())
            .or_insert_with(|| Image::load_from_path(path).ok())
            .clone()
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// A list of songs. Rows are built on demand, so a ListView only decodes the
/// covers it actually shows.
pub struct SongModel {
    tracks: RefCell<Vec<Track>>,
    playing: RefCell<Option<PathBuf>>,
    images: Rc<ImageCache>,
    liked: Rc<RefCell<HashSet<PathBuf>>>,
    notify: ModelNotify,
}

impl SongModel {
    pub fn new(images: Rc<ImageCache>, liked: Rc<RefCell<HashSet<PathBuf>>>) -> Rc<Self> {
        Rc::new(Self {
            tracks: RefCell::default(),
            playing: RefCell::default(),
            images,
            liked,
            notify: ModelNotify::default(),
        })
    }

    /// Redraws the rows of one song (after it was liked or unliked).
    pub fn song_changed(&self, path: &Path) {
        for (i, t) in self.tracks.borrow().iter().enumerate() {
            if t.path == path {
                self.notify.row_changed(i);
            }
        }
    }

    pub fn set_tracks(&self, tracks: Vec<Track>) {
        *self.tracks.borrow_mut() = tracks;
        self.notify.reset();
    }

    pub fn tracks(&self) -> Vec<Track> {
        self.tracks.borrow().clone()
    }

    pub fn track(&self, i: usize) -> Option<Track> {
        self.tracks.borrow().get(i).cloned()
    }

    pub fn len(&self) -> usize {
        self.tracks.borrow().len()
    }

    pub fn set_playing(&self, path: Option<&Path>) {
        let old = self.playing.replace(path.map(Path::to_path_buf));
        let tracks = self.tracks.borrow();
        for (i, t) in tracks.iter().enumerate() {
            if Some(&t.path) == old.as_ref() || Some(t.path.as_path()) == path {
                self.notify.row_changed(i);
            }
        }
    }
}

impl Model for SongModel {
    type Data = SongRow;

    fn row_count(&self) -> usize {
        self.tracks.borrow().len()
    }

    fn row_data(&self, row: usize) -> Option<SongRow> {
        let tracks = self.tracks.borrow();
        let t = tracks.get(row)?;
        let cover = self.images.get(t.cover.as_deref());
        Some(SongRow {
            title: t.display_title().into(),
            artist: t.display_artist().into(),
            album: t.album.clone().into(),
            duration: format_duration(t.duration_ms).into(),
            track_no: t.track_no as i32,
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            playing: self.playing.borrow().as_deref() == Some(t.path.as_path()),
            liked: self.liked.borrow().contains(&t.path),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// The key that finds an album again: its name and album artist.
pub fn album_key(a: &waves_library::Album) -> String {
    format!("{}\u{1f}{}", a.name, a.artist)
}

pub fn album_card(images: &ImageCache, a: &waves_library::Album) -> CardRow {
    let cover = images.get(a.cover.as_deref());
    let subtitle = if a.year > 0 {
        format!("{} · {}", a.year, a.artist)
    } else {
        a.artist.clone()
    };
    CardRow {
        kind: "album".into(),
        key: album_key(a).into(),
        title: a.name.clone().into(),
        subtitle: subtitle.into(),
        has_cover: cover.is_some(),
        cover: cover.unwrap_or_default(),
    }
}

pub fn artist_card(images: &ImageCache, a: &waves_library::Artist) -> CardRow {
    let cover = images.get(a.cover.as_deref());
    CardRow {
        kind: "artist".into(),
        key: a.name.clone().into(),
        title: a.name.clone().into(),
        subtitle: "Artist".into(),
        has_cover: cover.is_some(),
        cover: cover.unwrap_or_default(),
    }
}

pub fn playlist_card(images: &ImageCache, p: &waves_library::Playlist) -> CardRow {
    let cover = images.get(p.cover.as_deref());
    CardRow {
        kind: "playlist".into(),
        key: p.id.to_string().into(),
        title: p.name.clone().into(),
        subtitle: format!(
            "Playlist · {} {}",
            p.track_count,
            if p.track_count == 1 { "song" } else { "songs" }
        )
        .into(),
        has_cover: cover.is_some(),
        cover: cover.unwrap_or_default(),
    }
}

pub fn liked_card(count: usize) -> CardRow {
    CardRow {
        kind: "liked".into(),
        key: "liked".into(),
        title: "Liked Songs".into(),
        subtitle: format!(
            "Playlist · {} {}",
            count,
            if count == 1 { "song" } else { "songs" }
        )
        .into(),
        has_cover: false,
        cover: Default::default(),
    }
}
