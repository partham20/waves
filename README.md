# Waves

A music-first media player: your library by song, album and artist, a big now-playing view with synced lyrics from `.lrc` files, and VLC's playback engine underneath, so it plays what VLC plays.

Waves is written in Rust. The earlier C++/Qt version is kept on the [`cpp-legacy`](https://github.com/partham20/waves/tree/cpp-legacy) branch.

**Download:** the installer and a zip are on the [Releases page](https://github.com/partham20/waves/releases).

## Stack

| Part | Choice |
| --- | --- |
| UI | [Slint](https://slint.dev) (native, GPL option) |
| Playback | libVLC 3, through a small hand-written FFI behind a `MediaEngine` trait |
| Video | libVLC memory callbacks, RGBA frames drawn by Slint inside the window |
| Lyrics | `crates/lyrics`: LRC parser + sync driven by the player clock |
| Library | `crates/library`: lofty tags, rusqlite, notify (folder watching) |

Workspace: `crates/lyrics`, `crates/player-core`, `crates/library`, `app`.

## Status

Working now:

- **Layout:** a Home page (greeting, quick picks, Jump back in, your playlists, albums, artists), a Your Library panel on the left with Playlists, Albums and Artists filters, and a Now playing panel on the right with the cover, lyrics and what's next. Search covers songs, albums and artists.
- **Appearance:** in Settings, pick the Dark, Black or Light theme, an accent colour (or take it from the album cover), text size and rounded or square corners, and turn the cover-coloured background and the right panel on or off. For everything else there are **theme files** (below).
- **Liked Songs:** the heart on any song, the player bar or the Now playing panel adds it to Liked Songs.
- **Library:** pick your music folders; Waves reads tags and covers (lofty) into a local SQLite database. Songs, Albums and Artists views, album and artist pages, search. Waves watches the folders, so songs you add, change or delete outside Waves show up by themselves a couple of seconds later (Rescan still works by hand).
- **Now playing:** big cover, synced `.lrc` lyrics (click a line to jump), background tinted from the cover. Lyrics a little early or late? **Sooner** and **Later** move them half a second at a time, and Waves remembers it for that song.
- **Queue:** shuffle, repeat, repeat-one, a Queue page to jump, remove or clear. Right-click any song for Play next, Add to queue, Go to album, Go to artist, Show in folder.
- **Video:** plays inside the window; double-click or press F for full screen, where the controls hide after a moment. Go to another page and it keeps playing in the Now playing panel.

Keyboard: Space play/pause, F or F11 full screen, Esc leave full screen, Left/Right seek 5 s, Up/Down volume, N next, P previous, ] lyrics sooner, [ lyrics later.

- **Song videos:** on Now playing, **Watch the video** plays a video file that sits next to the song with the same name (`City Lights.mp4` beside `City Lights.mp3`). Without one, **Find the video on YouTube** streams it through yt-dlp. Either way it picks up where the song was, the lyrics show as captions, and **Back to the song** returns to the audio.
- **Open link…:** paste a YouTube link (or any stream address) to play it.

- **Playlists:** create them from the sidebar, add songs by right-clicking (Add to playlist), reorder with Move up/down, rename or delete. The Queue page can save the queue as a playlist.
- **Sound:** in Settings, choose the output device and turn on the 10-band equalizer with VLC's presets.
- **Remembers** volume, shuffle, repeat, equalizer, output device and how Waves looks.
- **Media keys:** keyboard media keys and the Windows media overlay (MPRIS on Linux) play, pause and skip.

- **Videos page:** video files in your folders, with thumbnails Waves makes in the background.
- **Speed, audio track, subtitles:** the 1× button on the player bar opens speed (0.5× to 2×), the audio track and subtitle choice, and loading a subtitle file. A subtitle file with the same name as the video loads by itself.

- **Lyrics online:** a song with no `.lrc` file gets its lyrics from [LRCLIB](https://lrclib.net) (only title, artist, album and length are sent), kept on your computer afterwards. Turn it off in Settings.
- **Word-by-word lyrics:** `.lrc` files with word timings (`<mm:ss.xx>word`, "enhanced LRC") light up each word as it's sung.
- **One window:** opening a file while Waves is running (Open with, or double-click) plays it in the open window. Start with `--new-window` for a second one.
- **Installer:** `Waves-Setup-<version>.exe` installs for your user only (no administrator prompt), with a Start menu entry, an optional desktop shortcut and "Open with Waves" for music and video files. Uninstall from Windows Settings.

## Themes

A theme file can change every colour Waves draws with, the font, text and lyrics sizes, the corners and the player bar's height. In **Settings > Appearance**, choose **New from this look**: Waves writes the current look into `my-theme.toml` in its themes folder, with every setting and a note on each, and opens the folder. Edit it in any text editor and save: Waves updates at once. Choose a theme from the **Theme file** list, or **None** to go back to the Appearance settings. Or choose **Edit in Waves**: a page lists every colour with its swatch, the font and every size, and each change is saved to the theme file as you make it.

A theme only needs the lines it changes; the rest comes from Appearance:

```toml
base = "dark"                # start from "dark", "black" or "light"

[colors]
accent = "#ff5577"           # or "cover" for the album art's colour
background = "#15161a"
lyric-current = "#ffffff"
lyric-past = "#55565c"

[fonts]
family = "JetBrains Mono"    # "" for the system font
scale = 1.1
lyrics-size = 36

[shape]
radius = 0
cover-radius = 0

[layout]
player-bar-height = 64
cover-colours = false
```

Colours: `accent`, `on-accent`, `base`, `background`, `sidebar`, `surface`, `surface-hover`, `surface-active`, `player-bar`, `border`, `text`, `text-secondary`, `text-muted`, `scrim`, `placeholder-top`, `placeholder-bottom`, `lyric-current`, `lyric-sung`, `lyric-past`, `lyric-upcoming`. A line Waves can't use is skipped and named under the list in Settings; a file with a syntax mistake keeps the last version that worked showing.

The themes folder is `%APPDATA%\Waves\data\themes` on Windows and `~/.local/share/waves/themes` on Linux.

## Running on Windows

The easiest way is the installer, `Waves-Setup-<version>.exe`. Windows may warn that it's from an unknown publisher, because it isn't signed yet: choose **More info**, then **Run anyway**. Or use the zip: right-click it and choose **Extract All**, then run `Waves.exe` from the extracted `Waves` folder (not from inside the zip). You can pass a file: `Waves.exe "song.mp3"`, or use **Open file…**.

If the window stays blank on a PC without proper graphics drivers, start it with the software renderer: set `SLINT_BACKEND=winit-software`.

## Building

Linux: `sudo apt install libvlc-dev vlc-plugin-base libfontconfig1-dev libxkbcommon-dev`, then `cargo run --release -- some.mp3`.

Windows: install Rust (MSVC), download VLC 3.0.x win64 from VideoLAN, set `LIBVLC_LIB_DIR` to its `sdk\lib` folder, `cargo build --release`, and copy `libvlc.dll`, `libvlccore.dll` and `plugins\` next to `target\release\Waves.exe`. CI does this in `.github/workflows/rust.yml`.

## Licence

GPL-3.0-or-later. Uses libVLC from the VideoLAN project (LGPL-2.1+) and Slint (used under its GPLv3 licence). "VLC" and the cone icon are trademarks of VideoLAN; Waves is not affiliated with VideoLAN.
