<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <b>Deutsch</b> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <a href="README.en.md">English</a>

<img src="docs/icon.png" width="112" alt="Gimbo Viewer">

# Gimbo Viewer

**Bilder, Videos und Musik in einem schlanken, sehr schnellen Fenster.**

Fenster in unter 0,1 Sekunden · über 180 Formate · PDF, Comics, Text und 3D-Modelle · Übersicht und Duplikatsuche · Wiedergabe mit mpv · Deutsch und Englisch

![Version](https://img.shields.io/github/v/release/Hiarni/Gimbo-Viewer?label=Version&color=5b6cff)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCcgZmlsbD0nd2hpdGUnPjxwYXRoIGQ9J00zIDNoMThhMSAxIDAgMCAxIDEgMXYxMmExIDEgMCAwIDEtMSAxaC03djJoM3YySDd2LTJoM3YtMkgzYTEgMSAwIDAgMS0xLTFWNGExIDEgMCAwIDEgMS0xem0xIDJ2MTBoMTZWNXonLz48L3N2Zz4%3D&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Direct2D_%C2%B7_libmpv-b7410e?logo=rust&logoColor=white)
![Lizenz](https://img.shields.io/badge/Lizenz-GPL--3.0-f5a623)

[**Herunterladen**](../../releases/latest) · [**Alle Versionen**](../../releases) · [**Änderungen**](CHANGELOG.md)

<sub>Windows 10/11 (64 Bit) · Setup oder portable ZIP · Bilder über die Windows-Codecs und zune-jpeg, Video und Musik über libmpv (mpv und FFmpeg) · keine Adminrechte · Oberfläche Deutsch und Englisch</sub>

</div>

![Gimbo Viewer mit einem Bild und dem Filmstreifen](docs/screenshots/bild.png)

## Schnellstart

1. Aus [Releases](../../releases/latest) das **Setup** `Gimbo-Viewer-Setup-v….exe` starten (für dein Konto, ohne Adminrechte) oder die **ZIP** entpacken und `GimboViewer.exe` starten.
2. Eine Datei oder einen Ordner ins Fenster ziehen, **Öffnen …** wählen oder mit **Strg+V** einen Link einfügen.
3. Mit den Pfeiltasten blättern, mit **G** alle Dateien als Kacheln sehen, mit **F11** oder einem Doppelklick in den Vollbildmodus, mit **Rechtsklick** zu allem Weiteren.

> Als Standardprogramm: Das Setup trägt Gimbo Viewer unter *Öffnen mit* und in den Windows-*Standard-Apps* ein und öffnet sie am Ende auf Wunsch. Bei einer SmartScreen-Warnung: *Weitere Informationen* → *Trotzdem ausführen*.
>
> Videos und Musik brauchen einen Prozessor mit AVX2 (Intel ab etwa 2013, AMD ab etwa 2015); Bilder, Dokumente und 3D-Modelle zeigt der Viewer auch ohne.

## Funktionen

| Bereich | Was es tut |
|---|---|
| **Bilder** | JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, SVG, PSD, EXR, RAW vieler Kameras (auch ohne Codec über die eingebettete Vorschau) und mehr; zoomen am Mauszeiger, 1:1, einpassen, drehen, spiegeln, Lupe mit Pixelfarbe; richtige Farben auch mit eigenem Farbprofil (Display P3, Adobe RGB); HDR-Fotos in voller Helligkeit auf HDR-Bildschirmen |
| **Bearbeiten** | Drehung verlustfrei ins JPEG speichern, zuschneiden, Größe ändern (ein Bild oder alle im Ordner, auf Wunsch mit höchster Dateigröße und ohne Aufnahmedaten und Ort), *Speichern unter*, drucken, als Hintergrundbild setzen |
| **Aufräumen** | Aussortieren mit V (behalten) und X (weg), am Ende alles auf einmal in den Papierkorb oder in einen Ordner; umbenennen (F2), in Ordner verschieben oder kopieren (Strg+M), Dateiaktionen rückgängig machen (Strg+Z) |
| **Fotos** | Live- und Bewegungsfotos von iPhone, Pixel und Galaxy abspielen (L), Aufnahmeort auf der Karte, zwei Bilder gekoppelt vergleichen (K), Diashow (F5), Text im Bild kopieren (Rechtsklick) |
| **Video** | Fast jedes Format mit Hardware-Dekodierung und HDR; Vorschaubild über der Suchleiste, Kapitelmarken, Untertitel und Tonspuren (verschieben, Größe und Lage, zwei Untertitel zugleich), Tempo, Lautstärke bis 200 % wie bei VLC, Einzelbilder, A–B-Schleife, Ausschnitt ohne Verlust oder als GIF speichern, Videobild speichern, Bild in Bild, Schlaf-Timer; DVD und Blu-ray als Ordner oder Abbild |
| **Musik** | Cover mit unscharfem Hintergrund, Titel, Künstler, Album, Format; mitlaufende Liedtexte aus `.lrc`-Dateien und Tags (Y), Equalizer mit zehn Reglern (E, auch für Filme), Lautstärke angleichen, Wiedergabeliste aus mehreren Dateien, der nächste Titel im Ordner |
| **Dokumente** | PDF mit der PDF-Engine von Windows, Text und Quelltext, Schriften als Vorschau, Office und XPS über die Windows-Vorschau; Text markieren und kopieren, in PDFs (auch eingescannten) über die Texterkennung von Windows; gezoomte PDFs und lange Zeilen seitlich verschieben |
| **Archive** | ZIP, 7z, RAR, TAR, CBZ, CBR und EPUB wie einen Ordner durchblättern, ohne selbst zu entpacken |
| **3D-Modelle** | STL, OBJ, PLY, glTF und GLB mit Direct3D: drehen, verschieben, zoomen, mit sauberen Kanten |
| **Übersicht** | Alle Dateien des Ordners als Kacheln, nach Monat geordnet (G), auf Wunsch mit allen Unterordnern; nach Namen suchen (Strg+F), gleiche Dateien finden und aufräumen (D) |
| **Info-Leiste** | Größe, Datei, Farbprofil, Kamera, Histogramm; auf Wunsch alle Details: jede Spur, Tags, Kapitel, Windows-Eigenschaften, Prüfsumme, Werte per Klick kopieren; fest oder nur, solange die Maus am rechten Rand ist |
| **Filmstreifen** | Nachbardateien unten im Fenster, mit T ein- und ausblenden |
| **Weitermachen** | Videos und Lieder setzen dort fort, wo du aufgehört hast, mit den Spuren von damals; die Startansicht zeigt die zuletzt geöffneten Dateien. Der Verlauf lässt sich abschalten, ganz löschen oder Eintrag für Eintrag entfernen |
| **Fenster** | Startet wie zuletzt, passend zum ersten Medium oder in einer eigenen Größe; Snap-Layouts, Vollbild, immer im Vordergrund, Fortschritt und Knöpfe in der Taskleiste, Medientasten und Windows-Mediensteuerung; mehrere Fenster teilen sich Einstellungen und Verlauf, auch klein bleibt alles erreichbar. Die Oberfläche passt ihre Größe dem Bildschirm an oder bleibt fest bei 100 bis 175 % |
| **Bedienung** | Jede Aktion frei auf eine oder zwei Tasten legen oder abschalten, Mausrad, Klick, Doppelklick, mittlere und Seitentasten wählen (Reiter *Tasten & Maus*); jeder Knopf nennt beim Darüberfahren, was er tut, und seine Taste; Einstellungen in Reitern mit Suche (Strg+F); das Rechtsklick-Menü lässt sich auch im kleinen Fenster durchblättern |
| **Updates** | Prüft auf neue Versionen mit Gimbo-Signatur; automatisch beim Schließen, nur als Hinweis oder aus; die Änderungen stehen in den Einstellungen |
| **Links** | Direkte Video- und Audio-Links; Seiten wie YouTube mit [yt-dlp](https://github.com/yt-dlp/yt-dlp) im PATH |

<table>
<tr>
<td width="50%"><img src="docs/screenshots/video.png" alt="Video mit der schwebenden Steuerleiste"></td>
<td width="50%"><img src="docs/screenshots/musik.png" alt="Musik mit Cover"></td>
</tr>
<tr>
<td><img src="docs/screenshots/uebersicht.png" alt="Übersicht aller Dateien als Kacheln"></td>
<td><img src="docs/screenshots/modell.png" alt="3D-Modell"></td>
</tr>
<tr>
<td><img src="docs/screenshots/info.png" alt="Bild mit Info-Leiste und Histogramm"></td>
<td><img src="docs/screenshots/einstellungen.png" alt="Einstellungen"></td>
</tr>
<tr>
<td><img src="docs/screenshots/liedtext.png" alt="Lied mit mitlaufendem Liedtext"></td>
<td><img src="docs/screenshots/aussortieren.png" alt="Fotos aussortieren mit Behalten und Weg"></td>
</tr>
</table>

## Tasten

| Taste | Bilder | Video und Musik |
|---|---|---|
| ← → | vorige / nächste Datei | 5 s zurück / vor, gehalten schneller (Umschalt 1 s, Strg 1 min) |
| ↑ ↓ | vorige / nächste Datei (gezoomt: verschieben) | lauter / leiser |
| Leertaste | nächste Datei | Pause |
| Mausrad | zoomen (mit Strg blättern, umstellbar) | Lautstärke (umstellbar auf Spulen) |
| + − | zoomen | Lautstärke |
| 0 · 1 · F | einpassen · 1:1 · füllen | — · — · Vollbild |
| R · Umschalt+R · H | rechts drehen · links drehen · spiegeln | drehen |
| C · K · L · F5 | zuschneiden · vergleichen · Live-Foto · Diashow | — |
| V · X | aussortieren: behalten · weg | aussortieren: behalten · weg |
| Strg+R | Größe ändern | — |
| Alt (halten) | Lupe mit Pixelfarbe | — |
| M · L · A · S | — | stumm · wiederholen · Tonspur · Untertitel |
| B · Z | — | A–B-Schleife · Schlaf-Timer |
| E · Y | — | Klang (Equalizer) · Liedtext |
| J · N (Umschalt: früher) | — | Untertitel · Ton 0,1 s später |
| , . · [ ] | — | Einzelbild zurück / vor · langsamer / schneller |
| Pos1 · Ende | erste · letzte Datei | Anfang · letzte Datei |
| Entf | in den Papierkorb (mit Rückfrage) | in den Papierkorb |
| I · Umschalt+I · T · G | Info-Leiste · alle Details · Filmstreifen · Übersicht | |
| D · Strg+F (in der Übersicht) | gleiche Dateien suchen · nach Namen suchen | |
| F2 · Strg+M · Strg+Z | umbenennen · in Ordner verschieben oder kopieren · rückgängig | |
| F11 oder Eingabe · Esc | Vollbild ein/aus · Vollbild verlassen, sonst schließen | |
| Strg+O · Strg+Umschalt+O | Datei öffnen · Ordner öffnen | |
| Strg+S · Strg+Umschalt+S | Drehung speichern · speichern unter | Videobild speichern |
| Strg+C · Strg+Umschalt+C | Bild kopieren · Pfad kopieren | Videobild kopieren · Pfad kopieren |
| Strg+P | drucken (auch PDF) | Bild in Bild |
| Strg+V · Strg+E · Strg+, | Datei oder Link einfügen · im Ordner zeigen · Einstellungen | |

Das ist die Grundbelegung: Im Reiter **Tasten & Maus** der Einstellungen bekommt jede Aktion eigene Tasten oder wird abgeschaltet; Hinweise und Menü zeigen dann die eigene Belegung.

In PDF und Text blättern Bild auf / Bild ab und die Leertaste, **W** schaltet bei Text den Zeilenumbruch, **Umschalt+Mausrad** verschiebt gezoomte PDFs und Text ohne Umbruch seitlich, **Strg+Umschalt+Mausrad** zoomt PDFs. Text markiert man mit Ziehen, Doppelklick (Wort), Dreifachklick (Zeile), Umschalt+Klick und Strg+A; Strg+C kopiert die Markierung, ohne Markierung den ganzen Text. 3D-Modelle drehen mit Ziehen oder den Pfeiltasten, Umschalt+Ziehen verschiebt, die Leertaste lässt sie langsam drehen.

## Warum es so schnell ist

- **Natives Programm:** Rust, Win32, Direct2D und Direct3D, keine Laufzeitumgebung; die EXE ist nur gut 3 MB groß.
- **Fenster in unter 0,1 Sekunden:** Das Bild wird schon dekodiert, während das Fenster entsteht. Das Zeichnen beginnt auf dem Prozessor, die Grafikkarte übernimmt nahtlos, sobald ihr Treiber geladen ist.
- **JPEG doppelt so schnell:** zune-jpeg statt des Windows-Decoders, ein 9-Megapixel-Foto in rund 24 statt 52 ms; Fotos mit Farbprofil und Sonderfälle bleiben bei Windows.
- **Nur so viele Pixel wie nötig:** Große JPEGs werden gleich beim Dekodieren auf Fenstergröße verkleinert; beim Hineinzoomen kommt die volle Auflösung nach.
- **Die Nachbarn liegen bereit:** Das nächste und vorige Bild werden im Hintergrund vorgeladen, Blättern geht ohne Wartezeit.
- **Das Fenster wartet nie:** Ordner, PDFs, Verknüpfungen, ISO-Abbilder und Dateien auf dem NAS öffnen im Hintergrund; ein Netzlaufwerk, das erst aufwachen muss, hält die Oberfläche nicht an.
- **Video ohne Stocken:** Die Oberfläche wartet nie auf den Player; libmpv lädt im Hintergrund, mpv merkt sich seine Shader, der zweite Start eines Videos ist schneller.

## Was geht und was nicht

- **Formate:** Bilder öffnet Gimbo Viewer über die Codecs von Windows. Fehlt einer (zum Beispiel HEIC ohne die *HEIF-Bilderweiterung*), übernimmt FFmpeg in libmpv. Animierte GIF und WebP laufen über mpv. EPS/AI, MIDI und DICOM öffnet Gimbo Viewer nicht.
- **HDR-Fotos:** JPEG mit Gain-Map (Pixel, Galaxy und andere), HDR-AVIF, HDR-HEIC und JPEG XR. HEIC-Fotos vom iPhone erscheinen ohne den HDR-Anteil, Windows gibt ihn nicht heraus.
- **Ausschnitte** ohne Verlust beginnen am Schlüsselbild vor A. Filme aus MKV und einigen anderen Formaten enden auch erst am nächsten Schlüsselbild und werden dadurch etwas länger.
- **Papierkorb:** Ist er in Windows für ein Laufwerk abgeschaltet oder gibt es dort keinen (USB-Stick, Netzlaufwerk), löscht Windows endgültig; der Viewer sagt das und fragt vorher.
- **Office-Dateien** zeigt Gimbo Viewer über die Vorschau, die Windows dafür hat; ohne Office oder einen passenden Vorschau-Handler bleibt die Fläche leer.
- **Updates:** Gimbo Viewer installiert nur Pakete, die mit dem Gimbo-Schlüssel signiert sind. Im portablen Ordner tauscht es sich selbst aus, wenn der Ordner beschreibbar ist.
- **Einstellungen** liegen in `%APPDATA%\Gimbo Viewer`, Vorschaubilder, entpackte Archive (bis 8 GB, nach drei Tagen ohne Öffnen gelöscht) und der Shader-Speicher von mpv in `%LOCALAPPDATA%\Gimbo Viewer\cache`. Zum Entfernen deinstallieren (oder den Programmordner löschen) und diese beiden Ordner löschen.
- **Texterkennung** in PDFs und Bildern nutzt die Erkennung von Windows in den Sprachen deines Benutzerprofils; sie läuft auf dem PC, ohne Download. Fehlt für eine Sprache das Windows-Sprachpaket, wird nichts erkannt.
- **Netz:** Gimbo Viewer verbindet sich nur mit GitHub für die Update-Prüfung (abschaltbar) und mit Links, die du selbst öffnest. Kein Konto, keine Telemetrie.

<p align="center"><img src="docs/banner.png" width="760" alt="Gimbo Viewer"></p>

## Lizenz und Rechtliches

- **Lizenz:** [GPL-3.0](LICENSE) oder neuer, ohne Gewähr. Veränderte Fassungen dürfen nur mit Quellcode und unter derselben Lizenz weitergegeben werden.
- **Fremdkomponenten:** Setup und ZIP enthalten `libmpv-2.dll` aus [mpv](https://mpv.io) mit [FFmpeg](https://ffmpeg.org) und weiteren Bibliotheken (GPL). In der EXE stecken windows-rs, zune-jpeg und miniz_oxide (MIT/Apache). Versionen und Quellen stehen in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
- **Nur mit eigenen Medien oder mit Erlaubnis** ansehen und weitergeben.
- **Marken:** Windows ist eine Marke von Microsoft. Gimbo Viewer steht in keiner Verbindung zu Microsoft oder zum mpv-Projekt.

## Bauen

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv <Pfad zu libmpv-2.dll> -Test
```

Benötigt Rust (stable, MSVC) und `libmpv-2.dll`, zum Beispiel aus dem *mpv-dev*-Paket von [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases). Das Skript baut `target\release\GimboViewer.exe`, packt die ZIP nach `dist\` und mit [Inno Setup 6](https://jrsoftware.org/isinfo.php) auch das Setup. Ohne Paket genügt `cargo build --release`; die DLL muss dann neben der EXE liegen. Bei jeder neuen Version baut GitHub Actions Setup und ZIP als Release-Entwurf.

---

<div align="center"><sub>Entwickelt von <a href="https://github.com/Hiarni">Hiarni</a> · <a href="LICENSE">GPL-3.0</a></sub></div>
