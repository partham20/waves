//! Watches the music folders, so songs added, changed or removed outside
//! Waves show up without pressing Rescan.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::event::{EventKind, ModifyKind};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

/// Keeps the folders watched. Dropping it stops the watching.
pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
    folders: Vec<PathBuf>,
}

impl FolderWatcher {
    /// The folders actually being watched (missing ones are left out).
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }
}

/// Watches `folders` (and everything inside them). Once a change to a song,
/// a video or a folder is followed by `quiet` with no further change,
/// `on_change` is called once, on a background thread. Copying in a whole
/// album therefore asks for one rescan, not one per file.
///
/// Folders that don't exist right now (an unplugged drive) are skipped.
pub fn watch_folders(
    folders: &[PathBuf],
    quiet: Duration,
    on_change: impl Fn() + Send + 'static,
) -> Result<FolderWatcher, notify::Error> {
    let (tx, rx) = channel::<Event>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(event) = res {
            if is_relevant(&event) {
                let _ = tx.send(event);
            }
        }
    })?;
    let mut watched = Vec::new();
    for folder in folders.iter().filter(|f| f.is_dir()) {
        watcher.watch(folder, RecursiveMode::Recursive)?;
        watched.push(folder.clone());
    }

    std::thread::Builder::new()
        .name("waves-folder-watch".into())
        .spawn(move || {
            let mut due: Option<Instant> = None;
            loop {
                let wait = match due {
                    Some(at) => at.saturating_duration_since(Instant::now()),
                    None => Duration::from_secs(3600),
                };
                match rx.recv_timeout(wait) {
                    Ok(_) => due = Some(Instant::now() + quiet),
                    Err(RecvTimeoutError::Timeout) => {
                        if due.take().is_some() {
                            on_change();
                        }
                    }
                    // The watcher was dropped.
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .map_err(notify::Error::io)?;

    Ok(FolderWatcher {
        _watcher: watcher,
        folders: watched,
    })
}

/// Whether an event could change what's in the library: a song or video
/// file created, changed, renamed or removed, or a folder created, renamed
/// or removed (it may hold songs). Reads and metadata-only touches don't
/// count, nor do other files such as covers or `.lrc` lyrics.
pub fn is_relevant(event: &Event) -> bool {
    match event.kind {
        EventKind::Access(_) => false,
        EventKind::Modify(ModifyKind::Metadata(_)) => false,
        // Some systems also report a folder as changed when a file inside it
        // is written, so a changed folder only counts when it's renamed.
        EventKind::Modify(ModifyKind::Name(_)) | EventKind::Create(_) | EventKind::Remove(_) => {
            event
                .paths
                .iter()
                .any(|p| is_media(p) || looks_like_folder(p))
        }
        EventKind::Modify(_) => event.paths.iter().any(|p| is_media(p)),
        EventKind::Any => event
            .paths
            .iter()
            .any(|p| is_media(p) || looks_like_folder(p)),
        EventKind::Other => false,
    }
}

fn is_media(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        crate::AUDIO_EXTENSIONS
            .iter()
            .chain(crate::VIDEO_EXTENSIONS)
            .any(|a| a.eq_ignore_ascii_case(e))
    })
}

/// A folder, or something removed or renamed away that had no extension
/// (and so was most likely a folder).
fn looks_like_folder(path: &Path) -> bool {
    path.is_dir() || (!path.exists() && path.extension().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, MetadataKind, RemoveKind};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    fn event(kind: EventKind, path: &str) -> Event {
        Event::new(kind).add_path(PathBuf::from(path))
    }

    #[test]
    fn only_library_changes_count() {
        let create = EventKind::Create(CreateKind::File);
        assert!(is_relevant(&event(create, "/m/a/Song.MP3")));
        assert!(is_relevant(&event(create, "/m/a/clip.mp4")));
        assert!(!is_relevant(&event(create, "/m/a/cover.jpg")));
        assert!(!is_relevant(&event(create, "/m/a/Song.lrc")));
        assert!(is_relevant(&event(
            EventKind::Remove(RemoveKind::Folder),
            "/m/gone-album"
        )));
        assert!(!is_relevant(&event(
            EventKind::Access(AccessKind::Any),
            "/m/a/Song.mp3"
        )));
        assert!(!is_relevant(&event(
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime)),
            "/m/a/Song.mp3"
        )));
    }

    #[test]
    fn a_burst_of_changes_asks_once() {
        let root = std::env::temp_dir().join(format!("waves-watch-{}", std::process::id()));
        let music = root.join("music");
        std::fs::create_dir_all(&music).unwrap();
        let calls = Arc::new(AtomicU32::new(0));
        let missing = root.join("unplugged");
        let w = {
            let calls = calls.clone();
            watch_folders(
                &[music.clone(), missing],
                Duration::from_millis(400),
                move || {
                    calls.fetch_add(1, Ordering::SeqCst);
                },
            )
            .unwrap()
        };
        assert_eq!(w.folders(), std::slice::from_ref(&music));

        // Let the watch settle before changing things.
        std::thread::sleep(Duration::from_millis(200));
        std::fs::create_dir_all(music.join("Album")).unwrap();
        for i in 0..5 {
            std::fs::write(music.join("Album").join(format!("{i}.mp3")), b"x").unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while calls.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(calls.load(Ordering::SeqCst), 1, "one call for the burst");

        // A file that isn't a song doesn't ask.
        std::fs::write(music.join("Album").join("notes.txt"), b"x").unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        drop(w);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
