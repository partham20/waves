//! libVLC 3 implementation of [`MediaEngine`].
//!
//! Video comes out through libVLC's memory ("vmem") callbacks as RGBA frames,
//! so the UI can draw it inside its own window.

mod ffi;

use std::ffi::{c_char, c_uint, c_void, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::engine::{
    AudioDevice, EngineError, Equalizer, EqualizerInfo, MediaEngine, PlaybackState, TrackInfo,
    VideoFrame, VideoSink,
};

/// Biggest picture we ask libVLC for; larger video is scaled down by libVLC.
const MAX_WIDTH: u32 = 1920;
const MAX_HEIGHT: u32 = 1080;

struct VideoContext {
    /// Held from the lock callback to the unlock callback (libVLC's decode thread).
    lock: Mutex<()>,
    buffer: Mutex<Vec<u8>>,
    size: Mutex<(u32, u32)>,
    sink: Mutex<Option<VideoSink>>,
    has_video: AtomicBool,
    /// Raw pointer to the buffer handed to libVLC between lock and unlock.
    planes: Mutex<*mut u8>,
}

// The raw pointer is only used while `lock` is held.
unsafe impl Send for VideoContext {}
unsafe impl Sync for VideoContext {}

pub struct VlcEngine {
    instance: *mut ffi::libvlc_instance_t,
    player: *mut ffi::libvlc_media_player_t,
    video: Arc<VideoContext>,
}

// libVLC handles are thread-safe; the engine is used from one thread at a time.
unsafe impl Send for VlcEngine {}

impl VlcEngine {
    pub fn new() -> Result<Self, EngineError> {
        Self::with_args(&[])
    }

    /// An engine with extra libVLC options, like `--no-audio`.
    pub fn with_args(extra: &[&str]) -> Result<Self, EngineError> {
        // WAVES_VLC_LOG=1 prints libVLC's own log, for troubleshooting.
        let verbose = std::env::var_os("WAVES_VLC_LOG").is_some();
        let args: Vec<CString> = [
            "--no-video-title-show",
            "--no-snapshot-preview",
            "--no-stats",
        ]
        .iter()
        .copied()
        .chain(if verbose { ["-vv"] } else { ["--quiet"] })
        .chain(extra.iter().copied())
        .map(|a| CString::new(a).unwrap())
        .collect();
        let argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
        let instance = unsafe { ffi::libvlc_new(argv.len() as i32, argv.as_ptr()) };
        if instance.is_null() {
            return Err(EngineError::Init);
        }
        unsafe {
            let name = CString::new("Waves").unwrap();
            let agent = CString::new(concat!("Waves/", env!("CARGO_PKG_VERSION"))).unwrap();
            ffi::libvlc_set_user_agent(instance, name.as_ptr(), agent.as_ptr());
        }
        let player = unsafe { ffi::libvlc_media_player_new(instance) };
        if player.is_null() {
            unsafe { ffi::libvlc_release(instance) };
            return Err(EngineError::Init);
        }

        let video = Arc::new(VideoContext {
            lock: Mutex::new(()),
            buffer: Mutex::new(Vec::new()),
            size: Mutex::new((0, 0)),
            sink: Mutex::new(None),
            has_video: AtomicBool::new(false),
            planes: Mutex::new(std::ptr::null_mut()),
        });
        Ok(Self {
            instance,
            player,
            video,
        })
    }

    fn install_video_callbacks(&self) {
        let opaque = Arc::as_ptr(&self.video) as *mut c_void;
        unsafe {
            ffi::libvlc_video_set_callbacks(
                self.player,
                Some(video_lock),
                Some(video_unlock),
                Some(video_display),
                opaque,
            );
            ffi::libvlc_video_set_format_callbacks(
                self.player,
                Some(video_format),
                Some(video_cleanup),
            );
        }
    }
}

impl Drop for VlcEngine {
    fn drop(&mut self) {
        unsafe {
            ffi::libvlc_media_player_stop(self.player);
            ffi::libvlc_media_player_release(self.player);
            ffi::libvlc_release(self.instance);
        }
    }
}

impl MediaEngine for VlcEngine {
    fn open(&mut self, path: &Path) -> Result<(), EngineError> {
        let native = path.to_string_lossy().into_owned();
        let c_path = CString::new(native.clone()).map_err(|_| EngineError::Open(native.clone()))?;
        let media = unsafe { ffi::libvlc_media_new_path(self.instance, c_path.as_ptr()) };
        if media.is_null() {
            return Err(EngineError::Open(native));
        }
        unsafe {
            ffi::libvlc_media_player_set_media(self.player, media);
            ffi::libvlc_media_release(media);
        }
        Ok(())
    }

    fn open_location(&mut self, url: &str, audio: Option<&str>) -> Result<(), EngineError> {
        let c_url = CString::new(url).map_err(|_| EngineError::Open(url.to_string()))?;
        let media = unsafe { ffi::libvlc_media_new_location(self.instance, c_url.as_ptr()) };
        if media.is_null() {
            return Err(EngineError::Open(url.to_string()));
        }
        unsafe {
            if let Some(audio) = audio.and_then(|a| CString::new(format!(":input-slave={a}")).ok())
            {
                ffi::libvlc_media_add_option(media, audio.as_ptr());
            }
            // Web streams: a bit more buffer, so a slow start doesn't stutter.
            let caching = CString::new(":network-caching=1500").unwrap();
            ffi::libvlc_media_add_option(media, caching.as_ptr());
            ffi::libvlc_media_player_set_media(self.player, media);
            ffi::libvlc_media_release(media);
        }
        Ok(())
    }

    fn play(&mut self) {
        unsafe {
            if ffi::libvlc_media_player_get_state(self.player) == ffi::LIBVLC_PAUSED {
                ffi::libvlc_media_player_set_pause(self.player, 0);
            } else {
                ffi::libvlc_media_player_play(self.player);
            }
        }
    }

    fn pause(&mut self) {
        unsafe { ffi::libvlc_media_player_set_pause(self.player, 1) };
    }

    fn stop(&mut self) {
        unsafe { ffi::libvlc_media_player_stop(self.player) };
    }

    fn seek(&mut self, position_ms: u64) {
        unsafe { ffi::libvlc_media_player_set_time(self.player, position_ms as i64) };
    }

    fn set_volume(&mut self, percent: u32) {
        unsafe { ffi::libvlc_audio_set_volume(self.player, percent.min(200) as i32) };
    }

    fn state(&self) -> PlaybackState {
        match unsafe { ffi::libvlc_media_player_get_state(self.player) } {
            ffi::LIBVLC_OPENING | ffi::LIBVLC_BUFFERING => PlaybackState::Opening,
            ffi::LIBVLC_PLAYING => PlaybackState::Playing,
            ffi::LIBVLC_PAUSED => PlaybackState::Paused,
            ffi::LIBVLC_STOPPED => PlaybackState::Stopped,
            ffi::LIBVLC_ENDED => PlaybackState::Ended,
            ffi::LIBVLC_ERROR => PlaybackState::Error,
            _ => PlaybackState::Idle,
        }
    }

    fn position_ms(&self) -> u64 {
        unsafe { ffi::libvlc_media_player_get_time(self.player) }.max(0) as u64
    }

    fn duration_ms(&self) -> u64 {
        unsafe { ffi::libvlc_media_player_get_length(self.player) }.max(0) as u64
    }

    fn has_video(&self) -> bool {
        self.video.has_video.load(Ordering::Acquire)
    }

    fn set_video_sink(&mut self, sink: VideoSink) {
        *self.video.sink.lock() = Some(sink);
        self.install_video_callbacks();
    }

    fn set_rate(&mut self, rate: f32) {
        unsafe { ffi::libvlc_media_player_set_rate(self.player, rate.clamp(0.25, 4.0)) };
    }

    fn audio_tracks(&self) -> Vec<TrackInfo> {
        unsafe { read_tracks(ffi::libvlc_audio_get_track_description(self.player)) }
    }

    fn audio_track(&self) -> i32 {
        unsafe { ffi::libvlc_audio_get_track(self.player) }
    }

    fn set_audio_track(&mut self, id: i32) {
        unsafe { ffi::libvlc_audio_set_track(self.player, id) };
    }

    fn subtitle_tracks(&self) -> Vec<TrackInfo> {
        unsafe { read_tracks(ffi::libvlc_video_get_spu_description(self.player)) }
    }

    fn subtitle_track(&self) -> i32 {
        unsafe { ffi::libvlc_video_get_spu(self.player) }
    }

    fn set_subtitle_track(&mut self, id: i32) {
        unsafe { ffi::libvlc_video_set_spu(self.player, id) };
    }

    fn add_subtitle_file(&mut self, path: &Path) -> Result<(), EngineError> {
        let uri = file_uri(path);
        let c = CString::new(uri.clone()).map_err(|_| EngineError::Open(uri.clone()))?;
        // 0 = libvlc_media_slave_type_subtitle
        let rc = unsafe { ffi::libvlc_media_player_add_slave(self.player, 0, c.as_ptr(), true) };
        if rc == 0 {
            Ok(())
        } else {
            Err(EngineError::Open(uri))
        }
    }

    fn equalizer_info(&self) -> EqualizerInfo {
        unsafe {
            let bands = ffi::libvlc_audio_equalizer_get_band_count();
            let band_hz = (0..bands)
                .map(|i| ffi::libvlc_audio_equalizer_get_band_frequency(i))
                .collect();
            let presets = (0..ffi::libvlc_audio_equalizer_get_preset_count())
                .filter_map(|p| {
                    let name = ffi::libvlc_audio_equalizer_get_preset_name(p);
                    let eq = ffi::libvlc_audio_equalizer_new_from_preset(p);
                    if name.is_null() || eq.is_null() {
                        return None;
                    }
                    let values = Equalizer {
                        preamp: ffi::libvlc_audio_equalizer_get_preamp(eq),
                        bands: (0..bands)
                            .map(|b| ffi::libvlc_audio_equalizer_get_amp_at_index(eq, b))
                            .collect(),
                    };
                    ffi::libvlc_audio_equalizer_release(eq);
                    Some((CStr::from_ptr(name).to_string_lossy().into_owned(), values))
                })
                .collect();
            EqualizerInfo { band_hz, presets }
        }
    }

    fn set_equalizer(&mut self, eq: Option<&Equalizer>) {
        unsafe {
            let Some(values) = eq else {
                ffi::libvlc_media_player_set_equalizer(self.player, std::ptr::null_mut());
                return;
            };
            let e = ffi::libvlc_audio_equalizer_new();
            if e.is_null() {
                return;
            }
            ffi::libvlc_audio_equalizer_set_preamp(e, values.preamp.clamp(-20.0, 20.0));
            for (i, v) in values.bands.iter().enumerate() {
                ffi::libvlc_audio_equalizer_set_amp_at_index(e, v.clamp(-20.0, 20.0), i as c_uint);
            }
            // libVLC copies the settings, so the equalizer can be freed now.
            ffi::libvlc_media_player_set_equalizer(self.player, e);
            ffi::libvlc_audio_equalizer_release(e);
        }
    }

    fn audio_devices(&mut self) -> Vec<AudioDevice> {
        let mut out = vec![AudioDevice {
            id: String::new(),
            name: "System default".into(),
        }];
        unsafe {
            let list = ffi::libvlc_audio_output_device_enum(self.player);
            let mut node = list;
            while !node.is_null() {
                let d = &*node;
                if !d.psz_device.is_null() {
                    let id = CStr::from_ptr(d.psz_device).to_string_lossy().into_owned();
                    let name = if d.psz_description.is_null() {
                        id.clone()
                    } else {
                        CStr::from_ptr(d.psz_description)
                            .to_string_lossy()
                            .into_owned()
                    };
                    if !id.is_empty() && !out.iter().any(|o| o.id == id) {
                        out.push(AudioDevice { id, name });
                    }
                }
                node = d.p_next;
            }
            if !list.is_null() {
                ffi::libvlc_audio_output_device_list_release(list);
            }
        }
        out
    }

    fn set_audio_device(&mut self, id: &str) {
        // An empty id asks for the default device.
        if let Ok(c) = CString::new(id) {
            unsafe {
                ffi::libvlc_audio_output_device_set(self.player, std::ptr::null(), c.as_ptr())
            };
        }
    }

    fn version(&self) -> String {
        unsafe { CStr::from_ptr(ffi::libvlc_get_version()) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Reads and frees a libVLC track list.
unsafe fn read_tracks(list: *mut ffi::libvlc_track_description_t) -> Vec<TrackInfo> {
    let mut out = Vec::new();
    let mut node = list;
    while !node.is_null() {
        let t = &*node;
        let name = if t.psz_name.is_null() {
            format!("Track {}", t.i_id)
        } else {
            CStr::from_ptr(t.psz_name).to_string_lossy().into_owned()
        };
        out.push(TrackInfo { id: t.i_id, name });
        node = t.p_next;
    }
    if !list.is_null() {
        ffi::libvlc_track_description_list_release(list);
    }
    out
}

/// A file:// URI for a local path, with the characters URIs don't allow escaped.
fn file_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if s.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_uris() {
        assert_eq!(
            super::file_uri(std::path::Path::new("/a b/c.srt")),
            "file:///a%20b/c.srt"
        );
        assert_eq!(
            super::file_uri(std::path::Path::new("C:\\Movies\\x.srt")),
            "file:///C:/Movies/x.srt"
        );
    }
}

// --- vmem callbacks (libVLC threads) -------------------------------------------

unsafe extern "C" fn video_format(
    opaque: *mut *mut c_void,
    chroma: *mut c_char,
    width: *mut c_uint,
    height: *mut c_uint,
    pitches: *mut c_uint,
    lines: *mut c_uint,
) -> c_uint {
    let ctx = &*(*opaque as *const VideoContext);
    let (mut w, mut h) = (*width, *height);
    if w > MAX_WIDTH || h > MAX_HEIGHT {
        let scale = f64::min(MAX_WIDTH as f64 / w as f64, MAX_HEIGHT as f64 / h as f64);
        w = ((w as f64 * scale) as u32) & !1;
        h = ((h as f64 * scale) as u32) & !1;
    }
    std::ptr::copy_nonoverlapping(b"RGBA".as_ptr() as *const c_char, chroma, 4);
    *width = w;
    *height = h;
    *pitches = w * 4;
    *lines = h;

    let _guard = ctx.lock.lock();
    *ctx.buffer.lock() = vec![0; (w * h * 4) as usize];
    *ctx.size.lock() = (w, h);
    ctx.has_video.store(true, Ordering::Release);
    1
}

unsafe extern "C" fn video_cleanup(opaque: *mut c_void) {
    let ctx = &*(opaque as *const VideoContext);
    let _guard = ctx.lock.lock();
    ctx.has_video.store(false, Ordering::Release);
    *ctx.size.lock() = (0, 0);
    ctx.buffer.lock().clear();
}

unsafe extern "C" fn video_lock(opaque: *mut c_void, planes: *mut *mut c_void) -> *mut c_void {
    let ctx = &*(opaque as *const VideoContext);
    // Held until video_unlock; parking_lot lets us release it from there.
    std::mem::forget(ctx.lock.lock());
    let ptr = ctx.buffer.lock().as_mut_ptr();
    *ctx.planes.lock() = ptr;
    *planes = ptr as *mut c_void;
    std::ptr::null_mut()
}

unsafe extern "C" fn video_unlock(
    opaque: *mut c_void,
    _picture: *mut c_void,
    _planes: *const *mut c_void,
) {
    let ctx = &*(opaque as *const VideoContext);
    ctx.lock.force_unlock();
}

unsafe extern "C" fn video_display(opaque: *mut c_void, _picture: *mut c_void) {
    let ctx = &*(opaque as *const VideoContext);
    let frame = {
        let _guard = ctx.lock.lock();
        let (width, height) = *ctx.size.lock();
        if width == 0 {
            return;
        }
        VideoFrame {
            width,
            height,
            rgba: Arc::new(ctx.buffer.lock().clone()),
        }
    };
    if let Some(sink) = ctx.sink.lock().as_ref() {
        sink(frame);
    }
}
