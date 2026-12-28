<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <a href="README.md">Deutsch</a> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <b>English</b>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Pictures, videos and music in one lean, very fast window.**

Window in under 0.1 seconds · over 180 formats · PDF, comics, text and 3D models · overview and duplicate finder · playback with mpv · German and English

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-GPL--3.0-f5a623)

[**Download**](../../releases/latest) · [**All versions**](../../releases) · [**Changelog**](CHANGELOG.en.md)

<sub>Windows 10/11 (64-bit) · setup or portable ZIP · pictures through the Windows codecs and zune-jpeg, video and music through libmpv (mpv and FFmpeg) · no admin rights · German and English interface</sub>

</div>

![Gimbo Viewer with a picture and the film strip](docs/screenshots/bild.png)

## Quick start

1. From [Releases](../../releases/latest) run the **setup** `Gimbo-Viewer-Setup-v….exe` (for your account, no admin rights) or unzip the **ZIP** and run `GimboViewer.exe`.
2. Drag a file or folder into the window, choose **Open …** or paste a link with **Ctrl+V**.
3. Page with the arrow keys, see all files as tiles with **G**, go full screen with **F11** or a double click, find everything else with a **right click**.

> As the default app: the setup adds Gimbo Viewer to *Open with* and to Windows' *Default apps* and opens them at the end if you like. On a SmartScreen warning: *More info* → *Run anyway*.
>
> Videos and music need a processor with AVX2 (Intel from about 2013, AMD from about 2015); pictures, documents and 3D models work without it.

## Features

