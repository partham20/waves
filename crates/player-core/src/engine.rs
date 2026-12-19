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
    #[error("the playback engine could not start (is libVLC and its plugins folder next to Waves?)")]
    Init,
    #[error("could not open {0}")]
    Open(String),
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

    /// Where decoded video goes. Without a sink the engine may open its own window.
    fn set_video_sink(&mut self, sink: VideoSink);

    fn version(&self) -> String;
}
