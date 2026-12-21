<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <a href="README.md">Deutsch</a> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <b>English</b>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Pictures, videos and music in one lean, very fast window.**

Window in under 0.1 seconds · almost every picture, video and audio format · film strip and info panel · playback with mpv · German and English

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-GPL--3.0-f5a623)

[**Download**](../../releases/latest) · [**All versions**](../../releases) · [**Changes**](CHANGELOG.en.md)

<sub>Windows 10/11 (64-bit) · portable ZIP · pictures through the Windows codecs, video and music through libmpv (mpv and FFmpeg) · no admin rights · German and English interface</sub>

</div>

![Gimbo Viewer with a picture and the film strip](docs/screenshots/bild.png)

## Quick start

1. Unpack the **ZIP** from [Releases](../../releases/latest) and start `GimboViewer.exe`.
2. Drop a file or folder on the window, choose **Open …** or paste a link with **Ctrl+V**.
3. Browse with the arrow keys, go full screen with **F11** or a double click, and **right-click** for everything else.

> As the default app: in Explorer right-click a file → *Open with* → *Choose another app* → `GimboViewer.exe`. On a SmartScreen warning: *More info* → *Run anyway*.

## Features

| Area | What it does |
|---|---|
| **Pictures** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, RAW from many cameras and more; zoom at the mouse pointer, 1:1, fit, rotate, mirror |
| **Video** | Almost every format with hardware decoding; choose subtitles and audio tracks, chapters, speed, single frames, repeat |
| **Music** | Cover on a blurred backdrop, title, artist, album, format; on request the next song in the folder plays |
| **Film strip** | Neighbouring files at the bottom of the window, toggled with T |
| **Info panel** | Size, file, colour profile, capture data and histogram; for video and music tracks, codecs and bit rates |
| **Folders** | Browses all pictures, videos and songs of a folder, sorted by name, date or size |
| **Resume** | Videos and songs continue where you stopped; the start view lists recently opened files |
| **Clipboard and files** | Copy the picture or video frame, copy the path, show in folder, move to the recycle bin |
| **Window** | Fits the first media, snap layouts, full screen, always on top; the controls hide after a moment |
| **Links** | Direct video and audio links; sites like YouTube with [yt-dlp](https://github.com/yt-dlp/yt-dlp) on the PATH |

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video with the floating control bar"></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Music with cover"></td>
</tr>
<tr>
<td><img src="docs/screenshots/info.png" alt="Picture with info panel and histogram"></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Settings"></td>
</tr>
</table>

<sub>The screenshots show the German interface; the program follows the Windows language.</sub>

## Keys

| Key | Pictures | Video and music |
|---|---|---|
| ← → | previous / next file | 5 s back / forward (Shift 1 s, Ctrl 1 min) |
| ↑ ↓ | previous / next file (zoomed: pan) | louder / quieter |
| Space | next file | pause |
| Mouse wheel | zoom (with Ctrl browse, can be swapped) | volume |
| + − | zoom | volume |
| 0 · 1 · F | fit · 1:1 · fill | — · — · full screen |
| R · Shift+R · H | rotate right · rotate left · mirror | rotate |
| M · L · A · S | — | mute · repeat · audio track · subtitles |
| , . · [ ] | — | frame back / forward · slower / faster |
| Home · End | first · last file | start · last file |
| Del | to the recycle bin (asks first) | to the recycle bin |
| I · T | info panel · film strip | info panel |
| F11 or Enter · Esc | full screen on/off · leave full screen, otherwise close | |
| Ctrl+O · Ctrl+Shift+O | open file · open folder | |
| Ctrl+C · Ctrl+Shift+C | copy picture · copy path | copy video frame · copy path |
| Ctrl+V · Ctrl+E · Ctrl+, | paste file or link · show in folder · settings | |

## Why it is so fast

- **Native program:** Rust, Win32 and Direct2D, no runtime; the EXE is under 1 MB.
- **Window in under 0.1 seconds:** The picture is decoded while the window is still being created. Drawing starts on the processor, and the graphics card takes over seamlessly once its driver has loaded.
- **Only as many pixels as needed:** Large JPEGs are scaled to the window while they are decoded; zooming in brings the full resolution.
- **The neighbours are ready:** The next and previous picture load in the background, so browsing never waits.
- **Video without stutter:** The interface never waits for the player; mpv keeps its shaders, so the second start of a video is faster.

## What works and what does not

- **Formats:** Gimbo Viewer opens pictures with the Windows codecs. If one is missing (for example HEIC without the *HEIF Image Extensions*), FFmpeg in libmpv takes over. Animated GIF and WebP play through mpv.
- **No file associations:** Gimbo Viewer does not register itself as the default app; that stays your choice under *Open with*.
- **No update check yet:** New versions are on [Releases](../../releases).
- **Settings** are in `%APPDATA%\Gimbo Viewer`, thumbnails and mpv's shader cache in `%LOCALAPPDATA%\Gimbo Viewer\cache`. To remove everything, delete the program folder and these two.
- **Network:** Gimbo Viewer only connects to links you open yourself. No account, no telemetry.

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## License and legal

- **License:** [GPL-3.0](LICENSE) or later, without warranty. Modified versions may only be shared with their source code and under the same license.
- **Third-party components:** The ZIP contains `libmpv-2.dll` from [mpv](https://mpv.io) with [FFmpeg](https://ffmpeg.org) and further libraries (GPL). Versions and sources are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Only with your own media or with permission:** view and share them that way.
- **Trademarks:** Windows is a trademark of Microsoft. Gimbo Viewer is not affiliated with Microsoft or the mpv project.

## Build

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <path to libmpv-2.dll>
```

Needs Rust (stable, MSVC) and `libmpv-2.dll`, for example from the *mpv-dev* package of [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). The script builds `target\release\GimboViewer.exe` and packs the ZIP into `dist\`. Without the ZIP, `cargo build --release` is enough; the DLL then has to sit next to the EXE.

---

<div align="center"><sub>Developed by <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