| Area | What it does |
|---|---|
| **Pictures** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, PSD, EXR, RAW from many cameras (also without a codec, through the embedded preview) and more; zoom at the pointer, 1:1, fit, rotate, mirror, magnifier with pixel colour; correct colours also for pictures with their own colour profile (Display P3, Adobe RGB); HDR photos at full brightness on HDR screens |
| **Editing** | Save the rotation into the JPEG without loss, crop, resize (one picture or all in the folder, if you like with a largest file size and without photo data and place), *Save as*, print, set as desktop background |
| **Tidying up** | Sort out with V (keep) and X (reject), at the end everything goes to the recycle bin or into a folder at once; rename (F2), move or copy to folders (Ctrl+M), undo file actions (Ctrl+Z) |
| **Photos** | Play live and motion photos from iPhone, Pixel and Galaxy (L), where it was taken on the map, compare two pictures with linked zoom (K), slide show (F5), copy the text in a picture (right-click) |
| **Video** | Almost any format with hardware decoding and HDR; preview picture above the seek bar, chapter marks, subtitles and audio tracks (shift them, size and position, two subtitles at once), speed, volume up to 200 % like VLC, single frames, A–B loop, save a piece without loss or as a GIF, save a video frame, picture in picture, sleep timer; DVD and Blu-ray as folder or image |
| **Music** | Cover on a blurred background, title, artist, album, format; song texts from `.lrc` files and tags that follow the music (Y), equaliser with ten sliders (E, for films too), even out loudness, play list from several files, the next song in the folder |
| **Documents** | PDF with Windows' PDF engine, text and source code, fonts as a preview, Office and XPS through the Windows preview; mark and copy text, in PDFs (scanned ones too) through Windows' text recognition; move zoomed PDFs and long lines sideways |
| **Archives** | Page through ZIP, 7z, RAR, TAR, CBZ, CBR and EPUB like a folder, without unpacking them yourself |
| **3D models** | STL, OBJ, PLY, glTF and GLB with Direct3D: rotate, move, zoom, with clean edges |
| **Overview** | All files of the folder as tiles, by month (G), with all subfolders if you like; search by name (Ctrl+F), find equal files and clear them up (D) |
| **Info panel** | Size, file, colour profile, camera, histogram; if you like every detail: each track, tags, chapters, Windows properties, checksum, copy a value with a click; pinned, or only while the mouse is at the right edge |
| **Film strip** | Neighbouring files at the bottom of the window, toggle with T |
| **Resume** | Videos and songs go on where you stopped, with the tracks you had; the start view shows the files opened last. The history can be turned off, cleared or emptied entry by entry |
| **Window** | Opens as last time, fitting the first file or at a size of your own; snap layouts, full screen, always on top, progress and buttons in the taskbar, media keys and Windows media controls; several windows share settings and history, and everything stays reachable when small. The interface suits its size to the screen or stays fixed at 100 to 175 % |
| **Controls** | Put every action on one or two keys of your own or switch it off, choose what the wheel, click, double click, middle and side buttons do (tab *Keys & mouse*); every button tells what it does and its key when you point at it; settings in tabs with a search (Ctrl+F); the right-click menu scrolls in a small window too |
| **Updates** | Checks for new versions with the Gimbo signature; automatic on closing, as a hint only, or off; the changes are listed in the settings |
| **Links** | Direct video and audio links; sites like YouTube with [yt-dlp](https://github.com/yt-dlp/yt-dlp) in the PATH |

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video with the floating control bar"></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Music with cover"></td>
</tr>
<tr>
<td><img src="docs/screenshots/uebersicht.png" alt="Overview of all files as tiles"></td>
<td><img src="docs/screenshots/modell.png" alt="3D model"></td>
</tr>
<tr>
<td><img src="docs/screenshots/info.png" alt="Picture with info panel and histogram"></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Settings"></td>
</tr>
<tr>
<td><img src="docs/screenshots/liedtext.png" alt="Song with its text following the music"></td>
<td><img src="docs/screenshots/aussortieren.png" alt="Sorting out photos with keep and reject"></td>
</tr>
</table>

## Keys

| Key | Pictures | Video and music |
|---|---|---|
| ← → | previous / next file | 5 s back / forward, faster while held (Shift 1 s, Ctrl 1 min) |
| ↑ ↓ | previous / next file (zoomed: move) | louder / softer |
| Space | next file | pause |
| Mouse wheel | zoom (page with Ctrl, can be swapped) | volume (can be set to seek) |
| + − | zoom | volume |
| 0 · 1 · F | fit · 1:1 · fill | — · — · full screen |
| R · Shift+R · H | rotate right · rotate left · mirror | rotate |
| C · K · L · F5 | crop · compare · live photo · slide show | — |
| V · X | sort out: keep · reject | sort out: keep · reject |
| Ctrl+R | resize | — |
| Alt (hold) | magnifier with pixel colour | — |
| M · L · A · S | — | mute · repeat · audio track · subtitles |
| B · Z | — | A–B loop · sleep timer |
| E · Y | — | sound (equaliser) · song text |
| J · N (Shift: earlier) | — | subtitles · sound 0.1 s later |
| , . · [ ] | — | frame back / forward · slower / faster |
| Home · End | first · last file | start · last file |
| Del | to the recycle bin (asks first) | to the recycle bin |
| I · Shift+I · T · G | info panel · all details · film strip · overview | |
| D · Ctrl+F (in the overview) | look for equal files · search by name | |
| F2 · Ctrl+M · Ctrl+Z | rename · move or copy to a folder · undo | |
| F11 or Enter · Esc | full screen on/off · leave full screen, else close | |
| Ctrl+O · Ctrl+Shift+O | open file · open folder | |
| Ctrl+S · Ctrl+Shift+S | save rotation · save as | save video frame |
| Ctrl+C · Ctrl+Shift+C | copy picture · copy path | copy video frame · copy path |
| Ctrl+P | print (PDFs too) | picture in picture |
| Ctrl+V · Ctrl+E · Ctrl+, | paste file or link · show in folder · settings | |

These are the default keys: in the settings tab **Keys & mouse** every action gets keys of your own or is switched off; hints and menu then show your keys.

In PDF and text, Page Up / Page Down and Space turn the pages, **W** switches line wrap for text, **Shift+mouse wheel** moves zoomed PDFs and unwrapped text sideways, **Ctrl+Shift+mouse wheel** zooms PDFs. Mark text by dragging, double click (word), triple click (line), Shift+click and Ctrl+A; Ctrl+C copies the marked text, without a mark the whole text. 3D models turn with dragging or the arrow keys, Shift+drag moves them, Space lets them turn slowly.

## Why it is so fast

- **Native program:** Rust, Win32, Direct2D and Direct3D, no runtime; the EXE is only just over 3 MB.
- **Window in under 0.1 seconds:** the picture is decoded while the window is being made. Drawing starts on the processor, the graphics card takes over seamlessly as soon as its driver is loaded.
- **JPEG twice as fast:** zune-jpeg instead of the Windows decoder, a 9-megapixel photo in about 24 instead of 52 ms; photos with a colour profile and special cases stay with Windows.
- **Only as many pixels as needed:** large JPEGs are scaled to the window while decoding; zooming in brings the full resolution.
- **The neighbours are ready:** the next and previous picture are loaded in the background, paging has no wait.
- **The window never waits:** folders, PDFs, shortcuts, disc images and files on a NAS open in the background; a network drive that first has to wake up does not stop the interface.
- **Video without stutter:** the interface never waits for the player; libmpv loads in the background, mpv keeps its shaders, the second start of a video is faster.

## What works and what does not

- **Formats:** Gimbo Viewer opens pictures through the Windows codecs. If one is missing (for example HEIC without the *HEIF Image Extensions*), FFmpeg in libmpv takes over. Animated GIF and WebP play through mpv. EPS/AI, MIDI and DICOM are not opened.
- **HDR photos:** JPEG with gain map (Pixel, Galaxy and others), HDR AVIF, HDR HEIC and JPEG XR. HEIC photos from an iPhone appear without the HDR part, Windows does not hand it out.
- **Pieces** without loss begin at the key frame before A. Films from MKV and some other formats also end only at the next key frame and become a little longer.
- **Recycle bin:** where Windows has it switched off for a drive, or there is none (USB stick, network drive), Windows deletes for good; the viewer says so and asks first.
- **Office files** show through the preview Windows has for them; without Office or a fitting preview handler the area stays empty.
- **Updates:** Gimbo Viewer installs only packages signed with the Gimbo key. In a portable folder it replaces itself when the folder is writable.
- **Settings** are in `%APPDATA%\Gimbo Viewer`; thumbnails, unpacked archives (up to 8 GB, deleted after three days unopened) and mpv's shader cache in `%LOCALAPPDATA%\Gimbo Viewer\cache`. To remove it, uninstall (or delete the program folder) and delete these two folders.
- **Text recognition** in PDFs and pictures uses the one Windows has, in the languages of your user profile; it runs on your PC, no download. Without the Windows language pack for a language nothing is recognised.
- **Network:** Gimbo Viewer connects only to GitHub for the update check (can be turned off) and to links you open yourself. No account, no telemetry.

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## License and legal

- **License:** [GPL-3.0](LICENSE) or later, without warranty. Changed versions may only be passed on with source code and under the same license.
- **Third-party components:** setup and ZIP contain `libmpv-2.dll` from [mpv](https://mpv.io) with [FFmpeg](https://ffmpeg.org) and other libraries (GPL). The EXE contains windows-rs, zune-jpeg and miniz_oxide (MIT/Apache). Versions and sources are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Only with your own media or with permission** view and share.
- **Trademarks:** Windows is a trademark of Microsoft. Gimbo Viewer is not affiliated with Microsoft or the mpv project.

## Build

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <path to libmpv-2.dll> -Test
```

Needs Rust (stable, MSVC) and `libmpv-2.dll`, for example from the *mpv-dev* package of [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). The script builds `target\release\GimboViewer.exe`, packs the ZIP into `dist\` and with [Inno Setup 6](https://jrsoftware.org/isinfo.php) the setup too. Without a package `cargo build --release` is enough; the DLL must then be next to the EXE. For every new version GitHub Actions builds setup and ZIP as a draft release.

---

<div align="center"><sub>Developed by <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
