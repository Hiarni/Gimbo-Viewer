<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <a href="CHANGELOG.md">Deutsch</a> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <b>English</b>

<img src="docs/icon.png" width="72" alt="Gimbo Viewer">

# Changes

**Everything new in Gimbo Viewer, the latest version first.**

[README](README.en.md)

</div>

## 1.7.1

- Explorer shows the file format as the type, such as "JPG File" or "MP4 File", instead of "Picture (Gimbo Viewer)"

## 1.7.0

- Sorting out: V keeps, X puts away, at the end everything goes to the recycle bin or into a folder at once
- Rename files (F2), move or copy them to folders (Ctrl+M) and undo file actions (Ctrl+Z)
- Resize (Ctrl+R): one picture or all in the folder, if you like with a largest file size and without photo data and place
- Print pictures and PDFs (Ctrl+P)
- Save a piece: the part between A and B as video or music without loss, or as a GIF
- Shift subtitles and sound, make subtitles larger, smaller or higher, a second subtitle at the same time
- Equaliser with ten sliders and ready-made settings (E) and song texts that follow the music, a click on a line jumps there (Y)
- Media keys, headphones and the Windows media controls work the viewer, with title and cover
- HDR photos shine at full brightness on HDR screens (JPEG with gain map, HDR AVIF, HDR HEIC, JPEG XR)
- Overview: include subfolders and search by name (Ctrl+F)

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-4.svg" alt="4 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Deleting-EF4444?style=flat-square" alt="Deleting"></picture> | Where the recycle bin is switched off for a drive, or there is none, it says “delete for good” and always asks; before, it said “recycle bin” |
| <picture><img src="https://img.shields.io/badge/Menu-EC4899?style=flat-square" alt="Menu"></picture> | “Open with the default app” is no longer cut off in the right-click menu |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | “LIVE” no longer flashes beside the buttons while a file loads |
| <picture><img src="https://img.shields.io/badge/Sound-E879F9?style=flat-square" alt="Sound"></picture> | Volume above 100 %: after seeking it stays as loud as set; before, it fell back to the value the boost had started with |

</details>

## 1.6.2

