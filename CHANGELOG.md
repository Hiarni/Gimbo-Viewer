<div align="center">

<img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1e9-1f1ea.svg" width="18" alt="DE"> <b>Deutsch</b> &nbsp;·&nbsp; <img src="https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/1f1ec-1f1e7.svg" width="18" alt="GB"> <a href="CHANGELOG.en.md">English</a>

<img src="docs/icon.png" width="72" alt="Gimbo Viewer">

# Änderungen

**Alle Neuerungen im Gimbo Viewer, die neueste Version zuerst.**

[README](README.md)

</div>

## 1.7.1

- Im Explorer steht als Typ das Dateiformat, etwa „JPG-Datei“ oder „MP4-Datei“, statt „Bild (Gimbo Viewer)“

## 1.7.0

- Aussortieren: V behält, X legt weg, am Ende geht alles auf einmal in den Papierkorb oder in einen Ordner
- Dateien umbenennen (F2), in Ordner verschieben oder kopieren (Strg+M) und Dateiaktionen rückgängig machen (Strg+Z)
- Größe ändern (Strg+R): ein Bild oder alle im Ordner, auf Wunsch mit höchster Dateigröße und ohne Aufnahmedaten und Ort
- Bilder und PDFs drucken (Strg+P)
- Ausschnitt speichern: das Stück zwischen A und B als Video oder Musik ohne Verlust oder als GIF
- Untertitel und Ton verschieben, Untertitel größer, kleiner oder höher, zweiter Untertitel zugleich
- Equalizer mit zehn Reglern und fertigen Einstellungen (E) und mitlaufende Liedtexte, ein Klick auf eine Zeile springt dorthin (Y)
- Medientasten, Kopfhörer und die Windows-Mediensteuerung bedienen den Viewer, mit Titel und Cover
- HDR-Fotos leuchten auf HDR-Bildschirmen in voller Helligkeit (JPEG mit Gain-Map, HDR-AVIF, HDR-HEIC, JPEG XR)
- Übersicht: Unterordner einbeziehen und nach Namen suchen (Strg+F)

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-4.svg" alt="4 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/L%C3%B6schen-EF4444?style=flat-square" alt="Löschen"></picture> | Ist der Papierkorb für ein Laufwerk abgeschaltet oder gibt es dort keinen, heißt es „endgültig löschen“ und es wird immer gefragt; bisher stand dort „In den Papierkorb“ |
| <picture><img src="https://img.shields.io/badge/Men%C3%BC-EC4899?style=flat-square" alt="Menü"></picture> | „Mit Standard-App öffnen“ wird im Rechtsklick-Menü nicht mehr abgeschnitten |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Beim Laden steht nicht mehr kurz „LIVE“ neben den Knöpfen |
| <picture><img src="https://img.shields.io/badge/Ton-E879F9?style=flat-square" alt="Ton"></picture> | Lautstärke über 100 %: nach dem Spulen bleibt es so laut wie eingestellt; bisher fiel es auf den Wert zurück, mit dem die Verstärkung begonnen hat |

</details>

## 1.6.2

