<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <b>Deutsch</b> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <a href="CHANGELOG.en.md">English</a>

<img src="docs/icon.png" width="72" alt="Gimbo Viewer">

# Änderungen

**Alle Neuerungen im Gimbo Viewer, die neueste Version zuerst.**

[README](README.md)

</div>

## 1.3.3

- Drei Fehlerbehebungen: lange PDFs, eigene Tastenbelegung und Dateiwechsel mit Ton

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-3.svg" alt="3 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Lange PDFs: Seiten bleiben nach schnellem Scrollen nicht mehr leer, ihr Text lässt sich wieder markieren |
| <picture><img src="https://img.shields.io/badge/Tasten-8B5CF6?style=flat-square" alt="Tasten"></picture> | Eine einer Aktion weggenommene oder abgeschaltete Taste behält in Übersicht, Zuschneiden, Texten und PDFs ihre feste Aufgabe (Enter öffnet und speichert, Pfeile und Leertaste bewegen) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Kein kurzes Warten mehr beim Dateiwechsel mit Ton: die Lautsprecher werden nur noch abgefragt, wenn über 100 % verstärkt wird |

</details>

## 1.3.2

- Lautstärke über 100 % mit sauberem Begrenzer statt Abrunden, auch Filme mit 5.1-Ton werden lauter

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-1.svg" alt="1 Fehlerbehebung – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Lautstärke über 100 % klingt sauber und wird auch bei Filmen mit 5.1-Ton lauter (etwa +5 dB bei 150 %, +8 bis +9 dB bei 200 %); in 1.3.1 klirrte es bei 200 % und Windows regelte es wieder herunter |

</details>

## 1.3.1

- Lautstärke über 100 % mit eigener Verstärkung und weichem Begrenzer: wirklich lauter, ohne zu übersteuern

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-1.svg" alt="1 Fehlerbehebung – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Lautstärke über 100 % wird jetzt wirklich lauter (bis etwa 11 dB bei 200 %), ohne zu übersteuern; ab Werk geht der Regler bis 200 % |

</details>

## 1.3.0

- Lautstärke über 100 % wie bei VLC: höchste Lautstärke wählbar bis 200 %, der Regler wird über 100 % orange und rastet bei 100 % ein
- Verlauf abschaltbar: „Zuletzt geöffnet merken“ aus, dann wird nichts mehr gespeichert
- Verlauf löschen in den Einstellungen, einzelne Einträge mit dem × auf der Startseite

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-1.svg" alt="1 Fehlerbehebung – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein Doppelklick aufs Video pausiert es wirklich nicht mehr (in 1.2.0 tat er es noch nach dem Vollbild) |

</details>

## 1.2.0

- Neuer Reiter „Tasten & Maus“: jede Aktion auf eine oder zwei eigene Tasten legen oder abschalten, bei doppelter Belegung tauschen; Hinweise und Menü zeigen die eigene Belegung
- Maus wählbar: Mausrad bei Bildern und bei Video, Klick und Doppelklick, mittlere Maustaste und Seitentasten
- Text markieren und kopieren in Text- und Quelltextdateien: Ziehen, Doppelklick, Dreifachklick, Umschalt+Klick, Strg+A, Strg+C und im Rechtsklick-Menü
- Text in PDFs markieren und kopieren, auch in eingescannten, über die Texterkennung von Windows (auf dem PC, abschaltbar)
- „Text im Bild kopieren“ im Rechtsklick-Menü

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-2.svg" alt="2 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Der Mauszeiger flackert am Fensterrand nicht mehr, Ränder und Ecken zum Ziehen sind leichter zu treffen |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein Doppelklick aufs Video schaltet nur noch Vollbild und pausiert nicht mehr nebenbei |

</details>

## 1.1.0

- Einstellungen in Reitern (Allgemein, Bilder, Werkzeuge, Video & Musik, Dokumente & 3D, Update, Über), mit Suche (Strg+F) und Bildlaufleiste
- Hinweise beim Darüberfahren: Jeder Knopf nennt, was er tut, und seine Taste
- Eigene Startgröße des Fensters: wie zuletzt, passend zum Medium oder in einer festen Größe
- Info-Leiste „Am Rand“: gleitet herein, sobald die Maus an den rechten Rand fährt
- Bildlaufleisten zum Ziehen in Einstellungen, Info-Leiste und Übersicht

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-2.svg" alt="2 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Minimieren, Maximieren und Schließen lagen unter der Info-Leiste und den Einstellungen, jetzt sind sie dort sichtbar und bedienbar |
| <picture><img src="https://img.shields.io/badge/Men%C3%BC-EC4899?style=flat-square" alt="Menü"></picture> | Das Rechtsklick-Menü war im kleinen Fenster abgeschnitten, jetzt lässt es sich durchblättern und jeder Eintrag ist erreichbar |

</details>

## 1.0.0

- Erste Version: Bilder, Videos, Musik, Dokumente und 3D-Modelle in einem Fenster, das in unter 0,1 Sekunden da ist
- Über 180 Formate: Bilder über die Windows-Codecs, JPEG doppelt so schnell mit zune-jpeg, RAW auch ohne Codec, Video und Musik über libmpv mit Hardware-Dekodierung und HDR
- PDF, Text und Quelltext, Schriften, Office über die Windows-Vorschau, Archive und Comics wie ein Ordner, DVD und Blu-ray
- 3D-Modelle (STL, OBJ, PLY, glTF) mit Direct3D drehen, verschieben und zoomen
- Übersicht aller Dateien als Kacheln nach Monat (G), gleiche Dateien finden (D)
- Für Fotos: vergleichen, zuschneiden, Drehung verlustfrei speichern, Lupe, Diashow, Live-Fotos, Aufnahmeort
- Für Video: Vorschaubild über der Suchleiste, Kapitel, Spuren, A–B-Schleife, Bild in Bild, Schlaf-Timer, Spulen beim Halten
- Schwebende Steuerleiste, Filmstreifen, Info-Leiste mit allen Details auf Wunsch
- Setup für das eigene Konto mit „Öffnen mit“ und Standard-Apps, oder portabel als ZIP
- Updates mit Gimbo-Signatur: automatisch beim Schließen, nur Hinweis oder aus
- Jede Funktion einzeln in den Einstellungen, Deutsch und Englisch
