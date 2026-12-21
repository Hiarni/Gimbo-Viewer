<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <b>Deutsch</b> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <a href="README.en.md">English</a>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Bilder, Videos und Musik in einem schlanken, sehr schnellen Fenster.**

Fenster in unter 0,1 Sekunden · fast jedes Bild-, Video- und Audioformat · Filmstreifen und Info-Leiste · Wiedergabe mit mpv · Deutsch und Englisch

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![Lizenz](https://img.shields.io/badge/Lizenz-GPL--3.0-f5a623)

[**Herunterladen**](../../releases/latest) · [**Alle Versionen**](../../releases) · [**Änderungen**](CHANGELOG.md)

<sub>Windows 10/11 (64 Bit) · portable ZIP · Bilder über die Windows-Codecs, Video und Musik über libmpv (mpv und FFmpeg) · keine Adminrechte · Oberfläche Deutsch und Englisch</sub>

</div>

![Gimbo Viewer mit einem Bild und dem Filmstreifen](docs/screenshots/bild.png)

## Schnellstart

1. Die **ZIP** aus [Releases](../../releases/latest) entpacken und `GimboViewer.exe` starten.
2. Eine Datei oder einen Ordner ins Fenster ziehen, **Öffnen …** wählen oder mit **Strg+V** einen Link einfügen.
3. Mit den Pfeiltasten blättern, mit **F11** oder einem Doppelklick in den Vollbildmodus, mit **Rechtsklick** zu allem Weiteren.

> Als Standardprogramm: im Explorer Rechtsklick auf eine Datei → *Öffnen mit* → *Andere App auswählen* → `GimboViewer.exe`. Bei einer SmartScreen-Warnung: *Weitere Informationen* → *Trotzdem ausführen*.

## Funktionen

| Bereich | Was es tut |
|---|---|
| **Bilder** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, RAW vieler Kameras und mehr; zoomen am Mauszeiger, 1:1, einpassen, drehen, spiegeln |
| **Video** | Fast jedes Format mit Hardware-Dekodierung; Untertitel und Tonspuren wählen, Kapitel, Tempo, Einzelbilder, Wiederholen |
| **Musik** | Cover mit unscharfem Hintergrund, Titel, Künstler, Album, Format; auf Wunsch spielt der nächste Titel im Ordner |
| **Filmstreifen** | Nachbardateien unten im Fenster, mit T ein- und ausblenden |
| **Info-Leiste** | Größe, Datei, Farbprofil, Aufnahmedaten und Histogramm, bei Video und Musik Spuren, Codecs und Bitraten |
| **Ordner** | Blättert durch alle Bilder, Videos und Lieder eines Ordners, sortiert nach Name, Datum oder Größe |
| **Weitermachen** | Videos und Lieder setzen dort fort, wo du aufgehört hast; die Startansicht zeigt die zuletzt geöffneten Dateien |
| **Ablage** | Bild oder Videobild kopieren, Pfad kopieren, im Ordner zeigen, in den Papierkorb legen |
| **Fenster** | Passt sich ans erste Medium an, Snap-Layouts, Vollbild, immer im Vordergrund; die Steuerung blendet sich nach kurzer Zeit aus |
| **Links** | Direkte Video- und Audio-Links; Seiten wie YouTube mit [yt-dlp](https://github.com/yt-dlp/yt-dlp) im PATH |

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video mit der schwebenden Steuerleiste"></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Musik mit Cover"></td>
</tr>
<tr>
<td><img src="docs/screenshots/info.png" alt="Bild mit Info-Leiste und Histogramm"></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Einstellungen"></td>
</tr>
</table>

## Tasten

| Taste | Bilder | Video und Musik |
|---|---|---|
| ← → | vorige / nächste Datei | 5 s zurück / vor (Umschalt 1 s, Strg 1 min) |
| ↑ ↓ | vorige / nächste Datei (gezoomt: verschieben) | lauter / leiser |
| Leertaste | nächste Datei | Pause |
| Mausrad | zoomen (mit Strg blättern, umstellbar) | Lautstärke |
| + − | zoomen | Lautstärke |
| 0 · 1 · F | einpassen · 1:1 · füllen | — · — · Vollbild |
| R · Umschalt+R · H | rechts drehen · links drehen · spiegeln | drehen |
| M · L · A · S | — | stumm · wiederholen · Tonspur · Untertitel |
| , . · [ ] | — | Einzelbild zurück / vor · langsamer / schneller |
| Pos1 · Ende | erste · letzte Datei | Anfang · letzte Datei |
| Entf | in den Papierkorb (mit Rückfrage) | in den Papierkorb |
| I · T | Info-Leiste · Filmstreifen | Info-Leiste |
| F11 oder Eingabe · Esc | Vollbild ein/aus · Vollbild verlassen, sonst schließen | |
| Strg+O · Strg+Umschalt+O | Datei öffnen · Ordner öffnen | |
| Strg+C · Strg+Umschalt+C | Bild kopieren · Pfad kopieren | Videobild kopieren · Pfad kopieren |
| Strg+V · Strg+E · Strg+, | Datei oder Link einfügen · im Ordner zeigen · Einstellungen | |

## Warum es so schnell ist

- **Natives Programm:** Rust, Win32 und Direct2D, keine Laufzeitumgebung; die EXE ist unter 1 MB groß.
- **Fenster in unter 0,1 Sekunden:** Das Bild wird schon dekodiert, während das Fenster entsteht. Das Zeichnen beginnt auf dem Prozessor, die Grafikkarte übernimmt nahtlos, sobald ihr Treiber geladen ist.
- **Nur so viele Pixel wie nötig:** Große JPEGs werden gleich beim Dekodieren auf Fenstergröße verkleinert; beim Hineinzoomen kommt die volle Auflösung nach.
- **Die Nachbarn liegen bereit:** Das nächste und vorige Bild werden im Hintergrund vorgeladen, Blättern geht ohne Wartezeit.
- **Video ohne Stocken:** Die Oberfläche wartet nie auf den Player; mpv merkt sich seine Shader, der zweite Start eines Videos ist schneller.

## Was geht und was nicht

- **Formate:** Bilder öffnet Gimbo Viewer über die Codecs von Windows. Fehlt einer (zum Beispiel HEIC ohne die *HEIF-Bilderweiterung*), übernimmt FFmpeg in libmpv. Animierte GIF und WebP laufen über mpv.
- **Keine Dateizuordnung:** Gimbo Viewer trägt sich nicht selbst als Standardprogramm ein, das bleibt deine Wahl unter *Öffnen mit*.
- **Noch keine Update-Prüfung:** Neue Versionen gibt es unter [Releases](../../releases).
- **Einstellungen** liegen in `%APPDATA%\Gimbo Viewer`, Vorschaubilder und der Shader-Speicher von mpv in `%LOCALAPPDATA%\Gimbo Viewer\cache`. Zum Entfernen den Ordner des Programms und diese beiden löschen.
- **Netz:** Gimbo Viewer verbindet sich nur mit Links, die du selbst öffnest. Kein Konto, keine Telemetrie.

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## Lizenz und Rechtliches

- **Lizenz:** [GPL-3.0](LICENSE) oder neuer, ohne Gewähr. Veränderte Fassungen dürfen nur mit Quellcode und unter derselben Lizenz weitergegeben werden.
- **Fremdkomponenten:** Die ZIP enthält `libmpv-2.dll` aus [mpv](https://mpv.io) mit [FFmpeg](https://ffmpeg.org) und weiteren Bibliotheken (GPL). Versionen und Quellen stehen in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Nur mit eigenen Medien oder mit Erlaubnis** ansehen und weitergeben.
- **Marken:** Windows ist eine Marke von Microsoft. Gimbo Viewer steht in keiner Verbindung zu Microsoft oder zum mpv-Projekt.

## Bauen

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <Pfad zu libmpv-2.dll>
```

Benötigt Rust (stable, MSVC) und `libmpv-2.dll`, zum Beispiel aus dem *mpv-dev*-Paket von [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). Das Skript baut `target\release\GimboViewer.exe` und packt die ZIP nach `dist\`. Ohne ZIP genügt `cargo build --release`; die DLL muss dann neben der EXE liegen.

---

<div align="center"><sub>Entwickelt von <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