- Das Fenster reagiert weiter auf Tasten und Maus, solange etwas lädt, etwa ein sehr großes PDF
- Übersicht: Entf und Menü treffen nur die Datei, um die es geht; sie bleibt an ihrer Stelle und füllt sich von oben nach unten
- PDF: bleibt auf seiner Seite, und Markieren nimmt den Text unter der Maus, auch in Spalten und bei schräg gescannten Seiten
- 3D: mehr STL-, OBJ-, PLY- und glTF-Dateien werden richtig gezeigt
- Dazu 61 Fehlerbehebungen aus einer gründlichen Prüfung des ganzen Programms

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-61.svg" alt="61 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Doppelte suchen: dieselbe Datei gilt nicht als Doppel ihrer selbst |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Entf löscht nur, was zu sehen und markiert ist, auch bei gleichen Dateien; danach ist die nächste Kachel gewählt |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Bleibt an ihrer Stelle, wenn Fenster, Info-Bereich oder Kacheln eine andere Größe bekommen |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Ein offenes Menü und die Löschen-Nachfrage gelten immer der Datei, für die sie geöffnet wurden; Entf zeigt eine Datei außer Sicht erst |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Inzwischen geänderte Dateien gelten nicht mehr als gleich, die letzte ihrer Art wird nicht als Doppel gelöscht |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Vorschaubilder füllen sich von oben nach unten, mit weniger Arbeit je Bild |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Überschrift und Größe gleicher Dateien überlappen in schmalen Fenstern nicht mehr |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Abgelegte Dateien bleiben eine eigene Liste in ihrer Reihenfolge |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Außerhalb gelöschte und umbenannte Dateien werden richtig gezeigt |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Mehrere Dateien auf einmal geöffnet werden eine Liste in einem Fenster |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Dateien mit ungültigen Zeichen im Namen (halbes Emoji) öffnen sich per Doppelklick |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Transparente Bilder kommen als JPEG und BMP auf weißen Grund, nicht mehr auf schwarzen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | RAW-Fotos stehen aufrecht, auch im Vorschaubild, und lassen sich kopieren und speichern |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Schreibgeschützte Bilder bleiben beim Speichern unverändert |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Drehung speichern liest die Ausrichtung wie die Ansicht, auch wenn sie nur im XMP steht |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Speichern unter: ein Name ohne Endung bekommt die des gewählten Formats |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Der Bildschirm bleibt während der Diashow an |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | SVG-Bilder mit Größenangaben auf mehreren Zeilen haben die richtige Größe |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Farbmanagement umschalten behält Zoom und Ausschnitt |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Beschädigte Bilder zeigen eine Meldung statt eines schwarzen Fensters |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein hineingezogener Untertitel sorgt beim nächsten Mal nicht mehr für gar keine Untertitel |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Videobild speichern geht auch bei YouTube-Links |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Bilder über der Suchleiste gehören immer zum gezeigten Video |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Mehrere Links auf der Befehlszeile: der erste wird abgespielt |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Untertitel lassen sich schon ablegen, während der Film noch lädt |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Die gewählte Tonspur bleibt auch bei Dateien wie film.mkv.part gemerkt |
| <picture><img src="https://img.shields.io/badge/Musik-E879F9?style=flat-square" alt="Musik"></picture> | Das Plattencover kommt nach einem Neustart des Grafiktreibers gleich wieder, nicht erst beim nächsten Lied |
| <picture><img src="https://img.shields.io/badge/Musik-E879F9?style=flat-square" alt="Musik"></picture> | Suchleiste bis ans Ende gezogen überspringt nicht mehr mehrere Lieder |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Bleibt auf seiner Seite, wenn sich Fenster oder Info-Bereich ändern |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Markieren nimmt den Text unter der Maus, auch in mehreren Spalten |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Die Markierung liegt auch bei schräg gescannten Seiten auf dem Text |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Beim Öffnen großer PDFs erscheint ein Ladezeichen statt „Seite 1 / 0“ |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | STL, OBJ und PLY auch mit Umlauten, Kommentaren und umbrochenen Zeilen; Maße als X × Y × Z |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Flächen mit Einbuchtung werden richtig gefüllt |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Mehr glTF-Dateien werden richtig gezeigt (ganzzahlige Punkte, Streifen, Fächer) |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Flächen mit einem Loch bleiben offen; ungewöhnlich gebaute glTF-Dateien halten das Programm nicht mehr auf |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Verknüpfungen in Archiven werden nicht verfolgt, bis zu 100 000 Dateien werden gezeigt |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Archive mit Millionen Einträgen füllen nicht mehr den Speicher |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Archive öffnen auf der ersten Seite, nicht im nächsten Archiv darin |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Verknüpfungen aus Archiven werden gleich nach dem Entpacken entfernt |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Bild in Bild lässt sich auch auf Bildern und Musik beenden, der Info-Bereich verdeckt es nicht |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Nach Vollbild und Bild in Bild steht ein angedocktes Fenster wieder an seinem Platz |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Klicks treffen auch nach einem Wechsel der Windows-Skalierung im Vollbild |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Eine Taskleiste, die sich ausblendet, ist auch bei maximiertem Fenster erreichbar |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Solange etwas lädt, reagiert das Fenster weiter auf Tasten und Maus |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Die Meldung „Kann nicht angezeigt werden“ passt auch in schmale Fenster |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Im Ordner zeigen und eine abgelegte Datei halten das Fenster nicht mehr an, wenn das NAS schläft |
| <picture><img src="https://img.shields.io/badge/Men%C3%BC-EC4899?style=flat-square" alt="Menü"></picture> | Rechtsklick bei offenem Menü gilt der Datei unter der Maus |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Farbmanagement und Live-Fotos umschalten behält die Drehung, die Höchstlautstärke hebt die Stummschaltung nicht auf |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Vorschauen, Archive, 3D und PDF ein- oder ausschalten wirkt sofort auf die gezeigte Datei |
| <picture><img src="https://img.shields.io/badge/Tasten-8B5CF6?style=flat-square" alt="Tasten"></picture> | Haben zwei Fenster dieselbe Taste zwei Aktionen gegeben, wird das beim nächsten Start bereinigt |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Was ein anderes Fenster aus dem Verlauf entfernt hat, bleibt entfernt |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Eine einmal falsch gestellte Uhr sperrt Verlauf und Update-Suche nicht mehr |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Ist der Verlauf kurz gesperrt, gehen keine Einträge verloren |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Der Verlauf wird beim Abspielen im Hintergrund gespeichert, ohne Ruckler auf langsamen Platten |
| <picture><img src="https://img.shields.io/badge/Info--Leiste-E5A00D?style=flat-square" alt="Info-Leiste"></picture> | Prüfsumme und Details stimmen auch, wenn sich die Datei inzwischen geändert hat |
| <picture><img src="https://img.shields.io/badge/Sicherheit-DC2626?style=flat-square" alt="Sicherheit"></picture> | Mit Standard-App öffnen startet keine Python-, Shell- und ähnlichen Skripte mehr |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Eine gescheiterte Suche oder ein abgebrochenes Laden wird beim nächsten Start wiederholt |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Fehlt etwas im geladenen Update, bleibt das alte Programm ganz |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Zwei Fenster, die zugleich schließen, stören sich beim Einsetzen des Updates nicht mehr |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Wird beim Entpacken geschlossen, verschiebt sich das Update nicht mehr um einen Tag |

</details>

## 1.6.1

- Neues Programmsymbol: ein Play-Zeichen mit Landschaft in Grafit statt des Auges, auch in der Startansicht und im Setup

## 1.6.0

