//! Web video for Waves. yt-dlp (a separate program, bundled with the Windows
//! build) turns a YouTube page or search into direct stream addresses, which
//! the playback engine then plays. Nothing here touches the UI.

pub mod lrclib;

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum OnlineError {
    #[error("yt-dlp was not found next to Waves or on PATH")]
    NoYtDlp,
    #[error("could not run yt-dlp: {0}")]
    Run(#[from] std::io::Error),
    #[error("{0}")]
    Failed(String),
    #[error("no video found")]
    NotFound,
}

/// Streams for one web video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub title: String,
    pub uploader: String,
    pub duration_ms: u64,
    pub page: String,
    /// The stream to open. Video plus audio, or video only when `audio` is set.
    pub video: String,
    pub audio: Option<String>,
}

/// Finds yt-dlp: next to the Waves executable first, then on PATH.
pub fn find_ytdlp() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        let local = dir.join(name);
        if local.is_file() {
            return Some(local);
        }
    }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    })
}

fn command(exe: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// yt-dlp's version, like "2026.12.01".
pub fn ytdlp_version() -> Option<String> {
    let out = command(&find_ytdlp()?).arg("--version").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Updates yt-dlp to its newest release (YouTube changes often, and an old
/// yt-dlp stops finding videos). Returns yt-dlp's last line of output.
pub fn update_ytdlp() -> Result<String, OnlineError> {
    let exe = find_ytdlp().ok_or(OnlineError::NoYtDlp)?;
    let out = command(&exe).arg("-U").output()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
    if out.status.success() {
        Ok(last)
    } else {
        Err(OnlineError::Failed(last))
    }
}

/// True for an http(s) address.
pub fn is_web_link(s: &str) -> bool {
    let s = s.trim().to_ascii_lowercase();
    s.starts_with("https://") || s.starts_with("http://")
}

/// A YouTube search for a song's video.
pub fn song_search(artist: &str, title: &str) -> String {
    let artist = artist.trim();
    let who = if artist.is_empty() || artist.eq_ignore_ascii_case("unknown artist") {
        String::new()
    } else {
        format!("{artist} - ")
    };
    format!("ytsearch1:{who}{} official video", title.trim())
}

/// Best quality libVLC plays smoothly: up to 1080p, H.264 first, with the
/// best audio; or a single file with both when that's all there is.
const FORMAT: &str =
    "bv*[height<=1080][vcodec^=avc1]+ba[ext=m4a]/bv*[height<=1080]+ba/b[height<=1080]/b";

/// How long a lookup may take before Waves gives up on it.
const LOOKUP_TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// Runs a command like `Command::output`, but stops it after `limit`.
fn output_within(
    mut cmd: Command,
    limit: std::time::Duration,
) -> Result<std::process::Output, OnlineError> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Read both pipes on their own threads so a full pipe can't stall yt-dlp.
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stdout.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stderr.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(OnlineError::Failed(format!(
                "yt-dlp took longer than {} seconds",
                limit.as_secs()
            )));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    Ok(std::process::Output {
        status,
        stdout: out_thread.join().unwrap_or_default(),
        stderr: err_thread.join().unwrap_or_default(),
    })
}

/// Resolves a page address, or a `ytsearch1:` query, to playable streams.
/// Blocks while yt-dlp runs (usually a few seconds), so call it off the UI thread.
pub fn resolve(target: &str) -> Result<Stream, OnlineError> {
    let exe = find_ytdlp().ok_or(OnlineError::NoYtDlp)?;
    let mut cmd = command(&exe);
    cmd.args(["--no-playlist", "--no-warnings", "--quiet", "-f", FORMAT])
        .args([
            "--print",
            "%(title)s",
            "--print",
            "%(uploader)s",
            "--print",
            "%(duration)s",
            "--print",
            "%(webpage_url)s",
        ])
        .args(["--print", "urls"])
        .arg("--")
        .arg(target);
    let out = output_within(cmd, LOOKUP_TIME_LIMIT)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp failed")
            .trim();
        return Err(OnlineError::Failed(
            line.trim_start_matches("ERROR: ").to_string(),
        ));
    }
    parse_output(&String::from_utf8_lossy(&out.stdout))
}

/// Parses yt-dlp's `--print` lines: title, uploader, duration, page, then one
/// or two stream addresses.
pub fn parse_output(text: &str) -> Result<Stream, OnlineError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 5 {
        return Err(OnlineError::NotFound);
    }
    let na = |s: &str| {
        if s == "NA" {
            String::new()
        } else {
            s.to_string()
        }
    };
    let duration_ms = lines[2]
        .parse::<f64>()
        .map(|d| (d * 1000.0) as u64)
        .unwrap_or(0);
    let urls: Vec<&str> = lines[4..]
        .iter()
        .copied()
        .filter(|l| is_web_link(l))
        .collect();
    let video = urls.first().ok_or(OnlineError::NotFound)?.to_string();
    Ok(Stream {
        title: na(lines[0]),
        uploader: na(lines[1]),
        duration_ms,
        page: na(lines[3]),
        video,
        audio: urls.get(1).map(|s| s.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_split_streams() {
        let s = parse_output("City Lights (Official Video)\nAurora Lane\n214.5\nhttps://www.youtube.com/watch?v=x\nhttps://v.example/video\nhttps://v.example/audio\n").unwrap();
        assert_eq!(s.title, "City Lights (Official Video)");
        assert_eq!(s.duration_ms, 214_500);
        assert_eq!(s.video, "https://v.example/video");
        assert_eq!(s.audio.as_deref(), Some("https://v.example/audio"));
    }

    #[test]
    fn parses_single_stream_and_missing_fields() {
        let s = parse_output("Clip\nNA\nNA\nhttps://p\nhttps://v.example/both\n").unwrap();
        assert_eq!(s.uploader, "");
        assert_eq!(s.duration_ms, 0);
        assert!(s.audio.is_none());
    }

    #[test]
    fn search_text() {
        assert_eq!(
            song_search("Kavi", "First Rain"),
            "ytsearch1:Kavi - First Rain official video"
        );
        assert_eq!(
            song_search("Unknown artist", "X"),
            "ytsearch1:X official video"
        );
        assert!(is_web_link(" https://youtu.be/abc"));
        assert!(!is_web_link("C:\\\\music\\\\a.mp3"));
    }
}
