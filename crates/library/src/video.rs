//! A song's own video: a video file next to the song with the same name,
//! like `City Lights.mp4` beside `City Lights.mp3`.

use std::path::{Path, PathBuf};

pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mkv", "webm", "mov", "m4v", "avi", "wmv"];

fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| {
        VIDEO_EXTENSIONS
            .iter()
            .any(|v| v.eq_ignore_ascii_case(&e.to_string_lossy()))
    })
}

/// The video file for a song, if there is one. Matches the name without
/// regard to case. A song that is itself a video has none.
pub fn find_video(song: &Path) -> Option<PathBuf> {
    if is_video(song) {
        return None;
    }
    let stem = song.file_stem()?.to_string_lossy().to_lowercase();
    let dir = song.parent()?;
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            is_video(p)
                && p.file_stem()
                    .is_some_and(|s| s.to_string_lossy().to_lowercase() == stem)
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_same_name_video() {
        let dir = std::env::temp_dir().join(format!("waves-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("City Lights.mp3");
        std::fs::write(&song, b"").unwrap();
        assert_eq!(find_video(&song), None);
        std::fs::write(dir.join("city lights.MP4"), b"").unwrap();
        std::fs::write(dir.join("Other.mp4"), b"").unwrap();
        assert_eq!(
            find_video(&song).unwrap().file_name().unwrap(),
            "city lights.MP4"
        );
        assert_eq!(find_video(&dir.join("city lights.MP4")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
