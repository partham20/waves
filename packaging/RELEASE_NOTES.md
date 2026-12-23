Waves is a music-first media player for Windows: your library by song, album and artist, a big Now playing view with synced lyrics, and VLC's playback engine underneath, so it plays what VLC plays.

## Download

- **Waves-Setup-0.3.0.exe**: the installer. It installs for your user only (no administrator prompt), adds a Start menu entry, and can add a desktop shortcut and "Open with Waves" for music and video files. Uninstall from Windows Settings.
- **Waves-0.3.0-windows-x64.zip**: the same app without installing. Extract the zip first, then run `Waves.exe` from the extracted folder.

The installer isn't signed yet, so Windows may warn about an unknown publisher: choose **More info**, then **Run anyway**.

## What's new in 0.3.0

- **Themes:** a theme file can change every colour, the font, text and lyrics sizes, corners and the player bar. In Settings > Appearance, **New from this look** writes your current look to a file with a note on every setting; edit it in any text editor and save, and Waves updates at once. Or choose **Edit in Waves** to change every colour, the font and the sizes on one page, saved as you go.
- **Lyrics timing:** lyrics a little early or late? **Sooner** and **Later** on Now playing (or `]` and `[`) move them half a second at a time, and Waves remembers it for that song.
- **Folder watching:** songs you add, change or delete in your music folders show up by themselves a couple of seconds later.
- **New layout:** a Home page with a greeting, quick picks and shelves, a Your Library panel on the left (Playlists, Albums, Artists), and a Now playing panel on the right with the cover, lyrics and what's next.
- **Liked Songs:** the heart on any song, the player bar or the Now playing panel.
- **Your look:** in Settings > Appearance, pick the Dark, Black or Light theme, an accent colour (or one from the album cover), text size and rounded or square corners.
- **Search** shows songs, albums and artists together, and album, artist and playlist pages have a cover-coloured header.
- A playing video keeps going in the Now playing panel while you browse.
- **Fixed:** Watch the video did nothing when the file next to a song was audio only (like a leftover `.webm` from a download). Waves now notices and finds the video on YouTube instead, says when it's looking, and gives up on a lookup after a minute.
- Narrow windows hide the Now playing panel so the page has room.

## What's in it

- **Library:** choose your music folders; Waves reads tags and covers and shows Songs, Albums, Artists and Videos, with search.
- **Lyrics:** synced `.lrc` files next to your songs, word-by-word highlighting for files that time single words, and lyrics from LRCLIB for songs without a file (can be turned off in Settings).
- **Song videos:** play a video file that sits next to the song, or find the song's video on YouTube (through yt-dlp, included), picking up where the song was, with the lyrics as captions. Open link… plays any YouTube link.
- **Playing:** queue with Play next and Add to queue, shuffle and repeat, playlists, a 10-band equalizer with presets, output device choice, speed from 0.5× to 2×, audio track and subtitle choice, full-screen video, media keys and the Windows media overlay.

Keyboard: Space play/pause, F full screen, Esc leave full screen, Left/Right skip 5 s, Up/Down volume, N next, P previous, ] lyrics sooner, [ lyrics later.

## Credits

Waves is free software under the GNU GPL, version 3 or later. It plays media with libVLC from the VideoLAN project, draws its window with Slint, finds web video with yt-dlp, and gets online lyrics from LRCLIB. See `THIRD_PARTY_NOTICES.md` in the download. Waves is not affiliated with VideoLAN.

The earlier C++/Qt version of Waves is kept on the `cpp-legacy` branch.
