//! Waves desktop app: Slint UI over the Waves playback engine.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot_free::FrameSlot;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use waves_lyrics::LyricsSync;
use waves_player::{MediaEngine, PlaybackState, VideoFrame, VlcEngine};

slint::include_modules!();

/// Latest video frame waiting for the UI thread. Only one hand-off is queued
/// at a time; newer frames replace older ones so the UI never falls behind.
mod parking_lot_free {
    use std::sync::Mutex;
    use waves_player::VideoFrame;

    #[derive(Default)]
    pub struct FrameSlot(Mutex<Option<VideoFrame>>);

    impl FrameSlot {
        pub fn put(&self, f: VideoFrame) {
            *self.0.lock().unwrap() = Some(f);
        }
        pub fn take(&self) -> Option<VideoFrame> {
            self.0.lock().unwrap().take()
        }
    }
}

struct App {
    engine: VlcEngine,
    lyrics: LyricsSync,
    current: Option<PathBuf>,
}

fn format_time(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn open_path(app: &mut App, ui: &AppWindow, path: &Path) {
    match app.engine.open(path) {
        Ok(()) => {
            app.engine.play();
            app.current = Some(path.to_path_buf());
            let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            ui.set_track_title(title.into());
            let folder = path.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            ui.set_track_subtitle(folder.into());
            ui.set_has_track(true);
            ui.set_status_message(SharedString::new());

            app.lyrics = LyricsSync::load_sidecar(path).unwrap_or_default();
            let rows: Vec<LyricRow> = app.lyrics.lyrics.lines.iter().map(|l| LyricRow { text: l.text.clone().into() }).collect();
            ui.set_lyrics(ModelRc::new(VecModel::from(rows)));
            ui.set_plain_lyrics(app.lyrics.plain.clone().unwrap_or_default().into());
            ui.set_current_line(-1);
        }
        Err(e) => ui.set_status_message(e.to_string().into()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --smoke-test <seconds>: run, then quit and print what happened (used by CI).
    let smoke_secs: Option<u64> = args.iter().position(|a| a == "--smoke-test").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
    let file_arg = args.iter().find(|a| !a.starts_with("--") && Path::new(a).exists()).map(PathBuf::from);

    let ui = AppWindow::new()?;
    let engine = match VlcEngine::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{e}");
            return Err(e.into());
        }
    };
    ui.set_engine_version(engine.version().into());

    let frames_seen = Arc::new(AtomicU64::new(0));
    let slot = Arc::new(FrameSlot::default());
    let pending = Arc::new(AtomicBool::new(false));

    let app = Rc::new(RefCell::new(App { engine, lyrics: LyricsSync::default(), current: None }));

    // Video frames: engine thread -> UI thread, coalesced.
    {
        let weak = ui.as_weak();
        let slot = slot.clone();
        let pending = pending.clone();
        let frames_seen = frames_seen.clone();
        app.borrow_mut().engine.set_video_sink(Box::new(move |frame: VideoFrame| {
            frames_seen.fetch_add(1, Ordering::Relaxed);
            slot.put(frame);
            if pending.swap(true, Ordering::AcqRel) {
                return; // a hand-off is already queued; it will pick up this frame
            }
            let slot = slot.clone();
            let pending = pending.clone();
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                pending.store(false, Ordering::Release);
                if let (Some(ui), Some(f)) = (weak.upgrade(), slot.take()) {
                    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&f.rgba, f.width, f.height);
                    ui.set_video_frame(Image::from_rgba8(buffer));
                }
            });
        }));
    }

    ui.on_toggle_play({
        let app = app.clone();
        move || app.borrow_mut().engine.toggle()
    });
    ui.on_seek({
        let app = app.clone();
        move |ms| app.borrow_mut().engine.seek(ms.max(0.0) as u64)
    });
    ui.on_volume_changed({
        let app = app.clone();
        move |v| app.borrow_mut().engine.set_volume(v.round() as u32)
    });
    ui.on_lyric_clicked({
        let app = app.clone();
        move |i| {
            let mut a = app.borrow_mut();
            if let Some(t) = a.lyrics.time_of(i as usize) {
                a.engine.seek(t);
            }
        }
    });
    ui.on_open_file({
        let app = app.clone();
        let weak = ui.as_weak();
        move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Media", &["mp3", "m4a", "aac", "flac", "ogg", "opus", "wav", "wma", "mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "mpg", "ts"])
                .add_filter("All files", &["*"])
                .pick_file();
            if let (Some(path), Some(ui)) = (picked, weak.upgrade()) {
                open_path(&mut app.borrow_mut(), &ui, &path);
            }
        }
    });

    app.borrow_mut().engine.set_volume(80);
    if let Some(path) = &file_arg {
        open_path(&mut app.borrow_mut(), &ui, path);
    }

    // Poll the engine for the clock and state; drive lyrics from the player's time.
    let timer = slint::Timer::default();
    {
        let app = app.clone();
        let weak = ui.as_weak();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut a = app.borrow_mut();
            let pos = a.engine.position_ms();
            let dur = a.engine.duration_ms();
            let state = a.engine.state();
            ui.set_position_ms(pos as f32);
            ui.set_duration_ms(dur as f32);
            ui.set_position_text(format_time(pos).into());
            ui.set_duration_text(format_time(dur).into());
            ui.set_playing(matches!(state, PlaybackState::Playing | PlaybackState::Opening));
            ui.set_has_video(a.engine.has_video());
            if state == PlaybackState::Error {
                ui.set_status_message("Waves couldn't play this file.".into());
            }
            if let Some(changed) = a.lyrics.update(pos) {
                ui.set_current_line(changed.map(|i| i as i32).unwrap_or(-1));
            }
        });
    }

    let _quit_timer = smoke_secs.map(|secs| {
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_secs(secs), || {
            let _ = slint::quit_event_loop();
        });
        t
    });

    ui.run()?;

    if smoke_secs.is_some() {
        let a = app.borrow();
        let report = format!(
            "smoke-test: engine=libVLC {} frames={} position_ms={} lyric_line={:?}",
            a.engine.version(),
            frames_seen.load(Ordering::Relaxed),
            a.engine.position_ms(),
            a.lyrics.current()
        );
        println!("{report}");
        // A Windows GUI app may have no console, so CI can ask for a file too.
        if let Ok(path) = std::env::var("WAVES_SMOKE_OUT") {
            let _ = std::fs::write(path, &report);
        }
    }
    Ok(())
}
