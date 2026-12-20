//! A small log of what Waves did, kept in the data folder as `waves.log`
//! (and printed to stderr), so a problem on someone's computer can be read
//! back afterwards.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static LOG: Mutex<Option<File>> = Mutex::new(None);

/// Opens `waves.log` in `dir`, starting it afresh when it has grown past 512 KB.
pub fn init(dir: &Path) {
    let path = dir.join("waves.log");
    let too_big = std::fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024);
    let file = OpenOptions::new()
        .create(true)
        .append(!too_big)
        .write(true)
        .truncate(too_big)
        .open(path);
    if let Ok(file) = file {
        *LOG.lock().unwrap() = Some(file);
    }
}

pub fn line(text: &str) {
    eprintln!("waves: {text}");
    if let Some(file) = LOG.lock().unwrap().as_mut() {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(file, "{now} {text}");
    }
}

/// `wlog!("format", args…)`: one line in the log.
#[macro_export]
macro_rules! wlog {
    ($($arg:tt)*) => { $crate::log::line(&format!($($arg)*)) };
}
