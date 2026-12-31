<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <b>Deutsch</b> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <a href="README.en.md">English</a>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Bilder, Videos und Musik in einem schlanken, sehr schnellen Fenster.**

Fenster in unter 0,1 Sekunden · über 200 Dateitypen · auch PDF, Comics, Office und 3D-Modelle · Wiedergabe mit mpv

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![Lizenz](https://img.shields.io/badge/Lizenz-GPL--3.0-f5a623)

[**Herunterladen**](../../releases/latest) · [**Alle Versionen**](../../releases) · [**Änderungen**](CHANGELOG.md)

<sub>Windows 10 ab 1809 oder 11 (64 Bit) · Setup oder portable ZIP · keine Adminrechte · Deutsch und Englisch</sub>

</div>

![Gimbo Viewer mit einem Bild und dem Filmstreifen](docs/screenshots/bild.png)

## Schnellstart

1. Aus [Releases](../../releases/latest) das **Setup** starten (ohne Adminrechte) oder die **portable ZIP** entpacken und `GimboViewer.exe` starten.
2. Eine Datei oder einen Ordner ins Fenster ziehen, **Öffnen …** wählen oder mit **Strg+V** einen Link einfügen.
3. Mit den Pfeiltasten blättern, **G** zeigt alle Dateien als Kacheln, **F11** das Vollbild, ein **Rechtsklick** alles Weitere.

> **Standardprogramm:** Das Setup trägt Gimbo Viewer unter *Öffnen mit* und in den *Standard-Apps* von Windows ein. Als Typ zeigt der Explorer weiter das Dateiformat, etwa „JPG-Datei“.
> SmartScreen-Warnung: *Weitere Informationen* → *Trotzdem ausführen*.

## Funktionen

| Bereich | Was es tut |
|---|---|
| **Bilder** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, PSD, EXR, RAW und mehr; Zoom am Mauszeiger, Lupe mit Pixelfarbe, richtige Farben mit Farbprofil |
| **HDR-Fotos** | Leuchten auf HDR-Bildschirmen in voller Helligkeit: JPEG mit Gain-Map, HDR-AVIF, HDR-HEIC und JPEG XR |
| **Bearbeiten** | Drehung verlustfrei speichern, zuschneiden, Format wechseln, als Hintergrundbild setzen |
| **Größe ändern** | Ein Bild oder alle im Ordner, auf Wunsch mit höchster Dateigröße und ohne Aufnahmedaten und Ort |
| **Drucken** | Bilder und PDFs mit **Strg+P**, passend auf das Blatt gedreht |
| **Aussortieren** | **V** behält, **X** legt weg; am Ende geht alles auf einmal in den Papierkorb oder in einen Ordner. Die Marken bleiben, auch wenn du erst morgen weitermachst |
| **Dateien** | Umbenennen, in zuletzt benutzte Ordner verschieben oder kopieren, gleiche Dateien finden; **Strg+Z** macht Dateiaktionen rückgängig |
| **Fotos** | Live- und Bewegungsfotos von iPhone, Pixel und Galaxy, Aufnahmeort auf der Karte, zwei Bilder gekoppelt vergleichen, Diashow, Text im Bild kopieren |
| **Video** | Fast jedes Format mit Hardware-Dekodierung und HDR, Vorschaubild über der Suchleiste, Kapitel, Tempo, Einzelbilder, A–B-Schleife, Bild in Bild, Schlaf-Timer; DVD und Blu-ray als Ordner oder Abbild |
| **Untertitel** | Größer, kleiner oder höher setzen, zeitlich verschieben, zwei zugleich zeigen; eine Untertiteldatei neben dem Video lädt von selbst oder lässt sich hineinziehen |
| **Ton** | Tonspur wählen und zeitlich verschieben, Lautstärke bis 200 % oder auf Wunsch angeglichen |
| **Equalizer** | Zehn Regler und fertige Einstellungen für Stimmen, Bass und Höhen (**E**) |
| **Ausschnitte** | Das Stück zwischen A und B als Video oder Musik ohne Verlust oder als GIF speichern; einzelne Videobilder speichern oder kopieren |
| **Musik** | Cover, Titel, Künstler und Album, Wiedergabelisten, der nächste Titel folgt von selbst |
| **Liedtexte** | Laufen mit, aus `.lrc`-Dateien und Tags; ein Klick auf eine Zeile springt dorthin (**Y**) |
| **Dokumente** | PDF, Text und Quelltext, Schriften, Office, XPS und Mails; Text markieren und kopieren, auch in eingescannten PDFs |
| **Archive und Comics** | ZIP, 7z, RAR, TAR, CBZ, CBR und EPUB wie einen Ordner durchblättern |
| **3D-Modelle** | STL, OBJ, PLY, glTF und GLB drehen, verschieben, zoomen |
| **Blättern** | Nach Name, Datum oder Größe, mit Filmstreifen unten im Fenster; neue Dateien im Ordner erscheinen von selbst |
| **Übersicht** | Alle Dateien als Kacheln nach Monat, auf Wunsch mit Unterordnern, Suche nach Namen mit **Strg+F** |
| **Info-Leiste** | Größe, Farbprofil, Kamera, Histogramm; auf Wunsch jede Spur, alle Tags und die Prüfsumme, ein Klick kopiert den Wert; fest oder nur am rechten Rand |
| **Weitermachen** | Videos und Lieder setzen dort fort, wo du aufgehört hast; der Verlauf lässt sich löschen oder abschalten |
| **Medientasten** | Tastatur, Kopfhörer und die Mediensteuerung von Windows bedienen den Viewer, mit Titel und Cover |
| **Fenster** | Knöpfe und Fortschritt in der Taskleiste, Snap-Layouts, immer im Vordergrund, mehrere Fenster, eigene Startgröße |
| **Einstellungen** | Viele Funktionen einzeln abschaltbar, jede Aktion auf eigene Tasten legen, Maus frei belegen, Oberfläche von 100 bis 175 %; mit Suche |
| **Updates** | Nur mit Gimbo-Signatur; automatisch beim Schließen, als Hinweis oder aus; auch in der portablen Fassung |
| **Links** | Direkte Video- und Audio-Links; Seiten wie YouTube mit [yt-dlp](https://github.com/yt-dlp/yt-dlp) im PATH |

## Tasten

| Taste | Was sie tut |
|---|---|
| ← → | vorige / nächste Datei, bei Video und Musik 5 s zurück / vor |
| Leertaste | Pause, bei Bildern nächste Datei |
| Mausrad | zoomen, bei Video und Musik Lautstärke |
| G · T · I | Übersicht · Filmstreifen · Info-Leiste |
| V · X | aussortieren: behalten · weg |
| F11 · Esc | Vollbild · verlassen oder schließen |
| Strg+, | Einstellungen |

Alle Tasten lassen sich im Reiter **Tasten & Maus** ändern; jeder Knopf nennt beim Darüberfahren seine Taste.

<details>
<summary><b>Alle Tasten anzeigen</b></summary>

<br>

| Taste | Bilder | Video und Musik |
|---|---|---|
| ← → | vorige / nächste Datei | 5 s zurück / vor, gehalten schneller (Umschalt 1 s, Strg 1 min) |
| ↑ ↓ | vorige / nächste Datei (gezoomt: verschieben) | lauter / leiser |
| Bild ↑ · Bild ↓ | vorige · nächste Datei | vorige · nächste Datei |
| Pos1 · Ende | erste · letzte Datei | Anfang · letzte Datei |
| Leertaste | nächste Datei | Pause (auch P) |
| Mausrad | zoomen (mit Strg blättern, umstellbar) | Lautstärke (umstellbar auf Spulen) |
| + − | zoomen | Lautstärke |
| 0 · 1 · F | einpassen · 1:1 · füllen | — · — · Vollbild |
| R · Umschalt+R · H | rechts drehen · links drehen · spiegeln | drehen |
| C · K · L · F5 | zuschneiden · vergleichen · Live-Foto · Diashow | L: wiederholen |
| Strg+R | Größe ändern | — |
| Alt (halten) | Lupe mit Pixelfarbe | — |
| M · A · S | — | stumm · Tonspur · Untertitel |
| J · N (Umschalt: früher) | — | Untertitel · Ton 0,1 s später |
| E · Y | — | Klang (Equalizer) · Liedtext |
| B · Z | — | A–B-Schleife · Schlaf-Timer |
| , . · [ ] | — | Einzelbild zurück / vor · langsamer / schneller |
| Strg+S | Drehung speichern | Videobild speichern |
| Strg+C | Bild kopieren | Videobild kopieren |
| Strg+P | drucken (auch PDF) | Bild in Bild |

| Überall | |
|---|---|
| V · X | aussortieren: behalten · weg |
| I · Umschalt+I · T · G | Info-Leiste · alle Details · Filmstreifen · Übersicht |
| D · Strg+F (in der Übersicht) | gleiche Dateien suchen · nach Namen suchen |
| Entf | in den Papierkorb |
| F2 · Strg+M · Strg+Z | umbenennen · in Ordner verschieben oder kopieren · rückgängig |
| Strg+O · Strg+Umschalt+O · Strg+V | Datei öffnen · Ordner öffnen · Datei oder Link einfügen |
| Strg+Umschalt+S · Strg+Umschalt+C · Strg+E | speichern unter · Pfad kopieren · im Ordner zeigen |
| F11 oder Eingabe · Esc · Strg+, | Vollbild · verlassen oder schließen · Einstellungen |

**PDF und Text:** Bild ↑ / Bild ↓ und die Leertaste blättern, **W** schaltet bei Text den Zeilenumbruch, Umschalt+Mausrad verschiebt seitlich, Strg+Umschalt+Mausrad zoomt PDFs. Markieren mit Ziehen, Doppelklick (Wort), Dreifachklick (Zeile), Umschalt+Klick oder Strg+A; Strg+C kopiert die Markierung, sonst den ganzen Text.

**3D-Modelle:** Ziehen oder Pfeiltasten drehen, Umschalt+Ziehen verschiebt, die Leertaste lässt das Modell langsam drehen.

</details>

## Warum es so schnell ist

- **Nativ:** Rust, Win32, Direct2D und Direct3D, keine Laufzeitumgebung; die EXE ist nur gut 3 MB groß.
- **Sofort da:** Das Bild wird schon dekodiert, während das Fenster entsteht.
- **JPEG doppelt so schnell:** zune-jpeg statt des Windows-Decoders, ein 9-Megapixel-Foto in rund 24 statt 52 ms.
- **Blättern ohne Warten:** Die Nachbarbilder sind vorgeladen, große JPEGs werden gleich auf Fenstergröße dekodiert; beim Hineinzoomen kommt die volle Auflösung nach.
- **Das Fenster wartet nie:** Player, Ordner, PDFs und Dateien auf dem NAS laden im Hintergrund.

## Was geht und was nicht

- **Prozessor:** Videos, Musik, animierte Bilder und einige Bildformate wie PSD und EXR brauchen AVX2 (Intel ab etwa 2013, AMD ab etwa 2015); gängige Fotos, Dokumente und 3D-Modelle laufen auch ohne.
- **Formate:** Bilder laufen über die Codecs von Windows; fehlt einer, etwa für HEIC, übernimmt FFmpeg. Bei RAW hilft die eingebettete Vorschau. EPS/AI, MIDI und DICOM gehen nicht.
- **HDR-Fotos:** HEIC vom iPhone erscheint ohne den HDR-Anteil, Windows gibt ihn nicht heraus.
- **Archive:** 7z und RAR (auch CB7 und CBR) entpackt Windows erst ab Windows 11, ZIP und TAR auch unter Windows 10; höchstens 4 GB entpackt.
- **PDF und 3D:** PDFs mit Kennwort und gepackte glTF-Modelle (Draco, meshopt) öffnen nicht.
- **Ausschnitte ohne Verlust** beginnen am Schlüsselbild vor A und können dadurch etwas länger werden.
- **Papierkorb:** Gibt es auf einem Laufwerk keinen (USB-Stick, Netzlaufwerk), löscht Windows endgültig; der Viewer sagt das und fragt vorher.
- **Office** braucht Office oder einen anderen Vorschau-Handler in Windows, sonst bleibt die Fläche leer.
- **Texterkennung** ist die von Windows, läuft auf dem PC und kennt die Sprachen deines Benutzerprofils, soweit ihr Sprachpaket installiert ist.
- **Netz:** Verbindet sich nur mit GitHub (Updates, abschaltbar) und mit Links, die du selbst öffnest. Kein Konto, keine Telemetrie.
- **Speicherorte:** Einstellungen in `%APPDATA%\Gimbo Viewer`, Zwischenspeicher in `%LOCALAPPDATA%\Gimbo Viewer\cache` (entpackte Archive bis 8 GB, nach drei Tagen ohne Öffnen gelöscht). Wer alles entfernen will, löscht nach dem Deinstallieren auch diese Ordner.

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video mit der schwebenden Steuerleiste"><br><sub><b>Video</b></sub></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Musik mit Cover"><br><sub><b>Musik</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/liedtext.png" alt="Lied mit mitlaufendem Liedtext"><br><sub><b>Mitlaufender Liedtext</b></sub></td>
<td><img src="docs/screenshots/aussortieren.png" alt="Fotos aussortieren mit Behalten und Weg"><br><sub><b>Aussortieren</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/uebersicht.png" alt="Übersicht aller Dateien als Kacheln"><br><sub><b>Übersicht</b></sub></td>
<td><img src="docs/screenshots/info.png" alt="Bild mit Info-Leiste und Histogramm"><br><sub><b>Info-Leiste</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/modell.png" alt="3D-Modell"><br><sub><b>3D-Modell</b></sub></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Einstellungen"><br><sub><b>Einstellungen</b></sub></td>
</tr>
</table>

<details>
<summary><b>Weitere Ansichten zeigen</b></summary>

<br>

<table>
<tr>
<td width="50%"><img src="docs/screenshots/klang.png" alt="Klang mit zehn Reglern"><br><sub><b>Equalizer</b></sub></td>
<td width="50%"><img src="docs/screenshots/untertitel.png" alt="Menü für Untertitel mit Versatz, Größe und Position"><br><sub><b>Untertitel</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/ausschnitt.png" alt="Stück zwischen A und B speichern"><br><sub><b>Ausschnitt speichern</b></sub></td>
<td><img src="docs/screenshots/groesse.png" alt="Größe ändern mit Länge, Dateigröße und Format"><br><sub><b>Größe ändern</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/umbenennen.png" alt="Datei umbenennen"><br><sub><b>Umbenennen</b></sub></td>
<td><img src="docs/screenshots/ordner.png" alt="In einen zuletzt benutzten Ordner verschieben oder kopieren"><br><sub><b>In Ordner ablegen</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/suche.png" alt="Suche in der Übersicht mit Unterordnern"><br><sub><b>Suche mit Unterordnern</b></sub></td>
<td><img src="docs/screenshots/vergleichen.png" alt="Zwei Bilder nebeneinander"><br><sub><b>Vergleichen</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/pdf.png" alt="PDF mit markiertem Text"><br><sub><b>PDF mit markiertem Text</b></sub></td>
<td><img src="docs/screenshots/menue.png" alt="Rechtsklick-Menü mit Drucken und allen Aktionen"><br><sub><b>Rechtsklick-Menü, oben auch Drucken</b></sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/start.png" alt="Startseite mit zuletzt geöffneten Dateien"><br><sub><b>Startseite</b></sub></td>
<td><img src="docs/screenshots/tasten.png" alt="Einstellungen für Tasten und Maus"><br><sub><b>Tasten &amp; Maus</b></sub></td>
</tr>
</table>

</details>

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## Lizenz und Rechtliches

- **Lizenz:** [GPL-3.0](LICENSE) oder neuer, ohne Gewähr. Veränderte Fassungen dürfen nur mit Quellcode und unter derselben Lizenz weitergegeben werden.
- **Fremdkomponenten:** Setup und ZIP enthalten `libmpv-2.dll` aus [mpv](https://mpv.io) mit [FFmpeg](https://ffmpeg.org) (GPL), die EXE windows-rs, zune-jpeg und miniz_oxide (MIT/Apache). Versionen und Quellen: [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Nutzung:** Nur mit eigenen Medien oder mit Erlaubnis.
- **Marken:** Windows ist eine Marke von Microsoft. Gimbo Viewer steht in keiner Verbindung zu Microsoft oder zum mpv-Projekt.

## Bauen

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <Pfad zu libmpv-2.dll> -Test
```

Benötigt Rust (stable, MSVC) und `libmpv-2.dll`, zum Beispiel aus dem *mpv-dev*-Paket von [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). Das Skript baut die EXE, packt die ZIP nach `dist\` und mit [Inno Setup 6](https://jrsoftware.org/isinfo.php) auch das Setup. Ohne Paket genügt `cargo build --release`, die DLL muss dann neben der EXE liegen.

---

<div align="center"><sub>Entwickelt von <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