- Größe der Oberfläche einstellbar: automatisch passend zum Bildschirm oder fest von 100 bis 175 %, in den Einstellungen auch mit Strg+Mausrad
- Größeres Einstellungsfenster, das auch in einem sehr kleinen Fenster ganz lesbar bleibt
- Richtige Farben: Fotos vom iPhone (Display P3), Adobe-RGB-Bilder, PNG mit 16 Bit, WebP, AVIF und HEIC mit eigenem Farbprofil werden umgerechnet, auch beim Kopieren und Speichern
- Netzlaufwerke: Dateien behalten ihren Laufwerksbuchstaben, Verlauf und Weitermachen gibt es nicht mehr doppelt
- Dazu 42 Fehlerbehebungen aus zwei Prüfrunden

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-42.svg" alt="42 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | SVG-Vorschaubilder zeigen bei Skalierung über 100 % das ganze Bild |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Vergleich: Der gekoppelte Zoom zeigt auch bei gedrehtem linken Bild dieselbe Stelle |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Gedrehte PNG und BMP behalten Download-Kennzeichen, Versteckt und Rechte; BMP lässt sich wieder verlustfrei drehen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Die Diashow wartet, solange Menü, Löschfrage, Zuschnitt oder Übersicht offen ist |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Drehen oder Spiegeln verwirft den gezogenen Zuschnitt, statt den falschen Ausschnitt zu speichern |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Vergleich: Das angeheftete Bild behält seine Drehung |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Vorschaubilder stehen auch beim ersten Anzeigen richtig herum |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Nach einem Vergleich füllt das Video wieder das ganze Fenster |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Startet der Betrachter mit einem nicht erreichbaren Video, nutzt er danach trotzdem die Grafikkarte |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Auf Prozessoren ohne AVX2 erscheint eine Meldung statt eines Absturzes |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Nach der Medientaste „Stopp“ geht die Wiedergabe an der alten Stelle weiter |
| <picture><img src="https://img.shields.io/badge/Musik-E879F9?style=flat-square" alt="Musik"></picture> | Plattencover belegen nicht mehr doppelt Grafikspeicher |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | „Text im Bild kopieren“ liest das Bild so gedreht und gespiegelt, wie es zu sehen ist |
| <picture><img src="https://img.shields.io/badge/Dokumente-14B8A6?style=flat-square" alt="Dokumente"></picture> | In Ordnern nur mit Dokumenten bleiben nach einer Änderung alle Arten in der Liste |
| <picture><img src="https://img.shields.io/badge/Dokumente-14B8A6?style=flat-square" alt="Dokumente"></picture> | „Beim Blättern auch Dokumente“ ausschalten wirkt sofort, auch wenn gerade ein Dokument offen ist |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Eine Datei aus einem Archiv öffnet sich in anderen Programmen schreibgeschützt, Änderungen gehen nicht mehr still verloren; als Hintergrundbild bekommt sie eine bleibende Kopie |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein Archiv lässt sich auch löschen, während es noch geöffnet wird; die erste Seite kommt etwas früher |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein lange pausierter Film aus einem Archiv bleibt im Zwischenspeicher |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Speichern aus einem Archiv im Archiv und von Videobildern daraus landet neben dem Archiv auf der Platte, nicht mehr im Zwischenspeicher |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Schnelles Blättern durch große 3D-Modelle liest nicht mehr alle gleichzeitig |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Modelle mit sehr vielen Flächen an einem Punkt öffnen sich in Sekunden statt Minuten |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Prüfsumme und Duplikatsuche hören beim Abbrechen, Weiterblättern und Auswerfen sofort auf |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Hintergrundbild und Namensvorschlag beim Speichern warten nicht mehr im Fenster auf ein langsames NAS |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Dateien auf einem Netzlaufwerk behalten ihren Laufwerksbuchstaben; Verlauf und Weitermachen gibt es nicht mehr doppelt |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Blättern geht auch, wenn der Netzwerkpfad anders groß geschrieben geöffnet wurde |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Die Übersicht schließt sich, wenn etwas anderes geöffnet wird; Entf trifft keine nicht sichtbare Datei mehr |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Nach dem Löschen der laufenden Datei in der Übersicht spielt das nächste Video nicht mehr unsichtbar mit Ton |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Angesehene Bilder verdrängen die gemerkten Stellen von Filmen nicht mehr |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Film-Abbilder (.iso) setzen wieder an der gemerkten Stelle fort |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Ein nicht erreichbarer Netzordner im PATH friert das Fenster nach dem Start nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Größe „Auto“ folgt Win+Umschalt+Pfeil auch nach dem Verschieben mit der Maus |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Startseite und Wiedergabe-Menüs zeigen die eigene Tastenbelegung |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Meldungen zu „Vergleich“ und „Bild in Bild“ nennen die eigene Taste |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | In zwei Fenstern abgeschaltete Tasten bleiben alle abgeschaltet |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | In einem schmalen Fenster überdecken die Auswahlknöpfe der Einstellungen die Beschriftung nicht mehr |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | In kleinen Fenstern sind Tastenfrage, „Eigene Größe“ und Update-Bereich vollständig lesbar |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Die Änderungsliste läuft flüssig, Texte früherer Versionen überlappen nicht mehr |
| <picture><img src="https://img.shields.io/badge/Farben-F43F5E?style=flat-square" alt="Farben"></picture> | Fotos mit eigenem Farbprofil (iPhone: Display P3, Kameras: Adobe RGB) zeigen die richtigen Farben, der Profilname ist lesbar |
| <picture><img src="https://img.shields.io/badge/Farben-F43F5E?style=flat-square" alt="Farben"></picture> | „Bild kopieren“ und Speichern als BMP geben dieselben Farben wie die Anzeige |
| <picture><img src="https://img.shields.io/badge/Farben-F43F5E?style=flat-square" alt="Farben"></picture> | Auch PNG mit 16 Bit oder Farbpalette, WebP, AVIF und HEIC mit eigenem Farbprofil zeigen die richtigen Farben |
| <picture><img src="https://img.shields.io/badge/Farben-F43F5E?style=flat-square" alt="Farben"></picture> | „Speichern unter“ gibt Graustufen- und CMYK-Bilder so aus, wie sie zu sehen sind |
| <picture><img src="https://img.shields.io/badge/Farben-F43F5E?style=flat-square" alt="Farben"></picture> | „Speichern unter“ gibt die Farben auch bei abgeschalteten Farbprofilen so aus, wie sie zu sehen sind |

</details>

## 1.5.0

