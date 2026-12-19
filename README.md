# Waves (Rust)

A music-first media player: your library by song, album and artist, a big now-playing view with synced lyrics from `.lrc` files, and VLC's playback engine underneath, so it plays what VLC plays.

This `rust` branch is the Rust rewrite. The C++/Qt version on `main` stays the working player until this branch catches up.

## Stack

| Part | Choice |
| --- | --- |
| UI | [Slint](https://slint.dev) (native, GPL option) |
| Playback | libVLC 3, through a small hand-written FFI behind a `MediaEngine` trait |
| Video | libVLC memory callbacks, RGBA frames drawn by Slint inside the window |
| Lyrics | `crates/lyrics`: LRC parser + sync driven by the player clock |
| Library | `crates/library` (next): lofty tags, rusqlite, notify |

Workspace: `crates/lyrics`, `crates/player-core`, `crates/library`, `app`.

## Status

Proof of the hard part: video from libVLC plays inside the Slint window with UI drawn over it, and `.lrc` lyrics follow the player's clock. Library, playlists and the rest of the screens come next.

## Running on Windows

Download the build, right-click the zip and choose **Extract All**, then run `Waves.exe` from the extracted `Waves` folder (not from inside the zip). You can pass a file: `Waves.exe "song.mp3"`, or use **Open file…**.

If the window stays blank on a PC without proper graphics drivers, start it with the software renderer: set `SLINT_BACKEND=winit-software`.

## Building

Linux: `sudo apt install libvlc-dev vlc-plugin-base libfontconfig1-dev libxkbcommon-dev`, then `cargo run --release -- some.mp3`.

Windows: install Rust (MSVC), download VLC 3.0.x win64 from VideoLAN, set `LIBVLC_LIB_DIR` to its `sdk\lib` folder, `cargo build --release`, and copy `libvlc.dll`, `libvlccore.dll` and `plugins\` next to `target\release\Waves.exe`. CI does this in `.github/workflows/rust.yml`.

## Licence

GPL-3.0-or-later. Uses libVLC from the VideoLAN project (LGPL-2.1+) and Slint (used under its GPLv3 licence). "VLC" and the cone icon are trademarks of VideoLAN; Waves is not affiliated with VideoLAN.
