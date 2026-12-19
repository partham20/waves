# Waves

A music-first media player built on libVLC: your library by song, album and artist, a big now-playing view with synced lyrics from `.lrc` files, and VLC's playback engine underneath, so it plays what VLC plays.

Status: milestones 1 and 2 (library, playback, synced lyrics, video, playlists, search). Polish and an installer come next.

## Features so far

- Scans your music folders with TagLib (tags and embedded covers), stored in SQLite.
- Songs, Albums and Artists views, album and artist pages.
- Player bar with shuffle, repeat, seek and volume; play queue.
- Now playing view with synced lyrics from `<song name>.lrc` next to the file, falling back to lyrics in the tags. Click a line to jump there.
- Video plays inside the Waves window: full screen (F11 or double-click), playback speed, audio and subtitle tracks, external subtitle files, fit or fill.
- Videos view listing video files found in your folders.
- Playlists: create, add songs from any list (right-click), reorder by removing and adding, rename, delete, import and export `.m3u8`.
- Search across artists, albums, songs and videos (Ctrl+F).
- Open files with Ctrl+O, drag them onto the window, or "Open with Waves".

Keyboard: Space play/pause, Ctrl+Left/Right previous/next, Shift+Left/Right seek 10 s, Ctrl+Up/Down volume, Ctrl+L lyrics, Ctrl+F search, Ctrl+O open, F11 full screen.

## Running on Windows

Download `Waves-windows-x64.zip`, right-click it and choose **Extract All**, then open the extracted `Waves` folder and run `Waves.exe`. Don't run it from inside the zip: Windows then can't see the DLLs next to it and reports them as missing.

## Building

Needs CMake 3.21+, Qt 6.4+ (6.8 LTS for release builds), libVLC 3.0 and TagLib.

Linux (Ubuntu 24.04):

```
sudo apt install qt6-base-dev qt6-declarative-dev qt6-svg-dev libvlc-dev vlc-plugin-base libtag1-dev ninja-build
cmake -S . -B build -G Ninja && cmake --build build && ctest --test-dir build
```

Windows: run `powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1` from the repo. It needs Visual Studio 2022 (or Build Tools) with C++, Git and Python, downloads Qt 6.8, TagLib and libVLC into `.deps\`, and leaves a ready-to-run `dist\Waves\Waves.exe`. CI does the same in `.github/workflows/build.yml`: MSVC, Qt from the install-qt action, TagLib from vcpkg and VideoLAN's official libVLC SDK (`-DLIBVLC_SDK_DIR=<vlc>/sdk`).

## Licence

Waves is free software under the GNU GPL, version 3 or later (see `LICENSE`). It uses libVLC from the VideoLAN project (LGPL-2.1+), Qt (LGPL-3) and TagLib (LGPL-2.1/MPL-1.1). "VLC" and the cone icon are trademarks of VideoLAN; Waves is not affiliated with VideoLAN.
