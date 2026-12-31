<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <a href="README.md">Deutsch</a> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <b>English</b>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Pictures, videos and music in one lean, very fast window.**

Window in under 0.1 seconds · over 200 file types · PDF, comics, Office and 3D models too · playback with mpv

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-GPL--3.0-f5a623)

[**Download**](../../releases/latest) · [**All versions**](../../releases) · [**Changelog**](CHANGELOG.en.md)

<sub>Windows 10 from 1809 or 11 (64-bit) · setup or portable ZIP · no admin rights · German and English</sub>

</div>

![Gimbo Viewer with a picture and the film strip](docs/screenshots/bild.png)

## Quick start

1. From [Releases](../../releases/latest) run the **setup** (no admin rights) or unzip the **portable ZIP** and run `GimboViewer.exe`.
2. Drag a file or folder into the window, choose **Open …** or paste a link with **Ctrl+V**.
3. Page with the arrow keys, **G** shows all files as tiles, **F11** goes full screen, a **right click** has everything else.

> **Default app:** the setup adds Gimbo Viewer to *Open with* and to the *Default apps* of Windows. Explorer still shows the file format as the type, such as "JPG File".
> SmartScreen warning: *More info* → *Run anyway*.

## Features

| Area | What it does |
|---|---|
| **Pictures** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, PSD, EXR, RAW and more; zoom at the pointer, magnifier with pixel colour, correct colours with colour profiles |
| **HDR photos** | Shine in full brightness on HDR screens: JPEG with gain map, HDR AVIF, HDR HEIC and JPEG XR |
| **Editing** | Save the rotation without loss, crop, change the format, set as desktop background |
| **Resizing** | One picture or all in the folder, if you like with a largest file size and without photo data and place |
| **Printing** | Pictures and PDFs with **Ctrl+P**, turned to fit the sheet |
| **Sorting out** | **V** keeps, **X** puts aside; at the end everything goes to the recycle bin or a folder at once. The marks stay, even if you only go on tomorrow |
| **Files** | Rename, move or copy to folders used lately, find equal files; **Ctrl+Z** undoes file actions |
| **Photos** | Live and motion photos from iPhone, Pixel and Galaxy, where it was taken on the map, compare two pictures with linked zoom, slide show, copy the text in a picture |
| **Video** | Almost any format with hardware decoding and HDR, preview picture above the seek bar, chapters, speed, single frames, A–B loop, picture in picture, sleep timer; DVD and Blu-ray as folder or image |
| **Subtitles** | Make them larger, smaller or higher, shift their timing, show two at once; a subtitle file beside the video loads by itself or can be dragged in |
| **Sound** | Choose the audio track and shift its timing, volume up to 200 % or evened out if you like |
| **Equaliser** | Ten sliders and ready-made settings for voices, bass and treble (**E**) |
| **Pieces** | Save the part between A and B as video or music without loss or as a GIF; save or copy single video frames |
| **Music** | Cover, title, artist and album, play lists, the next track follows by itself |
| **Song texts** | Follow the music, from `.lrc` files and tags; a click on a line jumps there (**Y**) |
| **Documents** | PDF, text and source code, fonts, Office, XPS and mails; mark and copy text, in scanned PDFs too |
| **Archives and comics** | Page through ZIP, 7z, RAR, TAR, CBZ, CBR and EPUB like a folder |
| **3D models** | Rotate, move and zoom STL, OBJ, PLY, glTF and GLB |
| **Browsing** | By name, date or size, with the film strip at the bottom of the window; new files in the folder appear by themselves |
| **Overview** | All files as tiles by month, with subfolders if you like, search by name with **Ctrl+F** |
| **Info panel** | Size, colour profile, camera, histogram; if you like each track, all tags and the checksum, a click copies the value; pinned or only at the right edge |
| **Resume** | Videos and songs go on where you stopped; the history can be cleared or turned off |
| **Media keys** | Keyboard, headphones and the media controls of Windows operate the viewer, with title and cover |
| **Window** | Buttons and progress in the taskbar, snap layouts, always on top, several windows, start size of your own |
| **Settings** | Many features can be switched off on their own, every action put on keys of your own, the mouse set freely, interface from 100 to 175 %; with search |
| **Updates** | Only with the Gimbo signature; automatic on closing, as a hint, or off; in the portable version too |
| **Links** | Direct video and audio links; sites like YouTube with [yt-dlp](https://github.com/yt-dlp/yt-dlp) in the PATH |

## Keys

| Key | What it does |
|---|---|
| ← → | previous / next file, in video and music 5 s back / forward |
| Space | pause, for pictures next file |
| Mouse wheel | zoom, in video and music volume |
| G · T · I | overview · film strip · info panel |
| V · X | sort out: keep · reject |
| F11 · Esc | full screen · leave or close |
| Ctrl+, | settings |

All keys can be changed in the tab **Keys & mouse**; every button tells its key when you point at it.

<details>
<summary><b>Show all keys</b></summary>

<br>

| Key | Pictures | Video and music |
|---|---|---|
| ← → | previous / next file | 5 s back / forward, faster while held (Shift 1 s, Ctrl 1 min) |
| ↑ ↓ | previous / next file (zoomed: move) | louder / softer |
| Page ↑ · Page ↓ | previous · next file | previous · next file |
| Home · End | first · last file | start · last file |
| Space | next file | pause (P too) |
| Mouse wheel | zoom (page with Ctrl, can be swapped) | volume (can be set to seek) |
| + − | zoom | volume |
| 0 · 1 · F | fit · 1:1 · fill | — · — · full screen |
| R · Shift+R · H | rotate right · rotate left · mirror | rotate |
| C · K · L · F5 | crop · compare · live photo · slide show | L: repeat |
| Ctrl+R | resize | — |
| Alt (hold) | magnifier with pixel colour | — |
| M · A · S | — | mute · audio track · subtitles |
| J · N (Shift: earlier) | — | subtitles · sound 0.1 s later |
| E · Y | — | sound (equaliser) · song text |
| B · Z | — | A–B loop · sleep timer |
| , . · [ ] | — | frame back / forward · slower / faster |
| Ctrl+S | save rotation | save video frame |
| Ctrl+C | copy picture | copy video frame |
| Ctrl+P | print (PDFs too) | picture in picture |

| Everywhere | |
|---|---|
| V · X | sort out: keep · reject |
| I · Shift+I · T · G | info panel · all details · film strip · overview |
| D · Ctrl+F (in the overview) | look for equal files · search by name |
| Del | to the recycle bin |
| F2 · Ctrl+M · Ctrl+Z | rename · move or copy to a folder · undo |
| Ctrl+O · Ctrl+Shift+O · Ctrl+V | open file · open folder · paste file or link |
| Ctrl+Shift+S · Ctrl+Shift+C · Ctrl+E | save as · copy path · show in folder |
| F11 or Enter · Esc · Ctrl+, | full screen · leave or close · settings |

**PDF and text:** Page ↑ / Page ↓ and Space turn the pages, **W** switches line wrap for text, Shift+mouse wheel moves sideways, Ctrl+Shift+mouse wheel zooms PDFs. Mark by dragging, double click (word), triple click (line), Shift+click or Ctrl+A; Ctrl+C copies the marked text, else the whole text.

**3D models:** dragging or the arrow keys rotate, Shift+drag moves, Space lets the model turn slowly.

</details>

## Why it is so fast

- **Native:** Rust, Win32, Direct2D and Direct3D, no runtime; the EXE is only just over 3 MB.
- **There at once:** the picture is decoded while the window is still being made.
- **JPEG twice as fast:** zune-jpeg instead of the Windows decoder, a 9-megapixel photo in about 24 instead of 52 ms.
- **Paging without a wait:** the neighbouring pictures are loaded ahead, large JPEGs are decoded at window size; zooming in brings the full resolution.
- **The window never waits:** player, folders, PDFs and files on a NAS load in the background.

## What works and what does not

- **Processor:** videos, music, animated pictures and some picture formats such as PSD and EXR need AVX2 (Intel from about 2013, AMD from about 2015); common photos, documents and 3D models work without it.
- **Formats:** pictures go through the Windows codecs; if one is missing, for HEIC for example, FFmpeg takes over. For RAW the embedded preview helps. EPS/AI, MIDI and DICOM do not work.
- **HDR photos:** HEIC from an iPhone appears without the HDR part, Windows does not hand it out.
- **Archives:** Windows unpacks 7z and RAR (CB7 and CBR too) only from Windows 11 on, ZIP and TAR on Windows 10 too; at most 4 GB unpacked.
- **PDF and 3D:** PDFs with a password and compressed glTF models (Draco, meshopt) do not open.
- **Pieces without loss** begin at the key frame before A and can become a little longer.
- **Recycle bin:** where a drive has none (USB stick, network drive), Windows deletes for good; the viewer says so and asks first.
- **Office** needs Office or another preview handler in Windows, otherwise the area stays empty.
- **Text recognition** is the one of Windows, runs on your PC and knows the languages of your user profile, as far as their language pack is installed.
- **Network:** connects only to GitHub (updates, can be turned off) and to links you open yourself. No account, no telemetry.
- **Where things are kept:** settings in `%APPDATA%\Gimbo Viewer`, cache in `%LOCALAPPDATA%\Gimbo Viewer\cache` (unpacked archives up to 8 GB, deleted after three days unopened). To remove everything, delete these folders too after uninstalling.

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video with the floating control bar"><br><sub><b>Video</b></sub></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Music with cover"><br><sub><b>Music</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/liedtext.png" alt="Song with its text following the music"><br><sub><b>Song text that follows</b></sub></td>
<td><img src="docs/screenshots/aussortieren.png" alt="Sorting out photos with keep and reject"><br><sub><b>Sorting out</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/uebersicht.png" alt="Overview of all files as tiles"><br><sub><b>Overview</b></sub></td>
<td><img src="docs/screenshots/info.png" alt="Picture with info panel and histogram"><br><sub><b>Info panel</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/modell.png" alt="3D model"><br><sub><b>3D model</b></sub></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Settings"><br><sub><b>Settings</b></sub></td>
</tr>
</table>

<details>
<summary><b>Show more views</b></summary>

<br>

<table>
<tr>
<td width="50%"><img src="docs/screenshots/klang.png" alt="Sound with ten sliders"><br><sub><b>Equaliser</b></sub></td>
<td width="50%"><img src="docs/screenshots/untertitel.png" alt="Subtitle menu with shift, size and position"><br><sub><b>Subtitles</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/ausschnitt.png" alt="Saving the part between A and B"><br><sub><b>Save a piece</b></sub></td>
<td><img src="docs/screenshots/groesse.png" alt="Resizing with length, file size and format"><br><sub><b>Resize</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/umbenennen.png" alt="Renaming a file"><br><sub><b>Rename</b></sub></td>
<td><img src="docs/screenshots/ordner.png" alt="Moving or copying to a folder used lately"><br><sub><b>Move to a folder</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/suche.png" alt="Search in the overview with subfolders"><br><sub><b>Search with subfolders</b></sub></td>
<td><img src="docs/screenshots/vergleichen.png" alt="Two pictures side by side"><br><sub><b>Compare</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/pdf.png" alt="PDF with marked text"><br><sub><b>PDF with marked text</b></sub></td>
<td><img src="docs/screenshots/menue.png" alt="Right-click menu with printing and all actions"><br><sub><b>Right-click menu, printing at the top</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/start.png" alt="Start page with files opened lately"><br><sub><b>Start page</b></sub></td>
<td><img src="docs/screenshots/tasten.png" alt="Settings for keys and mouse"><br><sub><b>Keys &amp; mouse</b></sub></td>
</tr>
</table>

</details>

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## License and legal

- **License:** [GPL-3.0](LICENSE) or later, without warranty. Changed versions may only be passed on with source code and under the same license.
- **Third-party components:** setup and ZIP contain `libmpv-2.dll` from [mpv](https://mpv.io) with [FFmpeg](https://ffmpeg.org) (GPL), the EXE windows-rs, zune-jpeg and miniz_oxide (MIT/Apache). Versions and sources: [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Use:** only with your own media or with permission.
- **Trademarks:** Windows is a trademark of Microsoft. Gimbo Viewer is not affiliated with Microsoft or the mpv project.

## Build

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <path to libmpv-2.dll> -Test
```

Needs Rust (stable, MSVC) and `libmpv-2.dll`, for example from the *mpv-dev* package of [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). The script builds the EXE, packs the ZIP into `dist\` and with [Inno Setup 6](https://jrsoftware.org/isinfo.php) the setup too. Without a package `cargo build --release` is enough, the DLL must then be next to the EXE.

---

<div align="center"><sub>Developed by <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
