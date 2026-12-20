use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Opening,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error,
}

/// One decoded video picture, 8-bit RGBA, rows packed without padding.
#[derive(Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

/// Receives video frames on the engine's own thread. Keep it quick: copy or
/// hand the frame to the UI thread and return.
pub type VideoSink = Box<dyn Fn(VideoFrame) + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(
        "the playback engine could not start (is libVLC and its plugins folder next to Waves?)"
    )]
    Init,
    #[error("could not open {0}")]
    Open(String),
}

/// An equalizer setting: preamp and one gain per band, in dB (-20 to 20).
#[derive(Debug, Clone, PartialEq)]
pub struct Equalizer {
    pub preamp: f32,
    pub bands: Vec<f32>,
}

/// The engine's equalizer: its bands and built-in presets.
#[derive(Debug, Clone, Default)]
pub struct EqualizerInfo {
    pub band_hz: Vec<f32>,
    pub presets: Vec<(String, Equalizer)>,
}

/// A place sound can go, like speakers or headphones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    /// Pass this back to `set_audio_device`. Empty means the system default.
    pub id: String,
    pub name: String,
}

/// An audio or subtitle track inside a media file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInfo {
    /// Pass back to the matching `set_*_track`. -1 means "off" for subtitles.
    pub id: i32,
    pub name: String,
}

/// What Waves needs from a playback engine.
pub trait MediaEngine: Send {
    fn open(&mut self, path: &Path) -> Result<(), EngineError>;
    /// Opens a network stream. `audio` is a separate audio stream to play with
    /// it (web video often comes as video-only plus audio-only streams).
    fn open_location(&mut self, url: &str, audio: Option<&str>) -> Result<(), EngineError>;
    fn play(&mut self);
    fn pause(&mut self);
    fn toggle(&mut self) {
        if self.state() == PlaybackState::Playing {
            self.pause()
        } else {
            self.play()
        }
    }
    fn stop(&mut self);
    fn seek(&mut self, position_ms: u64);
    fn set_volume(&mut self, percent: u32);

    fn state(&self) -> PlaybackState;
    fn position_ms(&self) -> u64;
    fn duration_ms(&self) -> u64;
    fn has_video(&self) -> bool;

    /// Playback speed: 1.0 is normal.
    fn set_rate(&mut self, rate: f32);
    fn audio_tracks(&self) -> Vec<TrackInfo>;
    fn audio_track(&self) -> i32;
    fn set_audio_track(&mut self, id: i32);
    fn subtitle_tracks(&self) -> Vec<TrackInfo>;
    fn subtitle_track(&self) -> i32;
    fn set_subtitle_track(&mut self, id: i32);
    /// Adds a subtitle file (.srt, .ass, ...) to what's playing and shows it.
    fn add_subtitle_file(&mut self, path: &Path) -> Result<(), EngineError>;

    fn equalizer_info(&self) -> EqualizerInfo;
    /// None turns the equalizer off.
    fn set_equalizer(&mut self, eq: Option<&Equalizer>);
    fn audio_devices(&mut self) -> Vec<AudioDevice>;
    fn set_audio_device(&mut self, id: &str);

    /// Where decoded video goes. Without a sink the engine may open its own window.
    fn set_video_sink(&mut self, sink: VideoSink);

    fn version(&self) -> String;
}