- The window keeps answering keys and mouse while something loads, a very large PDF for example
- Overview: Del and the menu only touch the file they are about; it stays at its place and fills from top to bottom
- PDF: stays on its page, and marking takes the text under the mouse, in columns and on pages scanned askew too
- 3D: more STL, OBJ, PLY and glTF files are shown correctly
- Plus 61 fixes from a thorough check of the whole program

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-61.svg" alt="61 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Finding duplicates: a file no longer counts as a duplicate of itself |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Del deletes only what is visible and marked, among duplicates too; the next tile is chosen afterwards |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Stays at its place when the window, the info panel or the tiles change size |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | An open menu and the delete question always stay with the file they were opened for; Del first shows a file that is out of sight |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Files changed since no longer count as equal, the last of its kind is not deleted as a duplicate |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Thumbnails fill from top to bottom with less work per frame |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Heading and size of equal files no longer overlap in narrow windows |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Dropped files stay a list of their own in their order |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Files deleted or renamed outside are shown correctly |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Several files opened at once become one list in one window |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Files with invalid characters in the name (half an emoji) open with a double click |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Transparent pictures saved as JPEG or BMP get a white background, no longer a black one |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | RAW photos stand upright, in the thumbnail too, and can be copied and saved |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Read-only pictures stay as they are when saving |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Saving a turn reads the orientation as the view does, also when it is only in the XMP |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Save as: a name without an ending gets that of the chosen format |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | The screen stays on during a slideshow |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | SVG pictures with their size on several lines have the right size |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Switching colour management keeps zoom and position |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Damaged pictures show a message instead of a black window |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | A subtitle dropped on a film no longer leaves it without any the next time |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Save frame works with YouTube links too |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Pictures above the seek bar always belong to the video shown |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Several links on the command line: the first one plays |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Subtitles can be dropped while the film is still loading |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | The chosen audio track is kept for files like film.mkv.part too |
| <picture><img src="https://img.shields.io/badge/Music-E879F9?style=flat-square" alt="Music"></picture> | The album cover returns right after the graphics driver restarts, not only with the next song |
| <picture><img src="https://img.shields.io/badge/Music-E879F9?style=flat-square" alt="Music"></picture> | Dragging the seek bar to the end no longer skips several songs |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Stays on its page when the window or the info panel changes |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Marking takes the text under the mouse, in several columns too |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | The marking lies on the text of pages scanned askew too |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Opening large PDFs shows a loading sign instead of "Page 1 / 0" |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | STL, OBJ and PLY also with umlauts, comments and wrapped lines; size as X × Y × Z |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Faces with a notch are filled correctly |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | More glTF files are shown correctly (integer points, strips, fans) |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Faces with a hole stay open; oddly built glTF files no longer keep the program busy |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Links inside archives are not followed, up to 100,000 files are shown |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Archives with millions of entries no longer fill the memory |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Archives open at their first page, not at the next archive inside |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Links from archives are removed right after unpacking |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Picture in picture can be ended on pictures and music too, the info panel does not cover it |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | A snapped window is back at its place after full screen and picture in picture |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Clicks hit after a change of the Windows scaling in full screen |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | A taskbar that hides itself can be reached with the window maximised |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The window keeps answering keys and mouse while something loads |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The "Cannot be shown" message fits narrow windows too |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Show in folder and a dropped file no longer hold up the window while the NAS sleeps |
| <picture><img src="https://img.shields.io/badge/Menu-EC4899?style=flat-square" alt="Menu"></picture> | A right click with a menu open is about the file under the mouse |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Switching colour management or live photos keeps the turn, the volume limit does not end the mute |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Turning previews, archives, 3D or PDF on or off counts for the file shown at once |
| <picture><img src="https://img.shields.io/badge/Keys-8B5CF6?style=flat-square" alt="Keys"></picture> | If two windows gave one key to two actions, that is sorted out at the next start |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | What another window removed from the history stays removed |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | A clock that was wrong once no longer blocks the history and the update check |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | No entries are lost while the history file is held for a moment |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | The history is saved in the background while playing, without stutter on slow drives |
| <picture><img src="https://img.shields.io/badge/Info_panel-E5A00D?style=flat-square" alt="Info panel"></picture> | Checksum and details are right even after the file has changed |
| <picture><img src="https://img.shields.io/badge/Security-DC2626?style=flat-square" alt="Security"></picture> | Open with the default app no longer runs Python, shell and similar scripts |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | A failed check or an interrupted download is repeated at the next start |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | If something is missing in a downloaded update, the old program stays whole |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Two windows closing at once no longer disturb each other's update |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Closing while it unpacks no longer puts the update off for a day |

</details>

## 1.6.1

- New app icon: a play sign with a landscape in graphite instead of the eye, also on the start page and in the setup

## 1.6.0

