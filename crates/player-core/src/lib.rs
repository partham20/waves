//! Waves' playback engine.
//!
//! The UI talks to [`MediaEngine`] only, so the engine behind it (libVLC today)
//! can change without touching the interface.

mod engine;
mod thumbnail;
mod vlc;

pub use engine::{
    AudioDevice, EngineError, Equalizer, EqualizerInfo, MediaEngine, PlaybackState, TrackInfo,
    VideoFrame, VideoSink,
};
pub use thumbnail::FrameGrabber;
pub use vlc::VlcEngine;
