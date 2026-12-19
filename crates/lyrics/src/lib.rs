//! Synced lyrics for Waves: parse `.lrc` files and find the line to show
//! for a playback position.

mod parser;
mod sync;

pub use parser::{decode, parse, LyricLine, LyricWord, Lyrics};
pub use sync::{find_sidecar, LyricsSync};
