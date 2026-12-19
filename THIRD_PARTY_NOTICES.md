# Third-party software in Waves

Waves itself is licensed under the GNU General Public License, version 3 or later.
The Windows package also contains:

| Component | Licence | Source |
| --- | --- | --- |
| libVLC and VLC plugins (VideoLAN) | LGPL-2.1-or-later; some plugins GPL-2.0-or-later | https://code.videolan.org/videolan/vlc |
| Slint | GPL-3.0-only (one of Slint's licence options) | https://github.com/slint-ui/slint |
| Rust crates (see Cargo.lock) | MIT / Apache-2.0 and compatible | https://crates.io |

"VLC" and the VLC cone logo are trademarks of VideoLAN. Waves is an independent project and is not affiliated with or endorsed by VideoLAN.

## yt-dlp

The Windows download includes `yt-dlp.exe`, a separate program that Waves runs to find song videos on YouTube and to open web links. yt-dlp is released into the public domain under the Unlicense; its licence is in `licenses/yt-dlp-LICENSE.txt`. Source: https://github.com/yt-dlp/yt-dlp. Settings has an "Update yt-dlp" button, because YouTube changes often.

## souvlaki

Media keys and system media controls use the souvlaki crate (MIT licence), https://github.com/Sinono3/souvlaki.
