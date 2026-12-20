use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use lofty::picture::PictureType;
use lofty::prelude::*;
use lofty::tag::Tag;

use crate::db::{Library, LibraryError};
use crate::model::Track;

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus", "wav", "wma", "aiff", "aif", "ape", "wv",
    "mpc",
];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub files_seen: u32,
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub total: u32,
}

fn is_video(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        crate::VIDEO_EXTENSIONS
            .iter()
            .any(|a| a.eq_ignore_ascii_case(e))
    })
}

/// Where a video's thumbnail goes (the app makes it after the scan).
pub fn thumbnail_path(cover_dir: &Path, video: &Path) -> PathBuf {
    let key = sha1_smol::Sha1::from(video.to_string_lossy().as_bytes())
        .digest()
        .to_string();
    cover_dir.join(format!("thumb-{key}.jpg"))
}

/// Saves an RGBA picture as a thumbnail JPEG at most 480 px wide.
pub fn save_thumbnail(rgba: &[u8], width: u32, height: u32, file: &Path) -> bool {
    let Some(img) = image::RgbaImage::from_raw(width, height, rgba.to_vec()) else {
        return false;
    };
    let img = image::DynamicImage::ImageRgba8(img);
    let img = if width > 480 {
        img.thumbnail(480, 480 * height / width.max(1))
    } else {
        img
    };
    img.to_rgb8()
        .save_with_format(file, image::ImageFormat::Jpeg)
        .is_ok()
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

fn mtime(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Files under `dir`, depth first, skipping folders we can't read.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(&path, out),
            Ok(_) if is_audio(&path) || is_video(&path) => out.push(path),
            _ => {}
        }
    }
}

/// Reads tags from one file. Falls back to the file name for the title.
pub fn read_track(path: &Path) -> Track {
    let mut t = Track {
        path: path.to_path_buf(),
        mtime: mtime(path),
        ..Default::default()
    };
    if let Ok(file) = lofty::read_from_path(path) {
        t.duration_ms = file.properties().duration().as_millis() as u64;
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            t.title = tag
                .title()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            t.artist = tag
                .artist()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            t.album = tag
                .album()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            t.album_artist = tag
                .get_string(ItemKey::AlbumArtist)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            t.track_no = tag.track().unwrap_or(0);
            t.disc_no = tag.disk().unwrap_or(0);
            t.year = tag.date().map(|d| d.year as u32).unwrap_or(0);
        }
    }
    if t.title.is_empty() {
        t.title = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    t
}

fn cover_from_tag(tag: &Tag) -> Option<Vec<u8>> {
    let pics = tag.pictures();
    pics.iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| pics.first())
        .map(|p| p.data().to_vec())
}

/// Embedded front cover, else cover.jpg / folder.jpg / front.jpg next to the file.
pub fn read_cover(path: &Path) -> Option<Vec<u8>> {
    if let Ok(file) = lofty::read_from_path(path) {
        for tag in file.tags() {
            if let Some(data) = cover_from_tag(tag) {
                return Some(data);
            }
        }
    }
    let dir = path.parent()?;
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find_map(|p| {
            let stem = p.file_stem()?.to_string_lossy().to_lowercase();
            let ext = p.extension()?.to_string_lossy().to_lowercase();
            (["cover", "folder", "front", "album"].contains(&stem.as_str())
                && ["jpg", "jpeg", "png"].contains(&ext.as_str()))
            .then(|| std::fs::read(&p).ok())
            .flatten()
        })
}

/// Saves a cover as a JPEG of at most 600 px, so the UI decodes small files.
/// Falls back to the original bytes if the image can't be decoded.
fn save_cover(data: &[u8], file_stem: &Path) -> Option<PathBuf> {
    const MAX: u32 = 600;
    match image::load_from_memory(data) {
        Ok(img) => {
            let img = if img.width() > MAX || img.height() > MAX {
                img.thumbnail(MAX, MAX)
            } else {
                img
            };
            let file = file_stem.with_extension("jpg");
            img.to_rgb8()
                .save_with_format(&file, image::ImageFormat::Jpeg)
                .ok()
                .map(|_| file)
        }
        Err(_) => {
            let ext = if data.starts_with(b"\x89PNG") {
                "png"
            } else {
                "jpg"
            };
            let file = file_stem.with_extension(ext);
            std::fs::write(&file, data).ok().map(|_| file)
        }
    }
}