- Ordner, PDFs, Verknüpfungen, ISO-Abbilder und Dateien auf dem NAS öffnen im Hintergrund: das Fenster bleibt bedienbar, auch wenn ein Netzlaufwerk erst aufwachen muss
- Drehen und Speichern ohne Verlust: Farbprofil, EXIF, Download-Kennzeichen, Attribute und Rechte bleiben erhalten, Dateien werden erst ersetzt, wenn die neue sicher auf der Platte liegt
- Gezoomte PDFs und lange Textzeilen lassen sich seitlich verschieben (Umschalt+Mausrad, Touchpad, Kippen des Mausrads); sehr lange Zeilen erscheinen in lesbaren Stücken
- Mehrere Fenster vertragen sich: Einstellungen und Verlauf werden zusammengeführt statt überschrieben
- Sicherer: Bibliotheken nur aus System32, „Mit Standard-App öffnen“ startet keine Skripte, präparierte Archive, 3D-Modelle und Texte können weder das Programm beenden noch das Laufwerk füllen
- Startet auch auf einem Windows ohne Visual-C++-Paket, Updates tauschen nur noch die eigenen Dateien aus
- Passt in jedes Fenster: Leisten, Menüs, Einstellungen und Startseite bleiben auch klein ganz erreichbar
- Dazu 191 Fehlerbehebungen aus mehreren Prüfrunden

<details>
<summary><picture><img align="absmiddle" src="https://cdn.jsdelivr.net/gh/Hiarni/Gimbo-Viewer@main/docs/badges/fix-de-191.svg" alt="191 Fehlerbehebungen – Liste anzeigen"></picture></summary>

<br>

