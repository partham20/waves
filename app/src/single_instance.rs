//! One Waves window: opening a file while Waves runs (from Explorer's
//! "Open with", say) hands it to the running window instead of starting a
//! second one. Uses a local socket (a named pipe on Windows) that only this
//! user's programs can reach.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

use interprocess::local_socket::{prelude::*, GenericNamespaced, ListenerOptions, Stream};

fn socket_name() -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let user: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    format!("waves-player-{user}.sock")
}

/// Sends the files to a running Waves. True if one took them, so this
/// process can quit.
pub fn hand_over(files: &[PathBuf]) -> bool {
    let Ok(name) = socket_name().to_ns_name::<GenericNamespaced>() else {
        return false;
    };
    let Ok(mut conn) = Stream::connect(name) else {
        return false;
    };
    let mut msg = String::from("WAVES1\n");
    for f in files {
        // Full paths: the running Waves has its own working folder.
        let full = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
        msg.push_str(&full.to_string_lossy());
        msg.push('\n');
    }
    msg.push('\n');
    conn.write_all(msg.as_bytes()).is_ok() && conn.flush().is_ok()
}

/// Listens for files from later launches; `on_files` runs on a worker
/// thread for each launch (an empty list means "show the window").
pub fn listen(on_files: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let Ok(name) = socket_name().to_ns_name::<GenericNamespaced>() else {
        return;
    };
    let Ok(listener) = ListenerOptions::new().name(name).create_sync() else {
        return;
    };
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut reader = BufReader::new(conn);
            let mut header = String::new();
            if reader.read_line(&mut header).is_err() || header.trim_end() != "WAVES1" {
                continue;
            }
            let mut files = Vec::new();
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                let path = line.trim_end_matches(['\r', '\n']);
                if path.is_empty() {
                    break;
                }
                files.push(PathBuf::from(path));
                line.clear();
            }
            on_files(files);
        }
    });
}
