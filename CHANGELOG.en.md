<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <a href="CHANGELOG.md">Deutsch</a> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <b>English</b>

<img src="docs/icon.png" width="72" alt="Gimbo Viewer">

# Changes

**Everything new in Gimbo Viewer, the latest version first.**

[README](README.en.md)

</div>

## 1.3.3

- Three bug fixes: long PDFs, own key bindings and moving to a file with sound

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-3.svg" alt="3 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Long PDFs: pages no longer stay blank after fast scrolling, and their text can be marked again |
| <picture><img src="https://img.shields.io/badge/Keys-8B5CF6?style=flat-square" alt="Keys"></picture> | A key taken from an action or switched off keeps its own job in the overview, cropping, texts and PDFs (Enter opens and saves, arrows and Space move) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | No more short wait when moving to a file with sound: the speakers are only asked for while amplifying above 100 % |

</details>

## 1.3.2

- Volume above 100 % with a clean limiter instead of rounding off, films with 5.1 sound get louder too

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-1.svg" alt="1 bug fix – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Volume above 100 % sounds clean and also gets louder for films with 5.1 sound (about +5 dB at 150 %, +8 to +9 dB at 200 %); in 1.3.1 it distorted at 200 % and Windows turned it back down |

</details>

## 1.3.1

- Volume above 100 % with its own amplifier and a soft limiter: really louder, without distorting

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-1.svg" alt="1 bug fix – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Volume above 100 % now really gets louder (up to about 11 dB at 200 %) without distorting; the slider now goes to 200 % out of the box |

</details>

## 1.3.0

- Volume above 100 % like VLC: choose the highest volume up to 200 %, the slider turns orange above 100 % and snaps to 100 %
- History can be turned off: switch off “Remember recently opened” and nothing more is stored
- Clear the history in the settings, single entries with the × on the start page

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-1.svg" alt="1 bug fix – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | A double click on a video really no longer pauses it (1.2.0 still did after going full screen) |

</details>

## 1.2.0

- New tab “Keys & mouse”: put every action on one or two keys of your own or switch it off, swap when a key is taken; hints and menu show your keys
- Choose what the mouse does: wheel on pictures and on videos, click and double click, middle and side buttons
- Mark and copy text in text and source files: drag, double click, triple click, Shift+click, Ctrl+A, Ctrl+C and in the right-click menu
- Mark and copy text in PDFs, scanned ones too, through Windows' text recognition (on your PC, can be turned off)
- “Copy the text in the picture” in the right-click menu

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-2.svg" alt="2 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The pointer no longer flickers at the window border, edges and corners for resizing are easier to catch |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | A double click on a video only toggles full screen and no longer pauses it as well |

</details>

## 1.1.0

- Settings in tabs (General, Pictures, Tools, Video & music, Documents & 3D, Update, About), with a search (Ctrl+F) and a scroll bar
- Hints when you point at something: every button tells what it does and its key
- Your own start size for the window: as last time, fitting the media or at a fixed size
- Info panel "At the edge": slides in as soon as the mouse reaches the right edge
- Scroll bars to drag in the settings, the info panel and the overview

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-2.svg" alt="2 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Minimise, maximise and close were hidden under the info panel and the settings, now they show and work there |
| <picture><img src="https://img.shields.io/badge/Menu-EC4899?style=flat-square" alt="Menu"></picture> | The right-click menu was cut off in a small window, now it scrolls and every entry can be reached |

</details>

## 1.0.0

- First version: pictures, videos, music, documents and 3D models in one window that is there in under 0.1 seconds
- Over 180 formats: pictures through the Windows codecs, JPEG twice as fast with zune-jpeg, RAW even without a codec, video and music through libmpv with hardware decoding and HDR
- PDF, text and source code, fonts, Office through the Windows preview, archives and comics like a folder, DVD and Blu-ray
- 3D models (STL, OBJ, PLY, glTF) to turn, move and zoom with Direct3D
- Overview of all files as tiles by month (G), find equal files (D)
- For photos: compare, crop, save the rotation without loss, magnifier, slide show, live photos, where it was taken
- For video: preview picture above the seek bar, chapters, tracks, A–B loop, picture in picture, sleep timer, faster seeking while held
- Floating control bar, film strip, info panel with every detail if you like
- Setup for your own account with "Open with" and default apps, or portable as a ZIP
- Updates with the Gimbo signature: automatic on closing, as a hint only, or off
- Every feature on its own in the settings, German and English