| Bereich | Was jetzt besser ist |
|:--|:--|
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Drehung speichern“ schreibt nur noch Bilder neu, bei denen nichts verloren geht; mehrseitige TIFFs, 16 Bit, CMYK und Farbprofile bleiben unangetastet |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | JPEGs mit abgeschnittenen EXIF-Daten werden beim Drehen nicht mehr beschädigt |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Bild kopieren“ übernimmt Ausrichtung und Drehung, Hochkant-Fotos landen nicht mehr quer |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Eine SVG mit typografischen Anführungszeichen beendet das Programm nicht mehr |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Nach schnellem Blättern bleibt kein Bild mehr leer |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Blättern durch Handyfotos auf dem NAS stockt nicht mehr (Live-Foto-Prüfung im Hintergrund) |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Bei 125 % oder 150 % Bildschirmskalierung zeigt 1:1 wieder 100 % und scharfe Pixel |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Drehung speichern“ behält bei PNGs Texte, EXIF und XMP und dreht von Windows geschriebene PNGs wieder ohne Verlust |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Panoramen und Scans über 16384 Pixel werden beim Hineinzoomen schärfer |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Ist das angeheftete Vergleichsbild nicht mehr lesbar, endet der Vergleich mit einer Meldung |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Der Text eines schon verlassenen Bildes landet nicht mehr in der Zwischenablage |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Gedreht und gespiegelt gespeichert, kopiert oder unter neuem Namen gespeichert steht ein Bild so wie auf dem Bildschirm statt auf dem Kopf (auch Fotos mit EXIF-Ausrichtung 5 und 7) |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Gedrehte Bilder, „Speichern unter“ und Einstellungen liegen auf der Platte, bevor sie das Original ersetzen; ein Stromausfall direkt danach hinterlässt kein leeres Foto |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Wird das Fenster geschlossen, während eine Drehung noch gespeichert wird, wartet das Programm darauf, statt eine halbe Datei liegen zu lassen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Eine ältere Volldekodierung ersetzt nach dem Speichern einer Drehung nicht mehr das neu geladene, gedrehte Bild |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Speichern unter“, Bild und Standbild kopieren sowie Schriften öffnen frieren das Fenster nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Die Zwischenablage meldet „Nicht kopiert“, wenn sie belegt ist, und behält dann ihren Inhalt |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Scheitert das Nachladen in voller Größe, bleibt das gezeigte Bild stehen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Speichern unter“ speichert das Bild so, wie es beim Öffnen des Dialogs zu sehen war, auch in der Diaschau |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Gedrehte PNG, BMP und TIFF speichern, kopieren und zeigen in Sekundenbruchteilen statt Minuten |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Wird aus einem Bild ein Video, endet der Zuschneide-Modus und Esc und Enter wirken wieder |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Speichern unter“ und Kopieren warten, bis eine Drehung gespeichert ist; das Bild wird nicht mehr doppelt gedreht |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Hochkant aufgenommene Handyfotos brauchen in voller Größe nur noch halb so viel Speicher und sind schneller da |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | JPEG-Fotos mit eigenem Farbprofil werden erst verkleinert und dann umgerechnet, doppelt so schnell |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | RAW-Dateien ohne Codec: die Suche nach dem eingebetteten Vorschaubild endet auch bei präparierten Dateien schnell, und Canon-CR2 zeigen die Vorschau statt nichts |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Panoramen knapp über der Größengrenze der Grafikkarte werden scharf gezeigt statt bei jedem Zoomen neu geladen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Speichern unter“ behält das Farbprofil, und JPEG nach JPEG auch Aufnahmedatum, Ort und Kameradaten |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Eine Datei, die gerade gespeichert wird, lässt sich nicht gleichzeitig drehen oder überschreiben (eine Fassung ging verloren) |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Bilder aus Ordnern mit nur einer Datei sammeln sich nicht mehr im Arbeitsspeicher an |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Zu wenig Grafikspeicher zeigt eine Meldung statt eines endlosen Ladekreises; ein zu großes Bild wird nicht bei jedem Zoomschritt neu gelesen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Alle Details“ lässt den Speicher beim Blättern nicht mehr wachsen |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | „Speichern unter“ über die gezeigte Datei zeigt danach das neue Bild |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | Gespeicherte Drehungen behalten Download-Kennzeichen, Attribute und Rechte der Datei |
| <picture><img src="https://img.shields.io/badge/Bilder-22C55E?style=flat-square" alt="Bilder"></picture> | SVG: kein „Bild kopieren“ und „Drehung speichern“ mehr, die nichts tun; Strg+S sagt warum |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein Fehler der vorigen Datei stoppt die nächste nicht mehr |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Nach schnellem Weiterschalten wird „kann nicht abgespielt werden“ wieder zuverlässig gemeldet |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Die Suchleisten-Vorschau gibt ein Video frei, sobald es verlassen wird; USB-Sticks lassen sich wieder sicher entfernen |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Wer weiterblättert, während der Player noch lädt, hört das verlassene Video nicht mehr |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Die Suchleisten-Vorschau gibt das Video immer frei; Löschen und USB-Auswerfen scheitern nicht mehr an ihr |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Standbild kopieren hält das Fenster nicht mehr an; „Gespeichert“ erscheint erst, wenn die Datei da ist |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Die Suchleisten-Vorschau zeigt bei Live-Fotos Bilder aus dem Video |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Drehung und Tempo eines Videos gelten nicht mehr für das nächste |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Playlists: ein nicht abspielbarer Eintrag beendet die Liste nicht mehr, und beim erneuten Öffnen beginnt jeder Eintrag am Anfang |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Die Vorschau über der Suchleiste gibt ein Video von einem langsamen Laufwerk wieder frei (Auswerfen und Löschen gelingen) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Videos und Musik von einem schlafenden NAS frieren das Fenster beim Öffnen nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein Klick aufs Video, dem schnell die Übersicht oder ein Menü folgt, startet das Video nicht mehr dahinter |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Bei Wiedergabelisten zeigt die Vorschau über der Suchleiste keine Bilder des ersten Eintrags mehr |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Beim Öffnen eines Videos wird kein Titelbild mehr aus dem Explorer geholt (las auf einem NAS die ganze Datei mit) |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Das minütliche Merken der Filmstelle wartet nicht mehr auf ein anderes Fenster, das gerade speichert |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Ein Link schließt Dokument-Vorschau und Live-Foto; ein Stream läuft danach nicht mehr ohne Steuerleiste in Schleife |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | Lautstärke 0 bleibt beim nächsten Start 0 |
| <picture><img src="https://img.shields.io/badge/Video-3B82F6?style=flat-square" alt="Video"></picture> | In einer sehr schmalen Videoleiste weicht der Stummschalter, statt die Zeit zu überdecken |
| <picture><img src="https://img.shields.io/badge/Musik-E879F9?style=flat-square" alt="Musik"></picture> | Lieder mit Umlaut oder Vollbreit-Ziffern im Datum beenden das Programm nicht mehr |
| <picture><img src="https://img.shields.io/badge/Musik-E879F9?style=flat-square" alt="Musik"></picture> | Das Cover lädt im Hintergrund, der Titelwechsel stockt nicht mehr; Lieder zeigen in der Übersicht das Cover ihres Ordners |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Tief verschachteltes JSON friert das Fenster nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Sehr lange Zeilen (minifiziertes JavaScript, CSS, HTML) sind ganz lesbar und bremsen nicht mehr |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Kurze Windows-1252-Texte mit Umlaut am Ende werden richtig angezeigt |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Eine präparierte JSON-Datei aus lauter Klammern wird nicht mehr auf Gigabytes aufgebläht |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Dateien mit Zeilenenden nur aus CR (alte Mac-Dateien, CSV aus Excel für Mac) zeigen ihre Zeilen statt einer einzigen Zeile |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Mit Zeilenumbruch blättern Leertaste und Bild ab genau eine Bildschirmseite weiter, und sehr lange Zeilen lassen sich stückweise ganz lesen |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Am Ende eines Textes bleibt die letzte Zeile sichtbar statt einer leeren Fläche |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | TypeScript-Dateien (.ts) und go.mod öffnen als Text statt als Video oder Musik |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Während ein Dokument lädt, blättern die Tasten weiter; ein neuer Text beginnt oben |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Tabulatoren bleiben beim Kopieren erhalten und stehen in der Anzeige auf festen Spalten |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Das Lesen eines Textes, der nicht mehr gezeigt wird, hört auf |
| <picture><img src="https://img.shields.io/badge/Texte-06B6D4?style=flat-square" alt="Texte"></picture> | Eine UTF-8-Datei mit wenigen fremden Bytes wird nicht mehr zu Zeichensalat |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | PDFs öffnen ohne Wartezeit: die erste Seite ist sofort da, auch bei Dokumenten mit Hunderten Seiten |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Sehr hohe PDF-Seiten erscheinen, statt weiß zu bleiben und ständig neu gerendert zu werden |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Verkleinerte Foliensätze werden nicht mehr endlos neu gerechnet |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Ein gezoomtes PDF und Text ohne Zeilenumbruch lassen sich seitlich verschieben (Umschalt+Mausrad, Touchpad, gekipptes Mausrad) |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | Stark vergrößerte PDF-Seiten belegen zusammen höchstens 512 MB Grafikspeicher statt mehrerer GB |
| <picture><img src="https://img.shields.io/badge/PDF-10B981?style=flat-square" alt="PDF"></picture> | „Ganzen Text kopieren“ sagt, wie viele Seiten schon erkannt sind |
| <picture><img src="https://img.shields.io/badge/Dokumente-14B8A6?style=flat-square" alt="Dokumente"></picture> | Dateien in der Windows-Vorschau (Word, PDF) lassen sich in den Papierkorb legen |
| <picture><img src="https://img.shields.io/badge/Dokumente-14B8A6?style=flat-square" alt="Dokumente"></picture> | Die Windows-Vorschau läuft im eigenen Prozess; ihr Absturz reißt den Betrachter nicht mehr mit |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Beschädigte Archive halten die Größengrenze beim Entpacken ein |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein gepacktes Tar, das zu vielen GB aufgeht, füllt das Laufwerk nicht mehr |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Im Archiv melden Drehen und Löschen, dass es dort nicht geht; „Speichern unter“ schlägt den Ordner des Archivs vor |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Eine ZIP- oder CBZ-Datei, die sich als Tar ausgibt, kann das Laufwerk nicht mehr füllen; jedes Archiv wird vor dem Entpacken aufgelistet |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Wird dasselbe Archiv während des Entpackens noch einmal geöffnet, fehlen keine Seiten und es kommt keine Fehlermeldung |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Wer durch einen Ordner voller Comics blättert, füllt Laufwerk C: nicht mehr: angefangenes Entpacken endet beim Weiterblättern und mit dem Programm, alle Archive zusammen bleiben unter 8 GB |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Wird aus einem Comic heraus ein Ordner ohne Inhalt geöffnet, bleiben die Seiten geschützt (Löschen und Drehen trafen sonst die Kopie im Zwischenspeicher) |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein abgeschnittenes oder beschädigtes Archiv zeigt seine lesbaren Seiten mit dem Hinweis „unvollständig“ und wird beim nächsten Öffnen neu entpackt |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein präpariertes Archiv kann Laufwerk C: nicht mehr füllen: beim Entpacken bleiben immer 2 GB frei, und Besitzernamen mit Leerzeichen täuschen die Größe nicht mehr |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Bricht das NAS beim Entpacken ab, gilt das Archiv nicht mehr als vollständig und wird beim nächsten Öffnen neu entpackt |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Archive mit über 100 000 Dateien werden abgelehnt, und große Archive halten das Fenster nach dem Entpacken nicht mehr an |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Das Auflisten großer Archive endet beim Weiterblättern und beim Schließen |
| <picture><img src="https://img.shields.io/badge/Archive-D97706?style=flat-square" alt="Archive"></picture> | Ein beim Schließen abgebrochenes Entpacken wird beim nächsten Start weggeräumt |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | 3D-Modelle (glTF) laden Zusatzdateien nur noch aus ihrem eigenen Ordner, nie aus anderen Ordnern oder von Netzwerkfreigaben |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Kaputte PLY- und glTF-Dateien bringen das Programm nicht mehr zum Hängen oder Absturz |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Ein präpariertes glTF belegt nicht mehr Gigabytes Speicher |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Ein glTF, das dieselbe Datei vielfach nennt, kann das Programm nicht mehr mit Speicherbedarf beenden |
| <picture><img src="https://img.shields.io/badge/3D-0EA5E9?style=flat-square" alt="3D"></picture> | Ein glTF mit einer Indexzahl, die kein Vielfaches von 3 ist, beendet das Programm nicht mehr |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ändert sich der Ordner, bleibt die gewählte Sortierung |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ein geöffneter Ordner wird im Hintergrund gelesen, das Fenster bleibt bedienbar; bei langsamen Laufwerken steht „Ordner wird gelesen …“ da |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ins Fenster gezogene Dateien bleiben die Wiedergabeliste, gezogene Ordner werden im Hintergrund gelesen |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Wird die gezeigte Datei außerhalb umbenannt oder gelöscht, folgt die Liste weiter dem Ordner |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Während eine große Datei hineinkopiert wird, liest die Überwachung den Ordner selten statt dreimal pro Sekunde neu |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Eine neu angekommene Datei gilt nicht mehr als neuer Name der außen gelöschten, gezeigten Datei |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ein in einem anderen Programm gespeichertes Bild wird neu gelesen, samt Kachel |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ein Ordner, der noch gelesen wird, wird nicht mehr durch Diaschau, nächstes Lied, ein fertiges Archiv oder die Ordnerüberwachung abgebrochen |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Wird der Stick abgezogen oder fällt die Netzfreigabe weg, hört die Ordnerüberwachung auf, statt einen Prozessorkern auszulasten |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Bricht das Auflisten ab (Netzlaufwerk setzt aus), verschwindet der Rest des Ordners nicht mehr aus Filmstreifen und Übersicht |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Die Suche nach gleichen Dateien in Ordnern mit vielen gleich großen Dateien braucht nur noch einen Bruchteil des Speichers |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ein Klick auf eine NAS-Datei auf der Startseite friert das Fenster nicht mehr ein, solange das NAS aufwacht |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | USB-Sticks und SD-Karten lassen sich sicher entfernen, während eine Datei davon gezeigt wird |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | „Sicher entfernen“ eines USB-Sticks wird nicht mehr von einer gerade eintreffenden Ordnerliste blockiert |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Ordner und Archive mit ½, ² oder ³ in Dateinamen beenden das Programm beim Sortieren nicht mehr |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Große SVG-Dateien (über 2 MB) halten den Filmstreifen nicht mehr auf |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Umlaute und Akzente stehen beim Sortieren bei ihrem Buchstaben (Übersee vor Zoo), Zeichen wie _ vor Zahlen |
| <picture><img src="https://img.shields.io/badge/Ordner-84CC16?style=flat-square" alt="Ordner"></picture> | Dateien in sehr tief verschachtelten Ordnern (Pfad über 260 Zeichen) öffnen sich |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Eine Datei vom NAS geht nicht mehr verloren, wenn währenddessen ein Lied endet oder die Diashow weiterschaltet |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Start mit Video oder Ordner vom NAS und Einfügen eines NAS-Pfads zeigen das Fenster sofort; „Wird geöffnet …“ bleibt stehen, bis das NAS antwortet |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Eine NAS-Datei unterwegs geht nicht verloren, wenn das gezeigte Bild gerade neu geladen wird |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Ein Bild auf einem schlafenden NAS hält beim Start das Fenster nicht mehr auf |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | ISO-Abbilder werden im Hintergrund geprüft; ein unlesbares Abbild wird nicht mehr als Archiv entpackt |
| <picture><img src="https://img.shields.io/badge/NAS-0891B2?style=flat-square" alt="NAS"></picture> | Eine Verknüpfung auf ein NAS-Ziel friert das Fenster nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | In großen Ordnern bekommen alle sichtbaren Kacheln ihr Vorschaubild |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Scrollen in großen Ordnern mit Gruppen nach Monat ruckelt nicht mehr |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Eine andere Kachel zu löschen lässt die aktuelle Datei und ein laufendes Video in Ruhe |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Die Übersicht bleibt sichtbar, während ein Video dahinter läuft, und ein Klick in eine Lücke setzt es nicht fort |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Minimieren setzt die Scrollposition der Übersicht nicht mehr zurück |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Die gewählte Kachel bleibt bei derselben Datei, wenn die Liste umsortiert wird oder eine Datei dazukommt |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Das Kontextmenü der Übersicht gilt der Kachel unter der Maus, nicht der Datei dahinter |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Ein Doppelklick auf eine Kachel öffnet sie nur; der zweite Klick trifft nicht mehr Filmstreifen, Pfeil oder Löschen |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Eine abgebrochene Suche nach gleichen Dateien hört auf zu lesen, und ihr Ergebnis gilt nicht mehr für eine neue Suche |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Drücken zwischen Kacheln verschiebt die Übersicht; das Mausrad über der Info-Leiste scrollt diese |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Tasten wie Drehen, Spiegeln, Kopieren, Speichern oder Diaschau wirken nicht mehr auf die verdeckte Datei hinter der Übersicht |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | Entf in der Übersicht fragt nicht mehr, wenn die Datei gar nicht gelöscht werden darf |
| <picture><img src="https://img.shields.io/badge/%C3%9Cbersicht-A855F7?style=flat-square" alt="Übersicht"></picture> | ↑/↓ und Bild ↑/↓ bleiben bei Monatsgruppen in derselben Spalte |
| <picture><img src="https://img.shields.io/badge/Startseite-F97316?style=flat-square" alt="Startseite"></picture> | Einträge auf einem nicht erreichbaren NAS halten die Vorschaubilder nicht mehr auf |
| <picture><img src="https://img.shields.io/badge/Startseite-F97316?style=flat-square" alt="Startseite"></picture> | NAS-Vorschaubilder der Startseite hängen nach Ruhezustand oder Netzwechsel nicht mehr |
| <picture><img src="https://img.shields.io/badge/Startseite-F97316?style=flat-square" alt="Startseite"></picture> | In niedrigen Fenstern zeigt die Startseite nur ganze Reihen, keine abgeschnittenen Kacheln unter der Tastenzeile |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Mit zwei Fenstern bleibt ein geleerter Verlauf leer, und Einträge des anderen Fensters gehen nicht verloren |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Ein Fenster, das zweimal speichert, behält die Verlaufseinträge eines zweiten Fensters |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Zuletzt geöffnete Dateien und die Stelle im Film werden laufend gesichert, nicht erst beim Schließen |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Filme und Lieder aus einem Archiv landen nicht mehr mit ihrer Zwischenspeicher-Kopie im Verlauf |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Ein entfernter Verlaufseintrag kommt zurück, wenn ein anderes Fenster die Datei später abspielt; gelöschter Verlauf bleibt gelöscht, auch wenn das Schreiben scheitert |
| <picture><img src="https://img.shields.io/badge/Verlauf-78716C?style=flat-square" alt="Verlauf"></picture> | Zu Ende gespielte kurze Clips verdrängen keine Filme mehr aus dem Verlauf |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Mehrere Fenster überschreiben sich Einstellungen und Verlauf nicht mehr gegenseitig |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Zwei Verknüpfungen, die aufeinander zeigen, bringen das Programm nicht mehr zum Absturz |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Nach einem Wechsel des Grafikgeräts flackert das Fenster bei PDFs und im Vergleich nicht mehr |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Die Startseite hängt nicht mehr, wenn ein Netzlaufwerk schläft |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Ein Doppelklick auf Kachel, Verlaufskarte oder Bestätigungsknopf schaltet nicht mehr zusätzlich Vollbild |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | „Alle Details“ bleibt nach schnellem Weiterblättern nicht mehr bei „wird gelesen …“ stehen |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Texte, SVG-Bilder, Dateiangaben und „Drehung speichern“ arbeiten im Hintergrund; ein schlafendes Netzlaufwerk friert das Fenster nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Ein Doppelklick auf einen Menüeintrag schaltet nicht mehr zusätzlich Vollbild |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Scheitert der Neuaufbau der Grafik nach einem Treiberwechsel, versucht das Fenster es weiter, statt leer zu bleiben |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Wird im Bild-in-Bild geschlossen, startet das Fenster in Größe und Lage von vorher |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Nach einem Grafiktreiber-Update kehrt das Fenster auf die Grafikkarte zurück |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Bild in Bild hat die eingestellte Größe (klein 320 × 200) und ragt nicht mehr über den Bildschirmrand |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Der Öffnen-Dialog zeigt bei „Alle Medien“, Bilder, Videos und Musik alle unterstützten Dateitypen (rund 45 fehlten) |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Beim Markieren von Text bis an den rechten Rand fährt die Info-Leiste nicht mehr ein |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Die Info-Leiste am Rand bleibt offen, während man ihre Bildlaufleiste zieht |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Ein gespeichertes Fenster, das größer ist als der jetzige Bildschirm, öffnet sich ganz darauf; das Vollbild folgt einer geänderten Auflösung |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | Umschalt+I passt das Video an die breitere Info-Leiste an und behält den Zoom eines Bildes |
| <picture><img src="https://img.shields.io/badge/Fenster-F59E0B?style=flat-square" alt="Fenster"></picture> | In schmalen Fenstern bleibt die Bildleiste im Fenster und die Videoleiste überlappt nicht mehr |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Geht die Maus beim Ziehen verloren (Alt+Tab), endet das Ziehen, statt bei jeder Bewegung weiterzuspulen |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Touchpads und feine Mausräder blättern je volle Rastung eine Datei weiter |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Die Seitentasten der Maus blättern nicht mehr hinter Übersicht, Einstellungen oder Menü |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Solange das Kontextmenü offen ist, wirken Tasten nicht dahinter (Leertaste startete ein verdecktes Video, → blätterte weiter) |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Eine abgeschaltete oder umbelegte Aktion läuft auch mit Umschalt oder Strg nicht mehr (Umschalt+Entf löscht nicht mehr) |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Strg+Umschalt+C kopiert auch in Text- und PDF-Ansicht den Pfad |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Umschalt/Strg+← → blättern außerhalb eines Videos nicht mehr weiter |
| <picture><img src="https://img.shields.io/badge/Bedienung-8B5CF6?style=flat-square" alt="Bedienung"></picture> | Fn- und Medientasten ohne eigenen Code lassen sich nicht mehr belegen und dann verlieren |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Halb weggescrollte Zeilen nehmen keine Klicks mehr an, die dem Schließen-Knopf oder der Suche galten |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Sprache, Diashow-Tempo und „Dokumente mitblättern“ wirken sofort |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Eine neu aufgenommene Taste landet nicht mehr zusätzlich in der Suche |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | F10 lässt sich frei belegen; Vollbild füllt nach einem Wechsel des Bildschirms mit anderer Skalierung wieder alles |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Der Ein/Aus-Schalter einer Taste reagiert auf dem Schalter selbst |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Eine begonnene Tastenaufnahme endet beim Reiterwechsel oder in der Suche |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Der Hinweis auf eine schon vergebene Taste verschwindet, wenn danach ein anderer Schalter geklickt wird |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | Zwei Fenster, die gleichzeitig schließen, überschreiben sich Einstellungen und Verlauf nicht mehr; ein an voller Platte gescheitertes Speichern wird nachgeholt |
| <picture><img src="https://img.shields.io/badge/Einstellungen-64748B?style=flat-square" alt="Einstellungen"></picture> | In niedrigen Fenstern bleiben alle Reiter der Einstellungen sichtbar |
| <picture><img src="https://img.shields.io/badge/L%C3%B6schen-EF4444?style=flat-square" alt="Löschen"></picture> | Gedrückt gehaltenes Entf löscht nur noch eine Datei statt eine nach der anderen |
| <picture><img src="https://img.shields.io/badge/L%C3%B6schen-EF4444?style=flat-square" alt="Löschen"></picture> | Auf USB-Stick, Speicherkarte oder Netzlaufwerk (ohne Papierkorb) fragt Windows vor dem endgültigen Löschen |
| <picture><img src="https://img.shields.io/badge/L%C3%B6schen-EF4444?style=flat-square" alt="Löschen"></picture> | Ein Doppelklick auf den Papierkorb löscht nur eine Datei und bestätigt keine Rückfrage mit |
| <picture><img src="https://img.shields.io/badge/L%C3%B6schen-EF4444?style=flat-square" alt="Löschen"></picture> | Eine Datei, deren Drehung gerade gespeichert wird, taucht nach dem Löschen nicht wieder auf |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Der Viewer startet auch auf einem Windows ohne Visual-C++-Paket |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Systembibliotheken werden nur aus System32 geladen, eine neben der portablen EXE abgelegte DLL läuft nicht mehr mit |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Das Update tauscht nur GimboViewer.exe und libmpv-2.dll und räumt nur deren Reste weg, fremde Dateien im Ordner bleiben unberührt |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Neue Dateien werden erst daneben kopiert und dann nur umbenannt; beim Abmelden von Windows wird nicht ausgetauscht, und eine schon neuere Version wird nicht zurückgesetzt |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Eine portable Kopie ändert nicht mehr die Versionsnummer der installierten unter „Apps“ |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Auch libmpv und alles, was es nachlädt, holt Windows-Bibliotheken nur noch aus System32 |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | „Installieren“ in einem lange offenen Fenster setzt keine neuere Version zurück |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Das Update-Fenster zeigt englischen Nutzern die Neuigkeiten auf Englisch |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Die neuen Programmdateien liegen sicher auf der Platte, bevor sie die alten ersetzen; ein Stromausfall danach hinterlässt kein kaputtes Programm |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Wer beim Lesen eines Comics aktualisiert, landet nach dem Neustart wieder im Comic |
| <picture><img src="https://img.shields.io/badge/Updates-2563EB?style=flat-square" alt="Updates"></picture> | Die automatische Prüfung beim Start überschreibt einen gerade laufenden Download nicht mehr |
| <picture><img src="https://img.shields.io/badge/Setup-6366F1?style=flat-square" alt="Setup"></picture> | Die Deinstallation entfernt nur die eigenen Update-Reste, nicht fremde *.old-Dateien |
| <picture><img src="https://img.shields.io/badge/Sicherheit-DC2626?style=flat-square" alt="Sicherheit"></picture> | yt-dlp wird mit vollem Pfad gestartet, eine untergeschobene yt-dlp.exe im Download-Ordner läuft nicht mehr |
| <picture><img src="https://img.shields.io/badge/Sicherheit-DC2626?style=flat-square" alt="Sicherheit"></picture> | „Mit Standard-App öffnen“ startet keine Skripte mehr (.bat, .js, .vbs, .reg …), sie öffnen zum Bearbeiten |

</details>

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
