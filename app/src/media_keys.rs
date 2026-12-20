//! Media keys and the system's media controls: the Windows media overlay
//! (System Media Transport Controls) and MPRIS on Linux, through souvlaki.
//! If the system has none, Waves simply runs without them.

use std::path::Path;
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

use slint::ComponentHandle;

use crate::AppWindow;

pub struct MediaKeys {
    controls: MediaControls,
    playing: Option<bool>,
}

impl MediaKeys {
    /// Call once the window is on screen (Windows needs its handle).
    /// Key presses arrive as `media-key` callbacks on the UI thread.
    pub fn new(ui: &AppWindow) -> Option<Self> {
        let config = PlatformConfig {
            display_name: "Waves",
            dbus_name: "waves",
            hwnd: window_handle(ui),
        };
        if cfg!(windows) && config.hwnd.is_none() {
            return None;
        }
        // Without a session bus (a bare X server, say) MPRIS can't work.
        if cfg!(all(unix, not(target_os = "macos")))
            && std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
        {
            return None;
        }
        let mut controls = MediaControls::new(config).ok()?;
        let weak = ui.as_weak();
        controls
            .attach(move |event| {
                let key = match event {
                    MediaControlEvent::Play => "play".to_string(),
                    MediaControlEvent::Pause => "pause".to_string(),
                    MediaControlEvent::Toggle => "toggle".to_string(),
                    MediaControlEvent::Next => "next".to_string(),
                    MediaControlEvent::Previous => "previous".to_string(),
                    MediaControlEvent::Stop => "pause".to_string(),
                    MediaControlEvent::Seek(SeekDirection::Forward) => "seek-by:10000".to_string(),
                    MediaControlEvent::Seek(SeekDirection::Backward) => {
                        "seek-by:-10000".to_string()
                    }
                    MediaControlEvent::SeekBy(dir, d) => {
                        let ms = d.as_millis() as i64;
                        format!(
                            "seek-by:{}",
                            if dir == SeekDirection::Forward {
                                ms
                            } else {
                                -ms
                            }
                        )
                    }
                    MediaControlEvent::SetPosition(MediaPosition(d)) => {
                        format!("seek-to:{}", d.as_millis())
                    }
                    _ => return,
                };
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.invoke_media_key(key.into());
                    }
                });
            })
            .ok()?;
        Some(MediaKeys {
            controls,
            playing: None,
        })
    }

    pub fn set_track(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        cover: Option<&Path>,
        duration_ms: u64,
    ) {
        let cover_url = cover.map(|p| {
            let p = p.to_string_lossy();
            if cfg!(windows) {
                format!("file://{p}")
            } else {
                format!("file://{}", p.replace(' ', "%20"))
            }
        });
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist: (!artist.is_empty()).then_some(artist),
            album: (!album.is_empty()).then_some(album),
            cover_url: cover_url.as_deref(),
            duration: (duration_ms > 0).then(|| Duration::from_millis(duration_ms)),
        });
        self.playing = None;
    }

    /// Tells the system whether we're playing. Cheap to call often: it only
    /// talks to the system when the state changes.
    pub fn set_playing(&mut self, playing: bool, position_ms: u64) {
        if self.playing == Some(playing) {
            return;
        }
        self.playing = Some(playing);
        let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
        let _ = self.controls.set_playback(if playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        });
    }
}

#[cfg(windows)]
fn window_handle(ui: &AppWindow) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = ui.window().window_handle();
    match handle.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(not(windows))]
fn window_handle(_ui: &AppWindow) -> Option<*mut std::ffi::c_void> {
    None
}
