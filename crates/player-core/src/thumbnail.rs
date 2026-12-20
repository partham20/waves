//! Grabs one picture from a video, for thumbnails. Uses its own silent
//! libVLC player, so it can run on a worker thread while music plays.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::engine::{EngineError, MediaEngine, PlaybackState, VideoFrame};
use crate::vlc::VlcEngine;

pub struct FrameGrabber {
    engine: VlcEngine,
    latest: Arc<Mutex<Option<VideoFrame>>>,
    frames: Arc<AtomicU64>,
    duration_ms: u64,
}

impl FrameGrabber {
    pub fn new() -> Result<Self, EngineError> {
        let mut engine = VlcEngine::with_args(&[
            "--no-audio",
            "--no-sub-autodetect-file",
            "--no-spu",
            "--avcodec-hw=none",
        ])?;
        let latest: Arc<Mutex<Option<VideoFrame>>> = Arc::default();
        let frames = Arc::new(AtomicU64::new(0));
        {
            let (latest, frames) = (latest.clone(), frames.clone());
            engine.set_video_sink(Box::new(move |f| {
                *latest.lock().unwrap() = Some(f);
                frames.fetch_add(1, Ordering::Release);
            }));
        }
        Ok(FrameGrabber {
            engine,
            latest,
            frames,
            duration_ms: 0,
        })
    }

    fn wait(&self, timeout: Duration, mut done: impl FnMut(&Self) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if done(self) {
                return true;
            }
            if matches!(
                self.engine.state(),
                PlaybackState::Error | PlaybackState::Ended
            ) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        false
    }

    /// A picture from a fifth of the way in (at most a minute in, past
    /// most intros), or None if the file has no video or takes too long.
    pub fn grab(&mut self, path: &Path) -> Option<VideoFrame> {
        self.engine.open(path).ok()?;
        *self.latest.lock().unwrap() = None;
        self.engine.play();
        let ok = self.wait(Duration::from_secs(8), |g| {
            g.frames.load(Ordering::Acquire) > 0 && g.engine.duration_ms() > 0
        });
        let mut frame = None;
        self.duration_ms = self.engine.duration_ms();
        if ok {
            let at = (self.engine.duration_ms() / 5).min(60_000);
            let before = self.frames.load(Ordering::Acquire);
            self.engine.seek(at);
            // A couple of frames after the seek, so it isn't a half-decoded one.
            self.wait(Duration::from_secs(4), |g| {
                g.frames.load(Ordering::Acquire) >= before + 3
            });
            frame = self.latest.lock().unwrap().take();
        }
        self.engine.stop();
        frame
    }

    /// The length of the video `grab` last opened (0 if unknown).
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }
}