/// Brings the database in step with the folders. `progress(files_seen)` is
/// called now and then. Folders that are missing right now (an unplugged
/// drive) keep their tracks.
pub fn scan(
    lib: &Library,
    folders: &[PathBuf],
    cover_dir: &Path,
    mut progress: impl FnMut(u32),
) -> Result<ScanReport, LibraryError> {
    let known = lib.path_mtimes()?;
    let mut report = ScanReport::default();
    let mut seen = HashSet::new();
    let mut covers: HashMap<String, Option<PathBuf>> = HashMap::new();
    let _ = std::fs::create_dir_all(cover_dir);

    let mut files = Vec::new();
    for folder in folders {
        walk(folder, &mut files);
    }

    for chunk in files.chunks(200) {
        lib.transaction(|lib| {
            for path in chunk {
                report.files_seen += 1;
                seen.insert(path.clone());
                let m = mtime(path);
                let previous = known.get(path);
                if previous == Some(&m) {
                    continue;
                }
                let mut track = read_track(path);
                if is_video(path) {
                    track.is_video = true;
                    let thumb = thumbnail_path(cover_dir, path);
                    track.cover = thumb.is_file().then_some(thumb);
                    lib.upsert(&track)?;
                    if previous.is_some() {
                        report.updated += 1
                    } else {
                        report.added += 1
                    }
                    continue;
                }
                let key = if track.album.is_empty() {
                    path.to_string_lossy().into_owned()
                } else {
                    format!(
                        "{}\u{1f}{}",
                        track.album_owner().to_lowercase(),
                        track.album.to_lowercase()
                    )
                };
                track.cover = match covers.get(&key) {
                    Some(c) => c.clone(),
                    None => {
                        let cached = read_cover(path).and_then(|data| {
                            let stem = cover_dir
                                .join(sha1_smol::Sha1::from(key.as_bytes()).digest().to_string());
                            save_cover(&data, &stem)
                        });
                        if cached.is_some() || track.album.is_empty() {
                            covers.insert(key, cached.clone());
                        }
                        cached
                    }
                };
                lib.upsert(&track)?;
                if previous.is_some() {
                    report.updated += 1
                } else {
                    report.added += 1
                }
            }
            Ok(())
        })?;
        progress(report.files_seen);
    }

    let unavailable: Vec<&PathBuf> = folders.iter().filter(|f| !f.is_dir()).collect();
    let gone: Vec<PathBuf> = known
        .keys()
        .filter(|p| !seen.contains(*p) && !unavailable.iter().any(|f| p.starts_with(f)))
        .cloned()
        .collect();
    lib.remove_paths(&gone)?;
    report.removed = gone.len() as u32;
    report.total = lib.track_count()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_adds_updates_and_removes() {
        let root = std::env::temp_dir().join(format!("waves-scan-{}", std::process::id()));
        let music = root.join("music");
        std::fs::create_dir_all(music.join("Album")).unwrap();
        // Not real audio: lofty fails, so the title comes from the file name.
        std::fs::write(music.join("Album").join("01 - Hello.mp3"), b"not audio").unwrap();
        std::fs::write(music.join("notes.txt"), b"skip me").unwrap();
        std::fs::write(music.join("Album").join("cover.jpg"), b"\xFF\xD8fakejpeg").unwrap();

        let lib = Library::open_in_memory().unwrap();
        let r = scan(
            &lib,
            std::slice::from_ref(&music),
            &root.join("covers"),
            |_| {},
        )
        .unwrap();
        assert_eq!((r.files_seen, r.added, r.total), (1, 1, 1));
        let t = &lib.tracks(&Default::default()).unwrap()[0];
        assert_eq!(t.title, "01 - Hello");
        assert!(
            t.cover.as_ref().is_some_and(|c| c.exists()),
            "folder cover cached"
        );

        let again = scan(
            &lib,
            std::slice::from_ref(&music),
            &root.join("covers"),
            |_| {},
        )
        .unwrap();
        assert_eq!((again.added, again.updated), (0, 0));

        std::fs::remove_file(music.join("Album").join("01 - Hello.mp3")).unwrap();
        let after = scan(
            &lib,
            std::slice::from_ref(&music),
            &root.join("covers"),
            |_| {},
        )
        .unwrap();
        assert_eq!((after.removed, after.total), (1, 0));

        // A missing folder keeps its tracks.
        lib.upsert(&Track {
            path: root.join("usb").join("x.mp3"),
            ..Default::default()
        })
        .unwrap();
        let usb = scan(&lib, &[root.join("usb")], &root.join("covers"), |_| {}).unwrap();
        assert_eq!(usb.total, 1);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