- Adjustable interface size: automatic to suit the screen or fixed from 100 to 175 %, in the settings also with Ctrl+wheel
- Larger settings window that stays fully readable even in a very small window
- Correct colours: iPhone photos (Display P3), Adobe RGB pictures, 16-bit PNG, WebP, AVIF and HEIC with their own colour profile are converted, also when copying and saving
- Network drives: files keep their drive letter, history and resume no longer appear twice
- Plus 42 fixes from two rounds of review

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-42.svg" alt="42 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | SVG thumbnails show the whole picture with scaling above 100 % |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Compare: linked zoom shows the same spot also when the left picture is turned |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Turned PNG and BMP keep the download mark, hidden flag and rights; BMP can be turned losslessly again |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | The slideshow waits while a menu, the delete question, cropping or the overview is open |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Turning or mirroring drops the crop frame instead of saving the wrong part |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Compare: the pinned picture keeps its turn |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Thumbnails are the right way up also when shown for the first time |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | After a comparison the video fills the whole window again |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Started with an unreachable video, the viewer still uses the graphics card afterwards |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | On processors without AVX2 a message appears instead of a crash |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | After the media key Stop, playback goes on at the old place |
| <picture><img src="https://img.shields.io/badge/Music-E879F9?style=flat-square" alt="Music"></picture> | Album covers no longer take graphics memory twice |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | "Copy text in the picture" reads the picture turned and mirrored as shown |
| <picture><img src="https://img.shields.io/badge/Documents-14B8A6?style=flat-square" alt="Documents"></picture> | In folders with only documents, all kinds stay in the list after a change |
| <picture><img src="https://img.shields.io/badge/Documents-14B8A6?style=flat-square" alt="Documents"></picture> | Switching off "Browse documents too" works at once, also while a document is open |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A file from an archive opens read-only in other programs, changes no longer get lost silently; as wallpaper it gets a lasting copy |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | An archive can be deleted while it is still opening; the first page appears a little sooner |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A film from an archive paused for long stays in the cache |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Saving from an archive inside an archive, and video stills from it, goes next to the archive on the disk, no longer into the cache |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Paging quickly through large 3D models no longer reads all of them at once |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Models with very many faces at one point open in seconds instead of minutes |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Checksum and duplicate search stop at once when cancelled, on paging and when a drive is ejected |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Setting the wallpaper and suggesting a name when saving no longer make the window wait for a slow NAS |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Files on a network drive keep their drive letter; history and resume no longer appear twice |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Paging also works when a network path was opened with different capitals |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | The overview closes when something else is opened; Del no longer hits a file out of sight |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | After deleting the playing file in the overview the next video no longer plays unseen with sound |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | Pictures viewed no longer push out the remembered places of films |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | Film images (.iso) resume at the remembered place again |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | An unreachable network folder in PATH no longer freezes the window after the start |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Size "Auto" follows Win+Shift+arrow also after moving the window with the mouse |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | Start page and playback menus show your own keys |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | The messages for compare and picture in picture name your own key |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Keys switched off in two windows all stay off |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | In a narrow window the choices in the settings no longer cover the labels |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | In small windows the key question, "Own size" and the update area can be read in full |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The list of changes scrolls smoothly, texts of earlier versions no longer overlap |
| <picture><img src="https://img.shields.io/badge/Colours-F43F5E?style=flat-square" alt="Colours"></picture> | Photos with their own colour profile (iPhone: Display P3, cameras: Adobe RGB) show the right colours, the profile name is readable |
| <picture><img src="https://img.shields.io/badge/Colours-F43F5E?style=flat-square" alt="Colours"></picture> | "Copy picture" and saving as BMP give the same colours as shown |
| <picture><img src="https://img.shields.io/badge/Colours-F43F5E?style=flat-square" alt="Colours"></picture> | PNG with 16 bit or a palette, WebP, AVIF and HEIC with their own colour profile also show the right colours |
| <picture><img src="https://img.shields.io/badge/Colours-F43F5E?style=flat-square" alt="Colours"></picture> | "Save as" writes grey and CMYK pictures as they are shown |
| <picture><img src="https://img.shields.io/badge/Colours-F43F5E?style=flat-square" alt="Colours"></picture> | "Save as" writes the colours as shown also with colour profiles switched off |

</details>

## 1.5.0

- Folders, PDFs, shortcuts, disc images and files on a NAS open in the background: the window stays usable, even while a network drive wakes up
- Turning and saving without loss: colour profile, EXIF, download mark, attributes and permissions are kept, and a file is only replaced once the new one is safely on disk
- Zoomed PDFs and long text lines can be moved sideways (Shift+mouse wheel, touchpad, tilting the wheel); very long lines show in readable pieces
- Several windows get along: settings and history are merged instead of overwritten
- Safer: libraries only from System32, “Open with the default app” starts no scripts, crafted archives, 3D models and texts can neither end the program nor fill the drive
- Starts on Windows without the Visual C++ package too, and updates replace only their own files
- Fits any window: bars, menus, settings and the start page stay fully reachable even when small
- Plus 191 fixes from several review rounds

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-en-191.svg" alt="191 bug fixes – Show list"></picture></summary>

<br>

| Area | What is better now |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | "Save turn" rewrites only pictures that lose nothing; multi-page TIFFs, 16 bit, CMYK and colour profiles stay untouched |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | JPEGs with cut-off EXIF data are no longer damaged when turned |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | "Copy picture" keeps orientation and turn; portrait photos no longer land sideways |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | An SVG with typographic quotes no longer ends the program |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | No picture stays blank after fast browsing |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Browsing phone photos on a NAS no longer stutters (live photo check in the background) |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | At 125 % or 150 % display scaling, 1:1 shows 100 % and sharp pixels again |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | "Save turn" keeps texts, EXIF and XMP in PNGs and turns PNGs written by Windows without loss again |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Panoramas and scans over 16384 pixels get sharper when zooming in |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | If the pinned comparison picture can no longer be read, comparing ends with a message |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | The text of a picture already left no longer lands on the clipboard |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Turned and mirrored pictures are saved, copied and saved as the way they look on screen instead of upside down (also photos with EXIF orientation 5 and 7) |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Turned pictures, “Save as” and settings are on the disk before they replace the original; a power cut right after leaves no empty photo |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Closing the window while a turn is still being saved waits for it instead of leaving half a file behind |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | An older full-size decode no longer replaces the reloaded, turned picture after a turn was saved |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | “Save as”, copying a picture or still and opening fonts no longer freeze the window |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | The clipboard says “Not copied” when it is busy, and then keeps its content |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | If loading the full size fails, the shown picture stays |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | “Save as” saves the picture as it looked when the dialog opened, also in a slideshow |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Turned PNG, BMP and TIFF save, copy and show in a fraction of a second instead of minutes |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | When a picture turns into a video, crop mode ends and Esc and Enter work again |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | "Save as" and copy wait until a turn is saved; the picture is no longer turned twice |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Portrait phone photos need only half the memory at full size and show faster |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | JPEG photos with their own colour profile are scaled first and converted after, twice as fast |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | RAW files without a codec: the search for the embedded preview ends quickly even in crafted files, and Canon CR2 show the preview instead of nothing |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Panoramas just above the graphics card's size limit are shown sharp instead of reloading at every zoom |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | "Save as" keeps the colour profile, and JPEG to JPEG also the date, place and camera data |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | A file being saved cannot be turned or overwritten at the same time (one version was lost) |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Pictures from folders holding a single file no longer pile up in memory |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Too little graphics memory shows a message instead of an endless spinner; a picture too large is not read again at every zoom step |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | “All details” no longer lets memory grow while browsing |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | “Save as” over the file shown shows the new picture afterwards |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | Saved turns keep the file's download mark, attributes and permissions |
| <picture><img src="https://img.shields.io/badge/Pictures-22C55E?style=flat-square" alt="Pictures"></picture> | SVG: no more “Copy picture” and “Save turn” that did nothing; Ctrl+S says why |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | An error of the previous file no longer stops the next one |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | After fast skipping, "cannot be played" is reported reliably again |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | The seek-bar preview lets go of a video once it is left; USB sticks can be removed safely again |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Moving on while the player is still loading no longer plays the video left behind |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | The seek bar preview always lets go of the video; deleting and ejecting USB no longer fail because of it |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Copying a frame no longer holds the window up; "Saved" shows only once the file is there |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | The seek bar preview shows frames from the video for live photos |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | A video's turn and speed no longer carry over to the next one |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Playlists: an entry that cannot be played no longer ends the list, and reopening starts every entry at the beginning |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | The seek bar preview lets go of a video on a slow drive again (eject and delete work) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Videos and music from a sleeping NAS no longer freeze the window when opened |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | A click on the video quickly followed by the overview or a menu no longer starts the video behind it |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | With playlists the preview above the seek bar no longer shows pictures of the first entry |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Opening a video no longer fetches a cover from Explorer (which read the whole file on a NAS) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Remembering the place in a film every minute no longer waits for another window that is saving |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Opening a link closes the document preview and live photo; a stream no longer loops without controls |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Volume 0 stays 0 at the next start |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | In a very narrow video bar the mute button gives way instead of covering the time |
| <picture><img src="https://img.shields.io/badge/Music-E879F9?style=flat-square" alt="Music"></picture> | Songs with accented letters or full-width digits in the date no longer end the program |
| <picture><img src="https://img.shields.io/badge/Music-E879F9?style=flat-square" alt="Music"></picture> | The cover loads in the background, changing songs no longer stalls; songs show their folder's cover in the overview |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Deeply nested JSON no longer freezes the window |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Very long lines (minified JavaScript, CSS, HTML) can be read in full and no longer slow things down |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Short Windows-1252 texts with an umlaut at the end are shown correctly |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | A crafted JSON file of nothing but brackets is no longer blown up to gigabytes |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Files with CR-only line ends (old Mac files, CSV from Excel for Mac) show their lines instead of a single one |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | With wrapping, Space and Page Down move exactly one screen on, and very long lines can be read in full piece by piece |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | At the end of a text the last line stays visible instead of an empty area |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | TypeScript files (.ts) and go.mod open as text instead of video or music |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | While a document loads, the keys move on; a new text starts at the top |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Tabs are kept when copying and line up in columns on screen |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | Reading a text that is no longer shown stops |
| <picture><img src="https://img.shields.io/badge/Texts-06B6D4?style=flat-square" alt="Texts"></picture> | A UTF-8 file with a few stray bytes no longer turns into garbled text |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | PDFs open without a wait: the first page is there at once, also in documents with hundreds of pages |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Very tall PDF pages show instead of staying white and being rendered again and again |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Zoomed-out slide decks are no longer rendered over and over |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | A zoomed PDF and text without wrapping can be moved sideways (Shift+wheel, touchpad, tilted wheel) |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Zoomed-in PDF pages take at most 512 MB of graphics memory together instead of several GB |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | “Copy all text” says how many pages are recognised so far |
| <picture><img src="https://img.shields.io/badge/Documents-14B8A6?style=flat-square" alt="Documents"></picture> | Files in the Windows preview (Word, PDF) can be moved to the recycle bin |
| <picture><img src="https://img.shields.io/badge/Documents-14B8A6?style=flat-square" alt="Documents"></picture> | The Windows preview runs in its own process; its crash no longer takes the viewer down |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Damaged archives keep the size limit when unpacked |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A packed tar that unpacks to many GB no longer fills the drive |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Inside an archive, turning and deleting say they cannot be done there; “Save as” suggests the archive's folder |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A ZIP or CBZ file posing as a tar can no longer fill the drive; every archive is listed before it is unpacked |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Opening the same archive again while it unpacks no longer loses pages or shows an error |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Paging through a folder full of comics no longer fills drive C:: unpacking stops when moving on and with the program, all archives together stay below 8 GB |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Opening an empty folder from a comic keeps its pages protected (deleting and turning hit the copy in the cache before) |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A cut-off or damaged archive shows its readable pages with an "incomplete" note and is unpacked anew next time |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | A crafted archive can no longer fill drive C: unpacking always leaves 2 GB free, and owner names with spaces no longer hide the size |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | If the NAS drops out while unpacking, the archive is no longer kept as complete and is unpacked again next time |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Archives with more than 100,000 files are refused, and large archives no longer hold up the window after unpacking |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Listing a large archive stops when you move on or close the viewer |
| <picture><img src="https://img.shields.io/badge/Archives-D97706?style=flat-square" alt="Archives"></picture> | Unpacking cut off by closing is cleaned up at the next start |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | 3D models (glTF) load extra files only from their own folder, never from other folders or network shares |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Broken PLY and glTF files no longer hang or crash the program |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | A crafted glTF no longer takes gigabytes of memory |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | A glTF naming the same file many times can no longer end the program by running out of memory |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | A glTF whose index count is not a multiple of 3 no longer ends the program |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | When the folder changes, the chosen sort order stays |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | An opened folder is read in the background, the window stays usable; slow drives show "Reading the folder …" |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Files dropped on the window stay the playlist, dropped folders are read in the background |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | If the file shown is renamed or deleted outside, the list keeps following the folder |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | While a big file is copied in, the watcher re-reads the folder rarely instead of three times a second |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | A newly arrived file is no longer taken for the new name of the shown file deleted outside |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | A picture saved in another program is read again, thumbnail included |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | A folder still being read is no longer cut short by the slideshow, the next song, a finished archive or the folder watch |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | If the stick is pulled or the network share drops, the folder watch stops instead of keeping a CPU core busy |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | If listing breaks off (network drive drops out), the rest of the folder no longer vanishes from the filmstrip and overview |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Finding equal files in folders with many files of the same size needs only a fraction of the memory |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Clicking a NAS file on the start page no longer freezes the window while the NAS wakes up |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | USB sticks and SD cards can be safely removed while a file from them is shown |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | “Safely remove” of a USB stick is no longer blocked by a folder list arriving at that moment |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Folders and archives with ½, ² or ³ in file names no longer close the program when sorting |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Large SVG files (over 2 MB) no longer hold up the filmstrip |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Umlauts and accents sort with their letter (Übersee before Zoo), signs like _ before numbers |
| <picture><img src="https://img.shields.io/badge/Folders-84CC16?style=flat-square" alt="Folders"></picture> | Files in very deeply nested folders (path over 260 characters) open |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | A file from the NAS is no longer dropped when a song ends or the slideshow moves on meanwhile |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Starting with a video or folder from the NAS and pasting a NAS path show the window at once; “Opening …” stays until the NAS answers |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | A NAS file on its way is no longer lost when the shown picture is reloaded |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | A picture on a sleeping NAS no longer holds up the window at start |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Disc images are checked in the background; an unreadable one is no longer unpacked as an archive |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | A shortcut to a NAS target no longer freezes the window |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | In big folders every visible tile gets its thumbnail |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Scrolling big folders grouped by month no longer stutters |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Deleting another tile leaves the current file and a playing video alone |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | The overview stays visible while a video plays behind it, and a click in a gap does not resume it |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Minimising no longer resets the overview's scroll position |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | The chosen tile stays on the same file when the list is re-sorted or a file arrives |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | The overview's context menu acts on the tile under the mouse, not the file behind it |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | A double click on a tile only opens it; the second click no longer hits the film strip, an arrow or delete |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | A cancelled search for equal files stops reading, and its result no longer counts for a new search |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Pressing between tiles moves the overview; the wheel over the info panel scrolls it |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Keys such as turn, mirror, copy, save or slideshow no longer act on the hidden file behind the overview |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | Del in the overview no longer asks when the file cannot be deleted anyway |
| <picture><img src="https://img.shields.io/badge/Overview-A855F7?style=flat-square" alt="Overview"></picture> | ↑/↓ and Page Up/Down stay in the same column across month groups |
| <picture><img src="https://img.shields.io/badge/Start_page-F97316?style=flat-square" alt="Start page"></picture> | Entries on an unreachable NAS no longer hold up the thumbnails |
| <picture><img src="https://img.shields.io/badge/Start_page-F97316?style=flat-square" alt="Start page"></picture> | Start page NAS thumbnails no longer hang after sleep or a network change |
| <picture><img src="https://img.shields.io/badge/Start_page-F97316?style=flat-square" alt="Start page"></picture> | In low windows the start page shows only whole rows, no tiles cut off under the key line |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | With two windows a cleared history stays clear, and entries of the other window are not lost |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | A window that saves twice keeps a second window's history entries |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | Recent files and the place in a film are saved as you go, not only on closing |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | Films and songs from an archive no longer go into the history with their cache copy |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | A removed history entry comes back when another window plays the file later; a cleared history stays cleared even if writing fails |
| <picture><img src="https://img.shields.io/badge/History-78716C?style=flat-square" alt="History"></picture> | Short clips played to the end no longer push films out of the history |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Several windows no longer overwrite each other's settings and history |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Two shortcuts pointing at each other no longer crash the program |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | After a graphics device change the window no longer flickers with PDFs and in comparison |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The start page no longer hangs while a network drive sleeps |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | A double click on a tile, history card or confirm button no longer also switches to full screen |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | "All details" no longer stays at "reading …" after quick browsing |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Texts, SVG pictures, file details and "Save turn" work in the background; a sleeping network drive no longer freezes the window |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | A double click on a menu item no longer also switches to full screen |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | If rebuilding the graphics after a driver change fails, the window keeps trying instead of staying empty |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Closing in picture in picture starts the window in its earlier size and place |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | After a graphics driver update the window returns to the graphics card |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Picture in picture has the chosen size (small 320 × 200) and no longer reaches past the screen edge |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The open dialog shows every supported file type under "All media", pictures, videos and music (about 45 were missing) |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Marking text up to the right edge no longer slides in the info panel |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | The info panel at the edge stays open while you drag its scroll bar |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | A saved window larger than the current screen now opens fully on it; full screen follows a changed resolution |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | Shift+I fits the video to the wider info panel and keeps a picture's zoom |
| <picture><img src="https://img.shields.io/badge/Window-F59E0B?style=flat-square" alt="Window"></picture> | In narrow windows the picture bar stays inside and the video bar no longer overlaps |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | If the mouse is lost mid-drag (Alt+Tab), the drag ends instead of seeking on every move |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | Touchpads and fine wheels move on one file per whole notch |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | The mouse side buttons no longer browse behind the overview, settings or menu |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | While the context menu is open, keys no longer act behind it (Space started a hidden video, → moved on) |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | A switched-off or reassigned action no longer runs with Shift or Ctrl either (Shift+Del no longer deletes) |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | Ctrl+Shift+C copies the path in text and PDF view too |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | Shift/Ctrl+← → no longer move to the next file outside a video |
| <picture><img src="https://img.shields.io/badge/Controls-8B5CF6?style=flat-square" alt="Controls"></picture> | Fn and media keys without their own code can no longer be assigned and then lost |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Half scrolled-away rows no longer take clicks meant for the close button or the search |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Language, slideshow pace and "browse documents too" take effect at once |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | A newly recorded key no longer also ends up in the search |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | F10 can be assigned freely; full screen fills everything again after moving to a screen with other scaling |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | A key's on/off switch reacts on the switch itself |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | A key recording ends on switching tabs or in the search |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | The note about a key already in use goes away when another switch is clicked |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | Two windows closing at once no longer overwrite each other's settings and history; a save that failed on a full drive is retried |
| <picture><img src="https://img.shields.io/badge/Settings-64748B?style=flat-square" alt="Settings"></picture> | In low windows all settings tabs stay visible |
| <picture><img src="https://img.shields.io/badge/Deleting-EF4444?style=flat-square" alt="Deleting"></picture> | Holding Del deletes one file, not one after the other |
| <picture><img src="https://img.shields.io/badge/Deleting-EF4444?style=flat-square" alt="Deleting"></picture> | On a USB stick, memory card or network drive (no recycle bin) Windows asks before deleting for good |
| <picture><img src="https://img.shields.io/badge/Deleting-EF4444?style=flat-square" alt="Deleting"></picture> | A double click on the recycle bin deletes only one file and confirms no question along with it |
| <picture><img src="https://img.shields.io/badge/Deleting-EF4444?style=flat-square" alt="Deleting"></picture> | A file whose turn is being saved no longer reappears after deleting it |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The viewer also starts on Windows without the Visual C++ runtime |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | System libraries load from System32 only, a DLL placed next to the portable EXE no longer runs |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The update swaps only GimboViewer.exe and libmpv-2.dll and cleans up only their leftovers, other files in the folder stay untouched |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | New files are copied in beside first and then only renamed; nothing is swapped while Windows signs out, and a newer version already in place is not rolled back |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | A portable copy no longer changes the installed copy's version under "Apps" |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | libmpv and everything it loads also take Windows libraries only from System32 |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | "Install" in a window open for long no longer puts back an older version |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The update window shows English users the news in English |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The new program files are safely on disk before they replace the old ones; a power cut right after leaves no broken program |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Updating while reading a comic reopens the comic after the restart |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | The automatic check at start no longer overrides a download in progress |
| <picture><img src="https://img.shields.io/badge/Setup-6366F1?style=flat-square" alt="Setup"></picture> | Uninstalling removes only its own update leftovers, not other *.old files |
| <picture><img src="https://img.shields.io/badge/Security-DC2626?style=flat-square" alt="Security"></picture> | yt-dlp is started by its full path, a planted yt-dlp.exe in the Downloads folder no longer runs |
| <picture><img src="https://img.shields.io/badge/Security-DC2626?style=flat-square" alt="Security"></picture> | “Open with the default app” no longer runs scripts (.bat, .js, .vbs, .reg …), they open for editing |

</details>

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
