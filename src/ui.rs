//! Everything drawn on top: title row, the floating control island, the picture bar and film
//! strip, the info panel, the song view, the start page, menus, settings and the delete prompt.
//! Drawing records the clickable rectangles; the mouse handlers look them up.

use std::path::PathBuf;

use windows::Win32::Graphics::Direct2D::{
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_CUBIC, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetDoubleClickTime, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::*;
use crate::gfx::{self, Align, Color, Font, Gfx, Rect, hex, hexa, rect};
use crate::media::Kind;
use crate::mpv;
use crate::settings::{Settings, UI_SIZES};
use crate::util::{self, tx};
use crate::win;

// ---------------------------------------------------------------- palette (dezent, wie Gimbo Bench)

pub const BG: [Color; 3] = [hex(0x0B0C10), hex(0x000000), hex(0x1C1E24)];
pub const GLASS: Color = hexa(0x14161C, 0.84);
pub const GLASS2: Color = hexa(0x1C1F28, 0.92);
pub const STROKE: Color = hexa(0xFFFFFF, 0.09);
pub const T1: Color = hex(0xECEEF3);
pub const T2: Color = hex(0xA3ABBB);
pub const T3: Color = hex(0x6E7686);
pub const LIGHT: Color = hex(0xE4E8F0);
pub const DARK_TEXT: Color = hex(0x111520);
/// progress, switches, active marks: a quiet grey like Gimbo Bench; the app itself shows no colour of its own
pub const ACCENT: Color = hex(0x8E99B0);
/// the two colours of the app icon (graphite)
pub const LOGO_HI: Color = hex(0x5C6478);
pub const LOGO_LO: Color = hex(0x262A36);
/// The play triangle of the icon, cut by a mountain line: sky and mountains, in parts of the tile around its middle.
const LOGO_SKY: [(f32, f32); 23] = [
    (-0.2442, -0.2690), (-0.2425, -0.2819), (-0.2375, -0.2939), (-0.2295, -0.3042), (-0.2191, -0.3120), (-0.2070, -0.3169),
    (-0.1941, -0.3185), (-0.1812, -0.3166), (-0.1692, -0.3114), (0.2791, -0.0424), (0.2890, -0.0346), (0.2967, -0.0244),
    (0.3015, -0.0126), (0.3031, 0.0000), (0.3015, 0.0126), (0.2967, 0.0244), (0.2890, 0.0346), (0.2791, 0.0424),
    (0.1731, 0.1060), (0.0657, 0.0121), (-0.0132, 0.0844), (-0.0971, 0.0069), (-0.2442, 0.1080),
];
const LOGO_HILLS: [(f32, f32); 14] = [
    (-0.2442, 0.1577), (-0.1009, 0.0591), (-0.0132, 0.1400), (0.0663, 0.0671), (0.1362, 0.1282), (-0.1692, 0.3114),
    (-0.1812, 0.3166), (-0.1941, 0.3185), (-0.2070, 0.3169), (-0.2191, 0.3120), (-0.2295, 0.3042), (-0.2375, 0.2939),
    (-0.2425, 0.2819), (-0.2442, 0.2690),
];

/// The app icon drawn live: tile in the icon gradient, a play triangle with a landscape in it.
pub fn draw_logo(g: &Gfx, r: Rect) {
    let k = gfx::rw(&r);
    g.fill_round_dgrad(r, k * 0.24, LOGO_HI, LOGO_LO);
    g.stroke_round(r, k * 0.24, hexa(0xFFFFFF, 0.42), 1.0);
    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
    let at = |pts: &[(f32, f32)]| pts.iter().map(|&(x, y)| (cx + x * k, cy + y * k)).collect::<Vec<_>>();
    g.poly(&at(&LOGO_SKY), hex(0xFFFFFF));
    g.poly(&at(&LOGO_HILLS), hex(0xFFFFFF));
    // the sun is a hole: the gradient's colour at that place
    g.circle(cx - k * 0.112, cy - k * 0.106, k * 0.050, hex(0x474D5E));
}
pub const RED: Color = hex(0xE5484D);
pub const CLOSE_RED: Color = hex(0xC42B1C);
pub const HOVER: Color = hexa(0xFFFFFF, 0.08);
/// volume above 100 %
pub const AMP: Color = hex(0xF0B45A);
/// marked text
pub const SELECT: Color = hexa(0x4A7BD0, 0.42);
pub const CARD: Color = hex(0x1A1D24);

pub const TOP_H: f32 = 40.0;
pub const ISLAND_H: f32 = 74.0;
/// the line over the tiles of the overview
const HEAD_H: f32 = 42.0;
/// the tab column of the settings with symbols only
const NAV_SMALL: f32 = 56.0;
pub const STRIP_H: f32 = 76.0;
/// space between PDF pages
pub const PDF_GAP: f32 = 14.0;
/// No picture on the graphics card may be taller than 16384 pixels (a little room for rounding).
const PDF_MAX_SIDE: f32 = 16000.0;

/// The width a PDF page renders in: a page far taller than wide renders narrower.
/// What the rendered PDF pages kept for scrolling may take of graphics memory together.
const PDF_CACHE_BYTES: u64 = 512 << 20;

fn page_width(want: u32, w: f32, h: f32) -> u32 {
    want.min(((PDF_MAX_SIDE * w / h.max(1.0)) as u32).max(16))
}

type Reg = Vec<(Rect, Hit)>;

// ---------------------------------------------------------------- settings table

pub enum SKind {
    Toggle(fn(&Settings) -> bool, fn(&mut Settings, bool)),
    Choice(&'static [(&'static str, &'static str)], fn(&Settings) -> usize, fn(&mut Settings, usize)),
    /// a button: its text and what it does (0 window size, 1 keys and mouse back as delivered)
    Button(&'static str, &'static str, u8),
    /// an action's keys (index in keys::CMDS): caps to click and record, + for a second, a switch
    Keys(usize),
    /// own window size: width × height and "use the current size"
    Size,
}

type L = (&'static str, &'static str);

pub struct SRow {
    pub tab: usize,
    pub group: L,
    pub label: L,
    pub desc: L,
    /// key or shortcut, shown as a small cap beside the name
    pub key: L,
    /// indented under the row above, usable only while this says so
    pub sub: Option<fn(&Settings) -> bool>,
    pub kind: SKind,
}

/// Tabs of the settings: name and Segoe Fluent glyph. Rows name theirs by index; the last two
/// (update, about) are drawn apart.
pub const TABS: [(L, char); 8] = [
    (("Allgemein", "General"), '\u{E80F}'),
    (("Bilder", "Pictures"), '\u{EB9F}'),
    (("Werkzeuge", "Tools"), '\u{E8FD}'),
    (("Video & Musik", "Video & music"), '\u{E8B2}'),
    (("Dokumente & 3D", "Documents & 3D"), '\u{E8A5}'),
    (("Tasten & Maus", "Keys & mouse"), '\u{E765}'),
    (("Update", "Update"), '\u{E895}'),
    (("Über", "About"), '\u{E946}'),
];
pub const TAB_KEYS: usize = 5;
pub const TAB_UPDATE: usize = 6;

const NOKEY: L = ("", "");

fn row(tab: usize, group: L, label: L, desc: L, key: L, kind: SKind) -> SRow {
    SRow { tab, group, label, desc, key, sub: None, kind }
}

pub fn rows() -> Vec<SRow> {
    use SKind::*;
    let ui = ("Oberfläche", "Interface");
    let win = ("Fenster", "Window");
    let show = ("Anzeige", "Display");
    let browse = ("Blättern", "Browsing");
    let grid = ("Übersicht", "Overview");
    let slide = ("Diashow", "Slideshow");
    let tools = ("Lupe und Vergleich", "Magnifier and compare");
    let play = ("Wiedergabe", "Playback");
    let pip = ("Bild in Bild", "Picture in picture");
    let sleep = ("Schlaf-Timer", "Sleep timer");
    let docs = ("Dokumente", "Documents");
    let text = ("Text", "Text");
    let model = ("3D-Modelle", "3D models");
    let mut v = vec![
        // ---- general
        row(0, ui, ("Sprache", "Language"), ("Sprache der Oberfläche", "Language of the interface"), NOKEY,
            Choice(&[("System", "System"), ("Deutsch", "Deutsch"), ("English", "English")], |s| s.lang as usize, |s, v| s.lang = v as u8)),
        row(0, ui, ("Größe der Oberfläche", "Interface size"), ("Schrift, Knöpfe und Leisten; hier auch mit Strg + Mausrad", "Text, buttons and bars; here also with Ctrl + wheel"), NOKEY,
            Choice(
                &[("Auto", "Auto"), ("100 %", "100 %"), ("115 %", "115 %"), ("130 %", "130 %"), ("150 %", "150 %"), ("175 %", "175 %")],
                |s| UI_SIZES.iter().position(|p| *p == s.ui_size).unwrap_or(0),
                |s, v| s.ui_size = UI_SIZES[v],
            )),
        row(0, ui, ("Hintergrund", "Background"), ("Fläche hinter Bildern und Videos", "Surface behind pictures and videos"), NOKEY,
            Choice(&[("Dunkel", "Dark"), ("Schwarz", "Black"), ("Grau", "Grey")], |s| s.background as usize, |s, v| s.background = v as u8)),
        row(0, ui, ("Steuerung ausblenden nach", "Hide controls after"), ("Ohne Mausbewegung verschwinden Leisten und Mauszeiger", "Without mouse movement, bars and pointer disappear"), NOKEY,
            Choice(
                &[("1 s", "1 s"), ("1,5 s", "1.5 s"), ("3 s", "3 s"), ("5 s", "5 s")],
                |s| [1.0, 1.5, 3.0, 5.0].iter().position(|v| (*v - s.hide_after).abs() < 0.01).unwrap_or(1),
                |s, v| s.hide_after = [1.0, 1.5, 3.0, 5.0][v],
            )),
        row(0, ui, ("Dateien im selben Fenster öffnen", "Open files in the same window"), ("Ein Doppelklick im Explorer nutzt das offene Fenster, das ist schneller", "A double click in Explorer reuses the open window, which is faster"), NOKEY,
            Toggle(|s| s.single_instance, |s, v| s.single_instance = v)),
        row(0, win, ("Größe beim Start", "Size at start"), ("„An Medium“ wird höchstens 90 % des Bildschirms groß", "“Fit to media” takes at most 90 % of the screen"), NOKEY,
            Choice(&[("Wie zuletzt", "As last time"), ("An Medium", "Fit to media"), ("Eigene Größe", "Own size")], |s| s.start_size as usize, |s, v| s.start_size = v as u8)),
        SRow {
            sub: Some(|s| s.start_size == 2),
            ..row(0, win, ("Eigene Größe", "Own size"), ("Mittig auf dem Bildschirm mit der Maus; Breite × Höhe", "Centred on the screen with the mouse; width × height"), NOKEY, Size)
        },
        row(0, win, ("Immer im Vordergrund", "Always on top"), ("Das Fenster bleibt über allen anderen", "The window stays above all others"), NOKEY,
            Toggle(|s| s.on_top, |s, v| s.on_top = v)),
        row(0, win, ("Fenstergröße zurücksetzen", "Reset window size"), ("Startgröße, mittig auf diesem Bildschirm", "Start size, centred on this screen"), NOKEY,
            Button("Zurücksetzen", "Reset", 0)),
        row(0, ("Verlauf", "History"), ("Zuletzt geöffnet merken", "Remember recently opened"), ("Startseite und Weitermachen an der alten Stelle; aus: es wird nichts mehr gespeichert", "Start page and resuming where you left off; off: nothing more is stored"), NOKEY,
            Toggle(|s| s.history, |s, v| s.history = v)),
        row(0, ("Verlauf", "History"), ("Verlauf löschen", "Clear history"), ("Alle zuletzt geöffneten Dateien und gemerkten Stellen; einzelne mit dem × auf der Startseite", "Every recently opened file and remembered position; single ones with the × on the start page"), NOKEY,
            Button("Löschen", "Clear", 2)),
        // ---- pictures
        row(1, show, ("Filmstreifen", "Film strip"), ("Nachbarbilder unten im Fenster", "Neighbouring pictures at the bottom"), ("T", "T"),
            Toggle(|s| s.filmstrip, |s, v| s.filmstrip = v)),
        row(1, show, ("Info-Leiste", "Info panel"), ("Rechts; „Am Rand“ zeigt sie, solange die Maus am rechten Rand ist", "On the right; “At the edge” shows it while the mouse is at the right edge"), ("I", "I"),
            Choice(
                &[("Aus", "Off"), ("An", "On"), ("Am Rand", "At the edge")],
                |s| if s.info_panel { 1 } else if s.info_edge { 2 } else { 0 },
                |s, v| {
                    s.info_panel = v == 1;
                    s.info_edge = v == 2;
                },
            )),
        row(1, show, ("Info-Leiste: alle Details", "Info panel: all details"), ("Alle Foto-, Medien- und Dateiangaben, Spuren, Tags und Kapitel; ein Klick auf einen Wert kopiert ihn", "All photo, media and file data, tracks, tags and chapters; a click on a value copies it"), ("Umschalt+I", "Shift+I"),
            Toggle(|s| s.info_all, |s, v| s.info_all = v)),
        row(1, show, ("Kleine Bilder vergrößern", "Enlarge small pictures"), ("Sonst erscheinen sie in Originalgröße", "Otherwise they show at their original size"), NOKEY,
            Toggle(|s| s.upscale_small, |s, v| s.upscale_small = v)),
        row(1, show, ("Schachbrett hinter Transparenz", "Checkerboard behind transparency"), ("Zeigt durchsichtige Stellen von PNG, WebP und Co.", "Shows see-through parts of PNG, WebP and the like"), NOKEY,
            Toggle(|s| s.checkerboard, |s, v| s.checkerboard = v)),
        row(1, show, ("Farbmanagement", "Colour management"), ("Fotos mit eigenem Farbprofil (Display P3, Adobe RGB) richtig zeigen", "Show photos with their own profile (Display P3, Adobe RGB) correctly"), NOKEY,
            Toggle(|s| s.color_manage, |s, v| s.color_manage = v)),
        row(1, show, ("HDR-Fotos in voller Helligkeit", "HDR photos in full brightness"), ("Auf HDR-Bildschirmen, wenn HDR in Windows an ist", "On HDR screens, when HDR is on in Windows"), NOKEY,
            Toggle(|s| s.hdr_photos, |s, v| s.hdr_photos = v)),
        row(1, show, ("Weicher Zoom", "Smooth zoom"), ("Zoomen und Einpassen gleiten statt zu springen", "Zooming and fitting glide instead of jumping"), NOKEY,
            Toggle(|s| s.smooth, |s, v| s.smooth = v)),
        row(1, browse, ("Reihenfolge", "Order"), ("Wie die Dateien eines Ordners aufeinander folgen", "How the files of a folder follow each other"), NOKEY,
            Choice(
                &[("Name", "Name"), ("Datum", "Date"), ("Größe", "Size")],
                |s| s.sort as usize,
                |s, v| s.sort = [crate::media::Sort::Name, crate::media::Sort::Date, crate::media::Sort::Size][v],
            )),
        row(1, browse, ("Am Ende von vorn beginnen", "Start over at the end"), ("Nach der letzten Datei kommt die erste", "After the last file comes the first"), NOKEY,
            Toggle(|s| s.wrap_around, |s, v| s.wrap_around = v)),
        row(1, browse, ("Ordner beobachten", "Watch the folder"), ("Neue, geänderte und gelöschte Dateien erscheinen sofort", "New, changed and deleted files show up at once"), NOKEY,
            Toggle(|s| s.watch_folder, |s, v| s.watch_folder = v)),
        row(1, browse, ("Vor dem Löschen fragen", "Ask before deleting"), ("Wo der Papierkorb fehlt oder in Windows aus ist, wird immer gefragt", "Where there is no recycle bin or Windows has it off, it always asks"), ("Entf", "Del"),
            Toggle(|s| s.confirm_delete, |s, v| s.confirm_delete = v)),
        row(1, browse, ("Unterordner einbeziehen", "Include subfolders"), ("Beim Blättern und in der Übersicht", "For browsing and in the overview"), NOKEY,
            Toggle(|s| s.subfolders, |s, v| s.subfolders = v)),
        row(1, browse, ("Beim Aussortieren weiterblättern", "Go on while sorting out"), ("Nach V (behalten) oder X (weg) kommt gleich die nächste Datei", "After V (keep) or X (reject) the next file comes at once"), ("V X", "V X"),
            Toggle(|s| s.cull_next, |s, v| s.cull_next = v)),
        // ---- tools
        row(2, grid, ("Kachelgröße", "Tile size"), ("Alle Dateien des Ordners als Kacheln; auch mit Strg + Mausrad", "All files of the folder as tiles; also with Ctrl + wheel"), ("G", "G"),
            Choice(&[("S", "S"), ("M", "M"), ("L", "L"), ("XL", "XL")], |s| s.grid_size as usize, |s, v| s.grid_size = v as u8)),
        row(2, grid, ("Nach Monat ordnen", "Group by month"), ("Neueste zuerst, mit einer Überschrift je Monat; D sucht gleiche Dateien", "Newest first, with a heading per month; D finds equal files"), NOKEY,
            Toggle(|s| s.grid_group, |s, v| s.grid_group = v)),
        row(2, slide, ("Takt", "Pace"), ("Sekunden je Bild; Esc beendet", "Seconds per picture; Esc ends"), ("F5", "F5"),
            Choice(
                &[("2 s", "2 s"), ("3 s", "3 s"), ("5 s", "5 s"), ("10 s", "10 s")],
                |s| [2.0, 3.0, 5.0, 10.0].iter().position(|v| (*v - s.slide_secs).abs() < 0.01).unwrap_or(1),
                |s, v| s.slide_secs = [2.0, 3.0, 5.0, 10.0][v],
            )),
        row(2, slide, ("Im Vollbild", "In full screen"), ("Danach kommt das Fenster zurück wie vorher", "Afterwards the window returns as it was"), NOKEY,
            Toggle(|s| s.slide_full, |s, v| s.slide_full = v)),
        row(2, tools, ("Lupe", "Magnifier"), ("Vergrößert unter der Maus und zeigt Farbe und Position des Pixels", "Magnifies under the mouse and shows the pixel's colour and position"), ("Alt", "Alt"),
            Toggle(|s| s.loupe, |s, v| s.loupe = v)),
        row(2, tools, ("Vergleichen: Zoom koppeln", "Compare: link the zoom"), ("Das zweite Bild zoomt und verschiebt sich mit", "The second picture zooms and moves along"), ("K", "K"),
            Toggle(|s| s.compare_sync, |s, v| s.compare_sync = v)),
        row(2, tools, ("Karte für Aufnahmeorte", "Map for photo places"), ("Wo der Ort aus den Fotodaten geöffnet wird (Info-Leiste)", "Where the place from the photo data opens (info panel)"), NOKEY,
            Choice(&[("OpenStreetMap", "OpenStreetMap"), ("Google Maps", "Google Maps"), ("Bing", "Bing")], |s| s.map_service as usize, |s, v| s.map_service = v as u8)),
        // ---- video and music
        row(3, play, ("Hardware-Dekodierung", "Hardware decoding"), ("Die Grafikkarte entlastet den Prozessor (empfohlen)", "The graphics card relieves the processor (recommended)"), NOKEY,
            Toggle(|s| s.hwdec, |s, v| s.hwdec = v)),
        row(3, play, ("Höchste Lautstärke", "Highest volume"), ("Über 100 % verstärkt der Player den Ton wie VLC; ein Begrenzer hält die Spitzen sauber, damit nichts klirrt", "Above 100 % the player amplifies the sound like VLC; a limiter keeps the peaks clean so nothing distorts"), NOKEY,
            Choice(&[("100 %", "100 %"), ("125 %", "125 %"), ("150 %", "150 %"), ("200 %", "200 %")], |s| [100, 125, 150, 200].iter().position(|m| *m == s.vol_max).unwrap_or(2), |s, v| s.vol_max = [100, 125, 150, 200][v.min(3)])),
        row(3, play, ("Dort weitermachen, wo ich war", "Resume where I left off"), ("Videos ab einer Minute merken sich die Stelle", "Videos of a minute or more remember the spot"), NOKEY,
            Toggle(|s| s.resume, |s, v| s.resume = v)),
        row(3, play, ("Nächsten Titel abspielen", "Play the next song"), ("Musik läuft im Ordner weiter", "Music continues through the folder"), NOKEY,
            Toggle(|s| s.next_audio, |s, v| s.next_audio = v)),
        row(3, play, ("Nächstes Video abspielen", "Play the next video"), ("Nach dem Ende startet das folgende Video im Ordner", "After the end, the following video of the folder starts"), NOKEY,
            Toggle(|s| s.next_video, |s, v| s.next_video = v)),
        row(3, play, ("Lautstärke angleichen", "Even out loudness"), ("Leise Stellen lauter, laute leiser, etwa für Filme am Abend", "Quiet passages louder, loud ones softer, e.g. for films at night"), NOKEY,
            Toggle(|s| s.normalize, |s, v| s.normalize = v)),
        row(3, play, ("Beim Halten schneller spulen", "Seek faster while held"), ("Gehalten: erst 5, dann 15, dann 60 Sekunden je Schritt", "Held: 5, then 15, then 60 seconds a step"), ("← →", "← →"),
            Toggle(|s| s.seek_accel, |s, v| s.seek_accel = v)),
        row(3, play, ("Windows-Mediensteuerung", "Windows media controls"), ("Medientasten, Kopfhörer und Sperrbildschirm steuern mit", "Media keys, headphones and the lock screen control it too"), NOKEY,
            Toggle(|s| s.media_keys, |s, v| s.media_keys = v)),
        row(3, show, ("Liedtexte zeigen", "Show lyrics"), ("Aus .lrc-Dateien und Tags, neben dem Cover", "From .lrc files and tags, beside the cover"), ("Y", "Y"),
            Toggle(|s| s.lyrics, |s, v| s.lyrics = v)),
        row(3, show, ("Vorschaubild über der Suchleiste", "Picture above the seek bar"), ("Zeigt beim Überfahren das Bild an dieser Stelle", "Shows the picture at that spot when hovering"), NOKEY,
            Toggle(|s| s.seek_preview, |s, v| s.seek_preview = v)),
        row(3, show, ("Untertitelgröße", "Subtitle size"), ("Gilt für alle Videos; feiner und mit Position im Untertitel-Menü", "For all videos; finer steps and the position are in the subtitle menu"), NOKEY,
            Choice(&[("80 %", "80 %"), ("100 %", "100 %"), ("125 %", "125 %"), ("150 %", "150 %")], |s| [80, 100, 125, 150].iter().position(|v| *v == s.sub_scale).unwrap_or(usize::MAX), |s, v| s.sub_scale = [80, 100, 125, 150][v])),
        row(3, show, ("Ton- und Untertitelspur merken", "Remember audio and subtitle track"), ("Jedes Video startet mit der zuletzt gewählten Spur", "Each video starts with the track chosen last"), ("A S", "A S"),
            Toggle(|s| s.remember_tracks, |s, v| s.remember_tracks = v)),
        row(3, show, ("Taskleiste", "Taskbar"), ("Fortschritt am Symbol, Zurück, Pause und Weiter in der Vorschau", "Progress on the button, back, pause and next in its preview"), NOKEY,
            Toggle(|s| s.taskbar, |s, v| s.taskbar = v)),
        row(3, show, ("Videobilder speichern in", "Save video frames to"), ("Speichert das aktuelle Bild als PNG", "Saves the current frame as PNG"), ("Strg+S", "Ctrl+S"),
            Choice(&[("Bilder", "Pictures"), ("Desktop", "Desktop"), ("Beim Video", "Next to video")], |s| s.frame_dir as usize, |s, v| s.frame_dir = v as u8)),
        row(3, pip, ("Ecke", "Corner"), ("Wohin das kleine Fenster geht", "Where the small window goes"), ("Strg+P", "Ctrl+P"),
            Choice(
                &[("Unten rechts", "Bottom right"), ("Unten links", "Bottom left"), ("Oben rechts", "Top right"), ("Oben links", "Top left")],
                |s| s.pip_corner as usize,
                |s, v| s.pip_corner = v as u8,
            )),
        row(3, pip, ("Größe", "Size"), ("Breite des kleinen Fensters", "Width of the small window"), NOKEY,
            Choice(&[("Klein", "Small"), ("Mittel", "Medium"), ("Groß", "Large")], |s| s.pip_size as usize, |s, v| s.pip_size = v as u8)),
        row(3, sleep, ("Zeiten", "Times"), ("Durch diese Zeiten schaltet die Taste der Reihe nach", "The key steps through these times"), ("Z", "Z"),
            Choice(&[("15–90 min", "15–90 min"), ("10–45 min", "10–45 min"), ("30–120 min", "30–120 min")], |s| s.sleep_steps as usize, |s, v| s.sleep_steps = v as u8)),
        row(3, sleep, ("Danach", "Then"), ("Anhalten oder Gimbo Viewer ganz schließen", "Pause or close Gimbo Viewer entirely"), NOKEY,
            Choice(&[("Anhalten", "Pause"), ("Schließen", "Close")], |s| s.sleep_quit as usize, |s, v| s.sleep_quit = v == 1)),
        // ---- documents and 3D
        row(4, docs, ("Beim Blättern auch Dokumente", "Browse documents too"), ("Texte, PDFs und Schriften des Ordners kommen in die Reihe der Bilder und Videos", "Texts, PDFs and fonts of the folder join the pictures and videos"), NOKEY,
            Toggle(|s| s.browse_docs, |s, v| s.browse_docs = v)),
        row(4, docs, ("PDF selbst darstellen", "Show PDF directly"), ("Mit der PDF-Engine von Windows, schnell und ohne weiteres Programm", "With Windows' PDF engine, fast and without another program"), NOKEY,
            Toggle(|s| s.pdf_own, |s, v| s.pdf_own = v)),
        SRow {
            sub: Some(|s| s.pdf_own),
            ..row(4, docs, ("Text in PDFs erkennen", "Read text in PDFs"), ("Mit der Texterkennung von Windows im Hintergrund: danach Text markieren und kopieren, auch in Scans", "With Windows' text recognition in the background: then mark and copy text, scans too"), NOKEY,
                Toggle(|s| s.pdf_ocr, |s, v| s.pdf_ocr = v))
        },
        row(4, docs, ("Windows-Vorschau nutzen", "Use Windows previews"), ("PDF, Office, XPS und weitere Dateien mit den Vorschauen von Windows", "PDF, Office, XPS and more through the previews Windows has"), NOKEY,
            Toggle(|s| s.preview_handlers, |s, v| s.preview_handlers = v)),
        row(4, docs, ("Archive und Comics öffnen", "Open archives and comics"), ("ZIP, 7z, RAR, CBZ, CBR und EPUB wie einen Ordner durchblättern", "Browse ZIP, 7z, RAR, CBZ, CBR and EPUB like a folder"), NOKEY,
            Toggle(|s| s.archives, |s, v| s.archives = v)),
        row(4, docs, ("Live-Fotos abspielen", "Play live photos"), ("Fotos mit kurzem Video (iPhone, Pixel, Galaxy) bekommen einen Abspielknopf", "Photos with a short video (iPhone, Pixel, Galaxy) get a play button"), ("L", "L"),
            Toggle(|s| s.live_photos, |s, v| s.live_photos = v)),
        row(4, text, ("Zeilen umbrechen", "Wrap lines"), ("Lange Zeilen laufen in die nächste", "Long lines continue on the next"), ("W", "W"),
            Toggle(|s| s.text_wrap, |s, v| s.text_wrap = v)),
        row(4, text, ("Schriftgröße", "Font size"), ("Auch mit Strg + Mausrad oder Plus und Minus", "Also with Ctrl + wheel or plus and minus"), NOKEY,
            Choice(&[("12", "12"), ("14", "14"), ("16", "16"), ("18", "18")], |s| s.text_size as usize, |s, v| s.text_size = v as u8)),
        row(4, model, ("3D-Modelle anzeigen", "Show 3D models"), ("STL, OBJ, PLY und glTF: Ziehen dreht, Umschalt+Ziehen verschiebt, Mausrad zoomt, 0 setzt zurück", "STL, OBJ, PLY and glTF: drag turns, Shift+drag moves, the wheel zooms, 0 resets"), NOKEY,
            Toggle(|s| s.models, |s, v| s.models = v)),
        SRow {
            sub: Some(|s| s.models),
            ..row(4, model, ("Langsam drehen", "Turn slowly"), ("Das Modell dreht sich von selbst, Leertaste hält es an", "The model turns by itself, Space stops it"), NOKEY,
                Toggle(|s| s.model_spin, |s, v| s.model_spin = v))
        },
    ];
    key_rows(&mut v);
    v
}

/// Rows of a tab, or the rows that match a search (name, text, key and group, any case).
/// The mouse and every action with its keys: the tab "Keys & mouse".
fn key_rows(out: &mut Vec<SRow>) {
    use SKind::*;
    let mouse = ("Maus", "Mouse");
    let t = TAB_KEYS;
    out.push(row(t, mouse, ("Mausrad bei Bildern", "Wheel on pictures"), ("Mit Strg jeweils das andere", "With Ctrl, the other one"), NOKEY,
        Choice(&[("Zoomen", "Zoom"), ("Blättern", "Browse")], |s| s.wheel_navigates as usize, |s, v| s.wheel_navigates = v == 1)));
    out.push(row(t, mouse, ("Mausrad bei Video und Musik", "Wheel on video and music"), ("Spulen: 5 s je Raste", "Seek: 5 s a notch"), NOKEY,
        Choice(&[("Lautstärke", "Volume"), ("Spulen", "Seek")], |s| s.wheel_video as usize, |s, v| s.wheel_video = v as u8)));
    out.push(row(t, mouse, ("Klick aufs Video", "Click on a video"), ("Ohne Doppelklick reagiert er sofort", "Without double click it acts at once"), NOKEY,
        Choice(&[("Pause", "Pause"), ("Nichts", "Nothing")], |s| s.click_video as usize, |s, v| s.click_video = v as u8)));
    out.push(row(t, mouse, ("Doppelklick", "Double click"), ("Einpassen · 1:1 gilt für Bilder, sonst Vollbild; in Text markiert er ein Wort", "Fit · 1:1 is for pictures, else full screen; in text it selects a word"), NOKEY,
        Choice(&[("Vollbild", "Full screen"), ("Einpassen · 1:1", "Fit · 1:1"), ("Nichts", "Nothing")], |s| s.dbl_click as usize, |s, v| s.dbl_click = v as u8)));
    out.push(row(t, mouse, ("Mittlere Maustaste", "Middle button"), NOKEY, NOKEY,
        Choice(&[("Vollbild", "Full screen"), ("Schließen", "Close"), ("Nichts", "Nothing")], |s| s.middle_click as usize, |s, v| s.middle_click = v as u8)));
    out.push(row(t, mouse, ("Seitentasten", "Side buttons"), ("Die Daumentasten der Maus", "The thumb buttons of the mouse"), NOKEY,
        Choice(&[("Blättern", "Browse"), ("Nichts", "Nothing")], |s| s.side_buttons as usize, |s, v| s.side_buttons = v as u8)));
    for (i, c) in crate::keys::CMDS.iter().enumerate() {
        out.push(row(t, crate::keys::GROUPS[c.group], c.name, NOKEY, NOKEY, Keys(i)));
    }
    out.push(row(t, ("Zurücksetzen", "Reset"), ("Tasten und Maus wie ausgeliefert", "Keys and mouse as delivered"), ("Alle Belegungen und Schalter dieses Reiters", "Every key and switch of this tab"), NOKEY,
        Button("Zurücksetzen", "Reset", 1)));
}

/// Height of a row: rows under another are lower, key rows lower still.
fn next_ui_size(now: u32, dir: i32) -> Option<u32> {
    let sizes = UI_SIZES.iter().copied().filter(|p| *p > 0);
    match dir {
        1 => sizes.filter(|p| *p > now).min(),
        -1 => sizes.filter(|p| *p < now).max(),
        _ => None,
    }
}

pub fn row_h(r: &SRow) -> f32 {
    if matches!(r.kind, SKind::Keys(_)) {
        44.0
    } else if r.sub.is_some() {
        48.0
    } else {
        54.0
    }
}

pub fn visible_rows(rows: &[SRow], tab: usize, query: &str, s: &Settings) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..rows.len()).filter(|&i| rows[i].tab == tab).collect();
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    (0..rows.len())
        .filter(|&i| {
            let r = &rows[i];
            let mut hay = [r.label, r.desc, r.group, r.key, TABS[r.tab].0].iter().flat_map(|(de, en)| [*de, *en]).collect::<Vec<_>>().join(" ");
            if let SKind::Keys(ci) = r.kind {
                hay.push(' ');
                hay.push_str(&crate::keys::line(s, ci));
            }
            let hay = hay.to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

fn pick(p: (&'static str, &'static str)) -> &'static str {
    tx(p.0, p.1)
}

fn icon_button(g: &Gfx, reg: &mut Reg, r: Rect, glyph: char, hit: Hit, hover: Hit, on: bool, enabled: bool) {
    if enabled {
        if hover == hit {
            g.fill_round(r, 7.0, HOVER);
        }
        if on {
            g.fill_round(r, 7.0, hexa(0xFFFFFF, 0.13));
        }
        reg.push((r, hit));
    }
    let c = if !enabled { T3 } else if on { T1 } else { T1.with_a(0.9) };
    g.icon(glyph, Font::Icon, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, c);
}

fn spinner(g: &Gfx, cx: f32, cy: f32, r: f32, t: f64) {
    let n = 10;
    let head = (t * 12.0) as i64;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let age = (head - i as i64).rem_euclid(n as i64) as f32;
        let alpha = (1.0 - age / n as f32).powf(1.6) * 0.95 + 0.08;
        g.circle(cx + a.cos() * r, cy + a.sin() * r, 2.3, T1.with_a(alpha));
    }
}

fn toggle(g: &Gfx, x: f32, cy: f32, on: bool, enabled: bool) {
    let r = rect(x, cy - 10.0, 40.0, 20.0);
    let a = if enabled { 1.0 } else { 0.4 };
    if on {
        g.fill_round(r, 10.0, ACCENT.with_a(a));
        g.circle(r.right - 10.0, cy, 6.0, DARK_TEXT.with_a(a));
    } else {
        g.stroke_round(r, 10.0, T2.with_a(0.8 * a), 1.2);
        g.circle(r.left + 10.0, cy, 5.0, T2.with_a(a));
    }
}

/// Local date and time of unix seconds ("21.12.2026 14:32").
fn fmt_unix(secs: u64) -> String {
    crate::decode::fmt_filetime(secs * 10_000_000 + 116_444_736_000_000_000)
}

pub fn interp(mag: f32) -> D2D1_INTERPOLATION_MODE {
    if mag >= 4.0 {
        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR
    } else if mag > 1.02 {
        D2D1_INTERPOLATION_MODE_CUBIC
    } else if mag > 0.98 {
        D2D1_INTERPOLATION_MODE_LINEAR
    } else {
        D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC
    }
}

/// Source rectangle that crops a w×h bitmap to the aspect of `dest` (cover).
fn cover_src(w: u32, h: u32, dest: &Rect) -> Rect {
    let (w, h) = (w as f32, h as f32);
    let da = gfx::rw(dest) / gfx::rh(dest);
    if w / h > da {
        let nw = h * da;
        rect((w - nw) / 2.0, 0.0, nw, h)
    } else {
        let nh = w / da;
        rect(0.0, (h - nh) / 2.0, w, nh)
    }
}

impl App {
    pub fn bg(&self) -> Color {
        BG[self.s.background.min(2) as usize]
    }

    pub fn strip_visible(&self) -> bool {
        self.s.filmstrip
            && self.list.len() > 1
            && (matches!(self.mode, Mode::Picture | Mode::Svg | Mode::Doc) || (self.mode == Mode::Player && self.play.still) || self.mode == Mode::Failed)
    }

    // ============================================================ frame

    pub fn paint(&mut self) {
        self.frame_done();
        let now = util::now();
        let more = self.tick(now);
        // minimised, the window has no size: a layout for it would scroll the overview to the
        // top; restoring paints again
        if unsafe { IsIconic(self.hwnd) }.as_bool() {
            return;
        }
        let Some(mut g) = self.gfx.take() else { return };
        // zoom label, 1:1 and pixel snapping below ask for the scale while `gfx` is out
        self.last_scale = g.scale;
        self.thumb_used.get_mut().clear();
        self.ui.cut.clear();
        self.sync_preview();
        let video = (self.mode == Mode::Player && self.video_shown) || (self.mode == Mode::Doc && self.preview_shown);
        let busy = self.mode == Mode::Player && (!self.play.loaded || self.play.buffering);
        // the overview covers the video: it stays, also while the video plays on behind it
        let needed = !video
            || self.grid.is_some()
            || self.ui.fade > 0.0
            || self.ui.osd_fade > 0.0
            || self.ui.menu.is_some()
            || self.ui.settings
            || self.ui.asking()
            || self.info_open()
            || busy;
        g.show_overlay(needed);
        let mut reg: Reg = Vec::new();
        let mut anim = more;
        if needed {
            anim |= self.render_model(&g, now);
            let below = self.draw_hdr(&mut g);
            g.begin(if video || below { hexa(0, 0.0) } else { self.bg() });
            let (w, h) = g.size();
            if self.grid.is_some() {
                // the overview covers the picture or video; its controls stay
                g.fill(rect(0.0, 0.0, w, h), self.bg());
                anim |= self.draw_grid(&mut g, &mut reg, w, h, now);
                self.draw_top(&mut g, &mut reg, w);
            } else {
                anim |= self.draw_content(&mut g, &mut reg, now);
                self.draw_compare(&mut g);
                self.draw_crop(&mut g);
                self.draw_loupe(&mut g);
                // controls fade together
                g.alpha = self.ui.fade;
                if self.ui.fade > 0.0 {
                    self.draw_chrome(&mut g, &mut reg, w, h, now);
                } else {
                    self.caption_only(&mut reg, w);
                }
            }
            g.alpha = 1.0;
            if self.info_open() {
                self.draw_info(&mut g, &mut reg, w, h);
                // the bar's buttons (window buttons too) stay above the panel, fading with the rest
                if self.ui.fade > 0.0 {
                    g.alpha = self.ui.fade;
                    g.push_clip(rect(self.info_left(), 0.0, w, TOP_H));
                    self.draw_top(&mut g, &mut reg, w);
                    g.pop_clip();
                    g.alpha = 1.0;
                }
            }
            if self.ui.osd_fade > 0.0 {
                self.draw_osd(&mut g);
            }
            if self.ui.menu.is_some() {
                self.draw_menu(&mut g, &mut reg, w, h);
            }
            if self.ui.settings {
                self.draw_settings(&mut g, &mut reg, w, h);
                // minimise, maximise and close stay usable above the dimmed window
                self.draw_top(&mut g, &mut reg, w);
            }
            if self.ui.sheet.is_some() {
                self.draw_sheet(&mut g, &mut reg, w, h);
                self.draw_top(&mut g, &mut reg, w);
            }
            if self.ui.confirm.is_some() {
                self.draw_confirm(&mut g, &mut reg, w, h);
            }
            self.draw_tip(&mut g, w, h, now);
            g.end();
            if !self.first_paint_logged {
                self.first_paint_logged = true;
                util::trace("erstes Bild gezeichnet");
            }
        } else {
            let (w, _) = g.size();
            self.caption_only(&mut reg, w);
        }
        let lost = g.lost;
        self.gfx = Some(g);
        self.ui.regions = reg;
        if !self.shown && !lost && self.ready_to_show() {
            // the first thing seen is the finished picture, never an empty frame
            self.shown = true;
            self.shown_at = util::now();
            win::uncloak(self.hwnd);
            util::trace("sichtbar");
            self.auto_update_check();
        }
        if lost {
            self.rebuild_gfx();
        }
        if anim {
            self.next_frame();
        }
    }

    /// Picture decoded (or something else to show), at the latest after 400 ms.
    fn ready_to_show(&self) -> bool {
        if util::since_start_ms() > 400.0 {
            return true;
        }
        match self.mode {
            Mode::Picture => self.cur_pic().is_some_and(|p| p.bmp.is_some()),
            // (a video or song: the window comes at once and shows that it loads)
            Mode::Player => true,
            _ => true,
        }
    }

    fn rebuild_gfx(&mut self) {
        util::trace("Grafikgerät verloren, neu aufbauen");
        let (pw, ph) = Gfx::client_px(self.hwnd);
        let scale = win::dpi_scale(self.hwnd);
        self.gfx = None;
        self.gfx = Gfx::new(self.hwnd, pw, ph, scale).ok();
        if self.gfx.is_none() {
            // (a driver being updated, a graphics card waking up): tried again in a second,
            // or the window would stay empty for good
            util::trace("Grafikgerät nicht wieder aufgebaut, neuer Versuch in 1 s");
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(self.hwnd), crate::app::TIMER_GFX, 1000, None);
            }
            return;
        }
        self.sync_size();
        self.device_lost();
        self.redraw();
        // rebuilt in a hurry on the CPU (the card was not back yet): back to the GPU once it is
        if self.gfx.as_ref().is_some_and(|g| g.warp) {
            util::trace("Grafik nach Neuaufbau auf der CPU, GPU wird erneut gesucht");
            self.gpu_started = false;
            self.start_gpu_tries(15);
        }
    }

    pub fn on_gfx_timer(&mut self) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(self.hwnd), crate::app::TIMER_GFX);
        }
        if self.gfx.is_none() {
            self.rebuild_gfx();
        }
    }

    /// The archive shown stays marked as used, also while nothing happens (a film paused for long,
    /// one page read for long).
    pub fn on_archive_timer(&mut self) {
        if self.archive.is_some() {
            self.keep_archive();
        } else {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(self.hwnd), crate::app::TIMER_ARCHIVE);
            }
        }
    }

    /// Started with a video that did not come: the graphics card is wanted all the same.
    pub fn on_gpu_timer(&mut self) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(self.hwnd), crate::app::TIMER_GPU);
        }
        self.start_gpu();
    }

    /// Caption drag stays possible while the controls are hidden.
    fn caption_only(&self, reg: &mut Reg, w: f32) {
        reg.push((rect(0.0, 0.0, w, TOP_H), Hit::Caption));
    }

    // ============================================================ scroll bars

    /// Slim scroll bar as in Gimbo Stats: only when the page is taller than its view, 3 px, under
    /// the mouse 6 px with its track; the thumb drags, a click on the track pages. `right` is the
    /// right edge of the view, `top` and `view` its top and height.
    #[allow(clippy::too_many_arguments)]
    fn scrollbar(&mut self, g: &mut Gfx, reg: &mut Reg, which: u8, right: f32, top: f32, view: f32, content: f32, scroll: f32) {
        let max = content - view;
        let i = which as usize;
        if max < 1.0 || view < 60.0 {
            self.ui.sb[i] = (0.0, 0.0);
            return;
        }
        let (t0, len) = (top + 4.0, view - 8.0);
        let th = (len * view / content).max(28.0).min(len);
        let ty = t0 + (len - th) * (scroll.clamp(0.0, max) / max);
        self.ui.sb[i] = (len - th, max);
        let hot = matches!(self.ui.hover, Hit::ScrollThumb(k) | Hit::ScrollTrack(k) if k == which) || matches!(self.ui.drag, Drag::Thumb { which: k, .. } if k == which);
        let bw = if hot { 6.0 } else { 3.0 };
        let x = right - 4.0 - bw;
        if hot {
            g.fill_round(rect(x - 1.0, t0, bw + 2.0, len), (bw + 2.0) / 2.0, hexa(0xFFFFFF, 0.06));
        }
        g.fill_round(rect(x, ty, bw, th), bw / 2.0, hexa(0xFFFFFF, if hot { 0.5 } else { 0.28 }));
        reg.push((rect(right - 14.0, t0, 14.0, len), Hit::ScrollTrack(which)));
        reg.push((rect(right - 14.0, ty, 14.0, th), Hit::ScrollThumb(which)));
    }

    fn scroll_of(&self, which: u8) -> f32 {
        match which {
            0 => self.ui.settings_scroll.min(self.ui.settings_max_scroll),
            1 => self.ui.info_scroll,
            3 => self.ui.menu_scroll,
            _ => self.grid.as_ref().map(|g| g.scroll).unwrap_or(0.0),
        }
    }

    fn set_scroll(&mut self, which: u8, v: f32) {
        let max = self.ui.sb[which as usize].1;
        let v = v.clamp(0.0, max);
        match which {
            0 => self.ui.settings_scroll = v,
            1 => self.ui.info_scroll = v,
            3 => self.ui.menu_scroll = v,
            _ => {
                if let Some(g) = &mut self.grid {
                    g.scroll = v;
                }
            }
        }
        self.redraw();
    }

    /// A click on the track beside the thumb: one page towards the click.
    fn scroll_page(&mut self, which: u8, y: f32) {
        let thumb = self.ui.regions.iter().rev().find(|(_, h)| *h == Hit::ScrollThumb(which)).map(|(r, _)| *r);
        let track = self.ui.regions.iter().rev().find(|(_, h)| *h == Hit::ScrollTrack(which)).map(|(r, _)| *r);
        let (Some(t), Some(tr)) = (thumb, track) else { return };
        let max = self.ui.sb[which as usize].1;
        // one page is about the view: the track's length plus its margins
        let page = (gfx::rh(&tr) + 8.0) * 0.9;
        let at = self.scroll_of(which);
        let v = if y < t.top { at - page } else { at + page };
        self.set_scroll(which, v.clamp(0.0, max));
    }

    // ============================================================ content

    /// Returns true while an animation (spinner) runs.
    /// Comparing: the pinned picture on the right half, zoomed and moved like the left one.
    fn draw_compare(&mut self, g: &mut Gfx) {
        if self.mode != Mode::Picture {
            return;
        }
        if let Some(path) = self.compare.as_ref().filter(|c| c.bmp.is_none()).map(|c| c.path.clone()) {
            let pic = self.pics.iter().find(|p| p.path == path);
            let (bmp, asked) = (pic.and_then(|p| p.bmp.clone().map(|b| (b, p.full_w, p.full_h))), pic.is_some_and(|p| p.pending.is_some()));
            match (self.compare.as_mut(), bmp) {
                (Some(c), Some((b, w, h))) => {
                    c.bmp = Some(b);
                    // (turned and saved meanwhile, it has other sides)
                    (c.w, c.h) = (w, h);
                    c.asked_again = false;
                }
                // asked once and gone again (deleted, drive away): comparing ends
                (Some(c), None) if !asked && c.asked_again => {
                    self.compare = None;
                    self.osd(tx("Vergleich beendet: das angeheftete Bild ist nicht mehr lesbar", "Comparison ended: the pinned picture cannot be read any more"), '\u{E89F}');
                    return;
                }
                (Some(c), None) if !asked => {
                    c.asked_again = true;
                    self.request(&path, false, true);
                }
                _ => {}
            }
        }
        let Some(c) = &self.compare else { return };
        let Some(cbmp) = &c.bmp else { return };
        let full = self.full_view_area();
        let left = self.view_area();
        let right = rect(left.right + 2.0, full.top, full.right - left.right - 2.0, gfx::rh(&full));
        g.fill(rect(left.right, full.top, 2.0, gfx::rh(&full)), hexa(0xFFFFFF, 0.12));
        let (cw, ch) = (c.w as f32, c.h as f32);
        let turn = crate::app::turn_matrix(c.rot, c.flip);
        let (vw, vh) = if c.rot % 2 == 1 { (ch, cw) } else { (cw, ch) };
        let fit_r = (gfx::rw(&right) / vw).min(gfx::rh(&right) / vh).min(if self.s.upscale_small { f32::MAX } else { 1.0 / self.dpi_scale() });
        let (scale, cx, cy) = match self.content_size() {
            Some((lw, lh)) if self.s.compare_sync => {
                // the same share of the picture, at the same place of the window
                let fit_l = self.fit_scale();
                // (the centre is counted in the picture as it lies in the file, before its turn)
                let (lw, lh) = if self.rot % 2 == 1 { (lh, lw) } else { (lw, lh) };
                let (px, py) = crate::app::same_place((self.cx / lw, self.cy / lh), &self.rot_flip_matrix(), &turn);
                (self.scale / fit_l * fit_r, px * cw, py * ch)
            }
            _ => (fit_r, cw / 2.0, ch / 2.0),
        };
        let (rcx, rcy) = ((right.left + right.right) / 2.0, (right.top + right.bottom) / 2.0);
        let m = windows_numerics::Matrix3x2::translation(-cx, -cy) * turn * windows_numerics::Matrix3x2::scale(scale, scale) * windows_numerics::Matrix3x2::translation(rcx, rcy);
        g.push_clip(right);
        g.set_transform(&m);
        let mag = scale * g.scale;
        g.draw_bitmap(cbmp, rect(0.0, 0.0, cw, ch), 1.0, interp(mag));
        g.reset_transform();
        g.pop_clip();
        // which is which
        for (r, name) in [(left, self.cur.as_ref().map(|c| c.name.clone()).unwrap_or_default()), (right, c.name.clone())] {
            let tw = (g.measure(&name, Font::Small) + 20.0).min(gfx::rw(&r) - 20.0);
            let pr = rect((r.left + r.right - tw) / 2.0, r.top + TOP_H + 6.0, tw, 24.0);
            g.fill_round(pr, 12.0, GLASS2);
            g.text(&name, Font::Small, pr, T1, Align::Center);
        }
    }

    /// Cut-out mode: everything outside the cut-out darker, its size and what Enter does.
    fn draw_crop(&mut self, g: &mut Gfx) {
        if !self.crop_mode || self.mode != Mode::Picture {
            return;
        }
        let area = self.view_area();
        if self.pic_screen_rect().is_none() {
            return;
        }
        let pr = self.pic_screen_rect().unwrap_or(area);
        let dim = hexa(0, 0.55);
        let sel = self.crop.map(|(x0, y0, x1, y1)| Rect {
            left: pr.left + x0 * self.scale,
            top: pr.top + y0 * self.scale,
            right: pr.left + x1 * self.scale,
            bottom: pr.top + y1 * self.scale,
        });
        match sel {
            Some(s) => {
                g.fill(Rect { left: area.left, top: area.top, right: area.right, bottom: s.top }, dim);
                g.fill(Rect { left: area.left, top: s.bottom, right: area.right, bottom: area.bottom }, dim);
                g.fill(Rect { left: area.left, top: s.top, right: s.left, bottom: s.bottom }, dim);
                g.fill(Rect { left: s.right, top: s.top, right: area.right, bottom: s.bottom }, dim);
                // thirds, as a help for the picture's balance
                for k in 1..3 {
                    let fx = s.left + gfx::rw(&s) * k as f32 / 3.0;
                    let fy = s.top + gfx::rh(&s) * k as f32 / 3.0;
                    g.fill(rect(fx, s.top, 1.0, gfx::rh(&s)), hexa(0xFFFFFF, 0.3));
                    g.fill(rect(s.left, fy, gfx::rw(&s), 1.0), hexa(0xFFFFFF, 0.3));
                }
                g.stroke_round(s, 0.0, hex(0xFFFFFF), 1.5);
            }
            None => g.fill(area, hexa(0, 0.3)),
        }
        let text = match self.crop_px() {
            Some((_, _, w, h)) => format!("{w} × {h} · {} · {}", tx("Enter: Speichern unter …", "Enter: Save as …"), tx("Esc: Abbrechen", "Esc: Cancel")),
            None => tx("Ausschnitt mit der Maus aufziehen · Esc bricht ab", "Drag a cut-out with the mouse · Esc cancels").to_string(),
        };
        let tw = g.measure(&text, Font::Ui) + 28.0;
        let r = rect((area.left + area.right - tw) / 2.0, area.top + 14.0, tw, 32.0);
        g.fill_round(r, 16.0, GLASS2);
        g.stroke_round(r, 16.0, STROKE, 1.0);
        g.text(&text, Font::Ui, r, T1, Align::Center);
    }

    /// Alt over a picture: a magnifier with the pixel's colour and position.
    fn draw_loupe(&mut self, g: &mut Gfx) {
        if !self.s.loupe || self.mode != Mode::Picture || !self.ui.inside || self.ui.settings || !alt_held() {
            return;
        }
        let Some(p) = self.cur_pic() else { return };
        let Some(bmp) = p.bmp.clone() else { return };
        let (fw, fh, bw, bh) = (p.full_w as f32, p.full_h as f32, p.w as f32, p.h as f32);
        let (pw, ph) = (p.w, p.h);
        let m = self.view_matrix();
        // window point back to picture pixels
        let det = m.M11 * m.M22 - m.M12 * m.M21;
        if det.abs() < 1e-9 {
            return;
        }
        let (dx, dy) = (self.ui.mx - m.M31, self.ui.my - m.M32);
        let ix = (dx * m.M22 - dy * m.M21) / det;
        let iy = (dy * m.M11 - dx * m.M12) / det;
        if ix < 0.0 || iy < 0.0 || ix >= fw || iy >= fh {
            return;
        }
        let (sx, sy) = (bw / fw, bh / fh);
        let size = 176.0f32;
        // at least 8 screen pixels per picture pixel, or six times the view
        let zoom = (self.scale * 6.0).max(8.0 / g.scale);
        let half = size / zoom / 2.0;
        let src = Rect { left: (ix - half) * sx, top: (iy - half) * sy, right: (ix + half) * sx, bottom: (iy + half) * sy };
        let area = self.view_area();
        let mut lx = self.ui.mx + 24.0;
        let mut ly = self.ui.my + 24.0;
        if lx + size > area.right - 8.0 {
            lx = self.ui.mx - 24.0 - size;
        }
        if ly + size + 30.0 > area.bottom - 8.0 {
            ly = self.ui.my - 24.0 - size - 30.0;
        }
        let lr = rect(lx, ly, size, size);
        g.shadow(lr, 10.0, 1.0);
        g.fill_round(lr, 10.0, hex(0x000000));
        g.push_clip(lr);
        // the same turn and mirror as the view, around the magnifier's middle
        let (cx, cy) = (lx + size / 2.0, ly + size / 2.0);
        let mut turn = self.rot_flip_matrix();
        turn.M31 = cx - cx * turn.M11 - cy * turn.M21;
        turn.M32 = cy - cx * turn.M12 - cy * turn.M22;
        g.set_transform(&turn);
        g.draw_bitmap_src(&bmp, lr, src, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
        g.reset_transform();
        g.pop_clip();
        // the pixel itself
        let cell = zoom.max(4.0);
        g.stroke_round(rect(cx - cell / 2.0, cy - cell / 2.0, cell, cell), 0.0, hex(0xFFFFFF), 1.5);
        g.stroke_round(lr, 10.0, STROKE, 1.0);
        let px = g.read_pixel(&bmp, ((ix * sx) as u32).min(pw.saturating_sub(1)), ((iy * sy) as u32).min(ph.saturating_sub(1)));
        let label = match px {
            Some([b, gg, r, _]) => format!("#{r:02X}{gg:02X}{b:02X} · {}, {}", ix as u32, iy as u32),
            None => format!("{}, {}", ix as u32, iy as u32),
        };
        let tr = rect(lx, ly + size + 6.0, size, 24.0);
        g.fill_round(tr, 6.0, GLASS2);
        if let Some([b, gg, r, _]) = px {
            g.fill_round(rect(lx + 7.0, tr.top + 6.0, 12.0, 12.0), 3.0, hex(((r as u32) << 16) | ((gg as u32) << 8) | b as u32));
        }
        g.text(&label, Font::Small, rect(lx + 25.0, tr.top, size - 29.0, 24.0), T1, Align::Left);
    }

    fn draw_content(&mut self, g: &mut Gfx, reg: &mut Reg, now: f64) -> bool {
        let area = self.view_area();
        match self.mode {
            Mode::Start => {
                self.draw_start(g, reg);
                false
            }
            Mode::Picture => {
                let px = g.scale;
                let m = self.view_matrix();
                let cur = self.cur.as_ref().map(|c| (c.path.clone(), c.opened));
                let pic = cur.as_ref().and_then(|(p, _)| self.pics.iter().find(|x| &x.path == p));
                match pic.and_then(|p| p.bmp.as_ref().map(|b| (p, b))) {
                    Some((p, bmp)) => {
                        let dest = rect(0.0, 0.0, p.full_w as f32, p.full_h as f32);
                        let (dw, dh) = if self.rot % 2 == 1 { (p.full_h, p.full_w) } else { (p.full_w, p.full_h) };
                        if !p.opaque && self.s.checkerboard {
                            // checker in screen space under the picture
                            let (vcx, vcy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                            let _ = (dw, dh, vcx, vcy);
                            g.set_transform(&m);
                            g.push_clip(dest);
                            g.reset_transform();
                            g.checkerboard(area);
                            g.pop_clip();
                        }
                        g.set_transform(&m);
                        let mag = self.scale * px * p.full_w as f32 / p.w.max(1) as f32;
                        // (on the processor, until the GPU is there, the cheap filter: those frames are few)
                        let mode = if g.warp && mag < 0.98 { D2D1_INTERPOLATION_MODE_LINEAR } else { interp(mag) };
                        // (in the layer below, in full brightness)
                        if !self.hdr_shown {
                            g.draw_bitmap(bmp, dest, 1.0, mode);
                        }
                        g.reset_transform();
                        false
                    }
                    None => {
                        let waited = cur.map(|(_, t)| now - t).unwrap_or(0.0);
                        if waited > 0.15 {
                            let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                            spinner(g, cx, cy, 13.0, now);
                        }
                        true
                    }
                }
            }
            Mode::Svg => {
                if let Some(s) = &self.svg {
                    let m = self.view_matrix();
                    if self.s.checkerboard {
                        g.set_transform(&m);
                        g.push_clip(rect(0.0, 0.0, s.w, s.h));
                        g.reset_transform();
                        g.checkerboard(area);
                        g.pop_clip();
                    }
                    g.set_transform(&m);
                    g.push_clip(rect(0.0, 0.0, s.w, s.h));
                    g.draw_svg(&s.doc);
                    g.pop_clip();
                    g.reset_transform();
                }
                false
            }
            Mode::Player => {
                let mut anim = false;
                if !self.play.has_video && !self.play.still {
                    anim = self.draw_song(g, reg, area);
                }
                if (!self.play.loaded && self.mpv_state != MpvState::Off) || self.play.buffering {
                    let opened = self.cur.as_ref().map(|c| c.opened).unwrap_or(now);
                    if now - opened > 0.2 || self.play.buffering {
                        let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                        g.circle(cx, cy, 26.0, hexa(0, 0.45));
                        spinner(g, cx, cy, 13.0, now);
                    }
                    anim = true;
                }
                anim
            }
            Mode::Doc => {
                self.draw_doc(g, area);
                if let Some(Doc::Busy(t)) = &self.doc {
                    let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                    spinner(g, cx, cy - 14.0, 13.0, now);
                    g.text(t, Font::Ui, rect(area.left, cy + 12.0, gfx::rw(&area), 22.0), T2, Align::Center);
                    return true;
                }
                // a PDF still being opened (a sleeping NAS): said after a moment, not an empty window
                if matches!(&self.doc, Some(Doc::Pdf(v)) if v.pdf.pages == 0) {
                    if now - self.cur.as_ref().map_or(now, |c| c.opened) > 0.2 {
                        let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                        spinner(g, cx, cy - 14.0, 13.0, now);
                        g.text(tx("PDF wird geöffnet …", "Opening the PDF …"), Font::Ui, rect(area.left, cy + 12.0, gfx::rw(&area), 22.0), T2, Align::Center);
                    }
                    return true;
                }
                false
            }
            Mode::Failed => {
                self.draw_failed(g, reg, area);
                false
            }
        }
    }

    // ============================================================ documents

    fn draw_doc(&mut self, g: &mut Gfx, area: Rect) {
        let strip = if self.strip_visible() { STRIP_H } else { 0.0 };
        let top = TOP_H;
        let bottom = area.bottom - strip;
        match &self.doc {
            Some(Doc::Preview(_)) => {
                // Windows draws the document in its own window; around it the viewer's background
                let bg = self.bg();
                g.fill(rect(area.left, 0.0, gfx::rw(&area), top), bg);
                g.fill(rect(area.left, bottom, gfx::rw(&area), area.bottom - bottom), bg);
            }
            Some(Doc::Text(_)) => self.draw_text_doc(g, area, top, bottom),
            Some(Doc::Font(_)) => self.draw_font_doc(g, area, top, bottom),
            Some(Doc::Pdf(_)) => self.draw_pdf(g, area, top, bottom),
            Some(Doc::Model(m)) => {
                let r = rect(area.left, top, gfx::rw(&area), bottom - top);
                if let Some(b) = m.gpu.as_ref().and_then(|x| x.bitmap()) {
                    g.draw_bitmap(b, r, 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
                } else if m.failed {
                    g.text(tx("Die Grafikkarte kann das Modell nicht darstellen", "The graphics card cannot draw the model"), Font::Ui, rect(r.left, (r.top + r.bottom) / 2.0 - 11.0, gfx::rw(&r), 22.0), T2, Align::Center);
                }
            }
            Some(Doc::Busy(_)) | None => {}
        }
    }

    fn draw_text_doc(&mut self, g: &mut Gfx, area: Rect, top: f32, bottom: f32) {
        let Some(Doc::Text(t)) = &self.doc else { return };
        let size = self.text_size();
        let lh = (size * 1.5).round();
        let fmt = g.mono(size, lh);
        let n = t.lines.len();
        let digits = n.max(1).to_string().len() as f32;
        let gutter = digits * size * 0.62 + 20.0;
        let x0 = area.left + 12.0;
        let tx0 = x0 + gutter;
        let tw = (area.right - 22.0 - tx0).max(40.0);
        let first = (self.doc_scroll as usize).min(n.saturating_sub(1));
        let wrap = self.s.text_wrap;
        // part way into a line (a wrapped line taller than the window, paged through)
        let frac = if wrap { self.doc_scroll.fract() } else { 0.0 };
        let lead = if frac > 0.0 { t.lines.get(first).map(|l| g.text_height(l, &fmt, tw, true)).unwrap_or(0.0) * frac } else { 0.0 };
        let mut y = top + 8.0 - lead;
        g.push_clip(rect(area.left, top, gfx::rw(&area), bottom - top));
        g.fill(rect(area.left, top, gutter + 8.0, bottom - top), hexa(0xFFFFFF, 0.025));
        let mut shown = 0usize;
        // without wrapping a long line goes on past the edge: moved sideways (shift+wheel, tilt),
        // as far as the widest row of the whole file reaches (measured once, when it was read)
        self.doc_hmax = if wrap { 0.0 } else { (t.widest * size * 0.62 + 40.0 - tw).max(0.0) };
        self.doc_hscroll = self.doc_hscroll.min(self.doc_hmax);
        let sx = self.doc_hscroll;
        let tx = tx0 - sx;
        let sel = self.sel_range();
        let mut trows = Vec::new();
        for (i, line) in t.lines.iter().enumerate().skip(first) {
            if y > bottom {
                break;
            }
            // the text (and its mark) stays right of the line numbers when moved sideways
            g.push_clip(rect(tx0 - 2.0, top, (area.right - tx0 + 2.0).max(0.0), bottom - top));
            // the mark under the text
            if let Some((a, b)) = sel.filter(|(a, b)| (a.line..=b.line).contains(&i)) {
                let n = line.chars().count();
                let (s0, s1) = (if i == a.line { a.ch.min(n) } else { 0 }, if i == b.line { b.ch.min(n) } else { n });
                for bx in g.text_boxes(line, &fmt, tw + sx, wrap, s0, s1) {
                    g.fill(rect(tx + bx.left, y + bx.top, bx.right - bx.left, bx.bottom - bx.top), SELECT);
                }
                if i < b.line {
                    // the line break is part of the mark
                    let end = if n == 0 { None } else { g.text_boxes(line, &fmt, tw + sx, wrap, n - 1, n).pop() };
                    let (ex, ey) = end.map(|e| (tx + e.right, y + e.top)).unwrap_or((tx, y));
                    g.fill(rect(ex, ey, size * 0.6, lh), SELECT);
                }
            }
            let h = if line.is_empty() { lh } else { g.text_fmt(line, &fmt, rect(tx, y, tw + sx, if wrap { 10_000.0 } else { lh }), T1, Align::Left, wrap).max(lh) };
            g.pop_clip();
            if let Some(&no) = t.num.get(i).filter(|&&no| no > 0) {
                g.text_fmt(&no.to_string(), &fmt, rect(x0, y, gutter - 14.0, lh), T3, Align::Right, false);
            }
            trows.push(crate::textsel::TRow { line: i, top: y, h });
            y += h;
            shown += 1;
        }
        g.pop_clip();
        self.ui.trows = trows;
        self.ui.tview = (top, bottom);
        self.ui.tlay = (tx0, tw, wrap);
        self.ui.tfmt = Some(fmt.clone());
        // where one is in the file
        if n > shown && n > 1 {
            let view = bottom - top;
            let bh = (view * shown as f32 / n as f32).max(24.0);
            let by = top + (view - bh) * (first as f32 / (n - 1) as f32);
            g.fill_round(rect(area.right - 7.0, by, 4.0, bh), 2.0, hexa(0xFFFFFF, 0.2));
        }
    }

    fn draw_font_doc(&mut self, g: &mut Gfx, area: Rect, top: f32, bottom: f32) {
        let Some(Doc::Font(f)) = &self.doc else { return };
        let sample = tx("Franz jagt im komplett verwahrlosten Taxi quer durch Bayern", "The quick brown fox jumps over the lazy dog");
        let aw = gfx::rw(&area);
        let cw = (aw - 64.0).min(1100.0);
        let x = area.left + (aw - cw) / 2.0;
        let scroll = self.doc_scroll;
        let mut y = top + 24.0 - scroll;
        g.push_clip(rect(area.left, top, aw, bottom - top));
        let (fam, _, w0, it0) = f.faces[0].clone();
        let mk = |g: &Gfx, w: u32, it: bool, size: f32| g.custom_format(&fam, &f.collection, w, it, size);
        if let Some(big) = mk(g, w0, it0, 44.0) {
            y += g.text_fmt(&fam, &big, rect(x, y, cw, 10_000.0), T1, Align::Left, true) + 4.0;
        }
        let sub = format!(
            "{} {}{}",
            f.faces.len(),
            if f.faces.len() == 1 { tx("Schnitt", "style") } else { tx("Schnitte", "styles") },
            if f.version.is_empty() { String::new() } else { format!("  ·  {}", f.version) }
        );
        g.text(&sub, Font::Small, rect(x, y, cw, 20.0), T2, Align::Left);
        y += 34.0;
        // every style once
        for (family, face, w, it) in f.faces.iter().take(24) {
            g.text(&format!("{face} · {} {}", weight_label(*w), if *it { tx("kursiv", "italic") } else { "" }), Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
            y += 20.0;
            if let Some(fm) = g.custom_format(family, &f.collection, *w, *it, 26.0) {
                y += g.text_fmt(sample, &fm, rect(x, y, cw, 10_000.0), T1, Align::Left, true) + 18.0;
            }
        }
        // sizes of the first style
        y += 10.0;
        g.text(tx("GRÖSSEN", "SIZES"), Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
        y += 24.0;
        for s in [12.0, 16.0, 20.0, 28.0, 36.0, 48.0, 64.0, 96.0] {
            g.text(&format!("{s:.0}"), Font::Small, rect(x, y, 36.0, s * 1.3), T3, Align::Left);
            if let Some(fm) = mk(g, w0, it0, s) {
                y += g.text_fmt(sample, &fm, rect(x + 44.0, y, cw - 44.0, s * 1.4), T1, Align::Left, false).max(s * 1.3) + 6.0;
            }
        }
        y += 18.0;
        g.text(tx("ZEICHEN", "CHARACTERS"), Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
        y += 24.0;
        let chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZ\nabcdefghijklmnopqrstuvwxyz\nÄÖÜ äöü ß ÀÉÈÊÇÑ àéèêçñ ÅØÆ åøæ\n0123456789 ½ ¼ ¾ ² ³\n.,:;!?¿¡ ‚‘’ „“” «» ‹› – — … · • ° ′ ″\n&@#%‰*+−×÷=≠≈<>≤≥±§¶†©®™\n$€£¥¢ (){}[]/\\|_^~`'\"";
        if let Some(fm) = mk(g, w0, it0, 30.0) {
            y += g.text_fmt(chars, &fm, rect(x, y, cw, 10_000.0), T1, Align::Left, true) + 24.0;
        }
        g.pop_clip();
        self.doc_max = (y + scroll - bottom + 24.0).max(0.0);
        if self.doc_scroll > self.doc_max {
            self.doc_scroll = self.doc_max;
            self.redraw();
        }
    }

    fn draw_pdf(&mut self, g: &mut Gfx, area: Rect, top: f32, bottom: f32) {
        let tops = self.pdf_tops();
        let Some(Doc::Pdf(v)) = &self.doc else { return };
        let pw = self.pdf_page_w(v.zoom);
        let mut laid = tops.clone();
        laid.extend(v.pdf.sizes.last().zip(tops.last()).map(|((w, h), t)| t + pw * h / w.max(1.0) + PDF_GAP));
        self.doc_scroll = crate::app::same_page(&v.laid, &laid, self.doc_scroll);
        if let Some(Doc::Pdf(v)) = &mut self.doc {
            v.laid = laid;
        }
        let Some(Doc::Pdf(v)) = &self.doc else { return };
        let aw = gfx::rw(&area);
        // zoomed wider than the window: moved sideways (shift+wheel, tilt)
        self.doc_hmax = (pw + 48.0 - aw).max(0.0);
        self.doc_hscroll = self.doc_hscroll.min(self.doc_hmax);
        let x = area.left + ((aw - pw) / 2.0).max(24.0) - self.doc_hscroll;
        let scroll = self.doc_scroll;
        let y0 = top + 18.0 - scroll;
        // the width the pages are rendered in, in steps (a slightly wider window reuses them)
        let want_w = (((pw * g.scale) / 128.0).ceil() * 128.0).min(6144.0) as u32;
        let mid = (top + bottom) / 2.0;
        let mut current = 0;
        let mut ask: Vec<(u32, u32)> = Vec::new();
        let mut rects: Vec<(u32, Rect)> = Vec::new();
        let sel = self.sel_range();
        let sizes = v.pdf.sizes.clone();
        g.push_clip(rect(area.left, top, aw, bottom - top));
        for (i, (sw, sh)) in sizes.iter().enumerate() {
            let ph = pw * sh / sw.max(1.0);
            let want_w = page_width(want_w, *sw, *sh);
            let py = y0 + tops[i];
            if py <= mid {
                current = i as u32;
            }
            // pages just outside the window are rendered ahead
            if py + ph < top - 900.0 || py > bottom + 900.0 {
                continue;
            }
            let r = rect(x, py, pw, ph);
            let visible = py + ph >= top && py <= bottom;
            if visible {
                rects.push((i as u32, r));
            }
            if visible {
                g.shadow(r, 4.0, 0.8);
                g.fill(r, hex(0xFFFFFF));
            }
            let Some(Doc::Pdf(v)) = &self.doc else { break };
            match v.bmps.get(&(i as u32)) {
                Some((bw, b)) => {
                    if visible {
                        g.draw_bitmap(b, r, 1.0, if *bw == want_w { D2D1_INTERPOLATION_MODE_LINEAR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC });
                    }
                    // marked text found on this page
                    if let (true, Some((a, b)), Some(lines)) = (visible, sel, v.ocr.get(&(i as u32))) {
                        for (j, l) in lines.iter().enumerate() {
                            let id = i * crate::textsel::PAGE_LINES + j;
                            if !(a.line..=b.line).contains(&id) {
                                continue;
                            }
                            let n = l.text().chars().count();
                            let (s0, s1) = (if id == a.line { a.ch } else { 0 }, if id == b.line { b.ch.min(n) } else { n });
                            for bx in crate::textsel::line_boxes(l, r, s0, s1) {
                                g.fill(bx, SELECT);
                            }
                        }
                    }
                    if *bw != want_w {
                        ask.push((i as u32, want_w));
                    }
                }
                None => ask.push((i as u32, want_w)),
            }
        }
        g.pop_clip();
        let total = tops.last().copied().unwrap_or(0.0) + sizes.last().map(|(w, h)| pw * h / w.max(1.0)).unwrap_or(0.0) + 36.0;
        self.doc_max = (total - (bottom - top)).max(0.0);
        if self.doc_scroll > self.doc_max {
            self.doc_scroll = self.doc_max;
            self.redraw();
        }
        self.ui.pdf_rects = rects;
        let read = self.s.pdf_ocr;
        let on_screen: Vec<u32> = self.ui.pdf_rects.iter().map(|r| r.0).collect();
        let shown = on_screen.len();
        if let Some(Doc::Pdf(v)) = &mut self.doc {
            v.current = current;
            // the text of the pages on screen, read once
            if read {
                for i in on_screen {
                    if v.ocr_asked.insert(i) {
                        v.pdf.recognize(i);
                    }
                }
            }
            // only what the cache keeps: a page asked for beyond it would push out another one
            // still asked for, round and round (many small pages zoomed out). Zoomed in, a page
            // is up to 6144 px wide and 200 MB: 24 of them would be 5 GB, so pages count by size
            let (sw, sh) = v.pdf.sizes.get(current as usize).copied().unwrap_or((1.0, 1.0));
            let pw_px = page_width(want_w, sw, sh) as u64;
            let page_bytes = (pw_px * ((pw_px as f32 * sh / sw.max(1.0)) as u64) * 4).max(1);
            let fit = (PDF_CACHE_BYTES / page_bytes) as usize;
            v.keep = (2 * shown + 8).max(24).min(fit.max(shown + 2));
            let reach = (v.keep as i64 - 1) / 2;
            ask.retain(|(i, _)| (*i as i64 - current as i64).abs() <= reach);
            // the page in the middle first
            ask.sort_by_key(|(i, _)| (*i as i64 - current as i64).abs());
            // pages that found no room a moment ago are tried again
            let now = util::now();
            let asked = &mut v.asked;
            v.failed.retain(|(k, t)| {
                let wait = *t > now;
                if !wait {
                    asked.remove(k);
                }
                wait
            });
            for (i, w) in ask {
                if v.asked.insert((i, w)) {
                    v.pdf.render(i, w);
                }
            }
        }
        if total > bottom - top {
            let view = bottom - top;
            let bh = (view * view / total).max(24.0);
            let by = top + (view - bh) * (self.doc_scroll / self.doc_max.max(1.0));
            g.fill_round(rect(area.right - 7.0, by, 4.0, bh), 2.0, hexa(0xFFFFFF, 0.2));
        }
    }

    /// The overview: tiles grouped by month (or the groups of equal files).
    fn draw_grid(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32, now: f64) -> bool {
        let right = if self.info_pinned() { self.full_view_area().right } else { w };
        // (sorting out: its count stands above the tiles)
        let cull = self.culling();
        let (left, top, bottom) = (16.0, TOP_H + HEAD_H + if cull { 62.0 } else { 0.0 }, h);
        let width = right - 16.0 - left;
        let tile0 = [104.0f32, 148.0, 204.0, 290.0][self.s.grid_size.min(3) as usize];
        let gap = 6.0;
        let cols = (((width + gap) / (tile0 + gap)).floor() as usize).max(1);
        let tile = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        let px = ((tile * g.scale / 64.0).ceil() * 64.0) as u32;
        // groups: (heading, small text, list indices)
        let mut groups: Vec<(String, String, Vec<usize>)> = Vec::new();
        let Some(gr) = &self.grid else { return false };
        if let Some(d) = &gr.dupes {
            let at: std::collections::HashMap<&std::path::Path, usize> = self.list.iter().enumerate().filter(|(_, e)| gr.as_searched(e)).map(|(i, e)| (e.path.as_path(), i)).collect();
            for grp in d {
                let idx: Vec<usize> = grp.iter().filter_map(|p| at.get(p.as_path()).copied()).collect();
                if idx.len() > 1 {
                    let size = self.list[idx[0]].size;
                    groups.push((
                        format!("{} {}", idx.len(), tx("gleiche Dateien", "equal files")),
                        format!("{} {} · {}", util::fmt_bytes(size), tx("je Datei", "each"), format!("{} {}", util::fmt_bytes(size * (idx.len() as u64 - 1)), tx("doppelt belegt", "taken twice"))),
                        idx,
                    ));
                }
            }
        } else if self.s.grid_group {
            // sorting and local months for every file each frame stutters with 10,000 files:
            // made again only when a file's place or time changed
            let key = month_key(self.list.iter().map(|e| e.mtime)) ^ util::german() as u64;
            match &gr.months {
                Some((k, m)) if *k == key => groups = m.clone(),
                _ => {
                    groups = month_groups(&self.list.iter().map(|e| e.mtime).collect::<Vec<_>>());
                    if let Some(gr) = &mut self.grid {
                        gr.months = Some((key, groups.clone()));
                    }
                }
            }
        } else {
            groups.push((String::new(), String::new(), (0..self.list.len()).collect()));
        }
        // only what is searched for
        let words = self.grid.as_ref().map(|g| g.find_words()).unwrap_or_default();
        if !words.is_empty() {
            for g in &mut groups {
                g.2.retain(|&i| self.list.get(i).is_some_and(|e| self.found(&words, &e.path)));
            }
            groups.retain(|g| !g.2.is_empty());
            // (their sizes count what is left)
            for g in &mut groups {
                if !g.1.is_empty() && self.grid.as_ref().is_some_and(|x| x.dupes.is_none()) {
                    g.1 = group_size(g.2.len());
                }
            }
        }
        let Some(gr) = &self.grid else { return false };
        let scanning = gr.scanning;
        let head_h = 46.0;
        // layout: where each tile is (in content coordinates)
        let mut y = 8.0;
        let mut heads: Vec<(f32, usize)> = Vec::new();
        let mut tiles: Vec<(usize, f32, f32)> = Vec::new();
        // column and row of each tile, rows counted over all groups (a group starts a new row)
        let mut cells: Vec<(usize, usize)> = Vec::new();
        let mut row0 = 0usize;
        for (gi, (title, _, idx)) in groups.iter().enumerate() {
            if !title.is_empty() {
                heads.push((y, gi));
                y += head_h;
            }
            for (k, &i) in idx.iter().enumerate() {
                let (c, r) = (k % cols, k / cols);
                tiles.push((i, left + c as f32 * (tile + gap), y + r as f32 * (tile + gap)));
                cells.push((c, row0 + r));
            }
            let rows = idx.len().div_ceil(cols);
            row0 += rows;
            y += rows as f32 * (tile + gap) + 10.0;
        }
        let total = y + 70.0;
        let view_h = bottom - top;
        let order: Vec<usize> = tiles.iter().map(|t| t.0).collect();
        let Some(gr) = &mut self.grid else { return false };
        gr.max = (total - view_h).max(0.0);
        gr.cols = cols;
        gr.rows_visible = ((view_h / (tile + gap)) as usize).max(1);
        let step = tile + gap;
        let to = gr.place.follow(&tiles, cols, step, gr.scroll).clamp(0.0, gr.max);
        let followed = to != gr.scroll && !gr.reveal;
        gr.scroll = to;
        if gr.reveal {
            gr.reveal = false;
            if let Some(&(_, _, ty)) = tiles.iter().find(|t| t.0 == gr.sel) {
                if ty < gr.scroll + 8.0 {
                    gr.scroll = (ty - 8.0 - if ty < 80.0 { head_h } else { 0.0 }).max(0.0);
                } else if ty + tile > gr.scroll + view_h - 70.0 {
                    gr.scroll = ty + tile - view_h + 70.0;
                }
            }
        }
        gr.scroll = gr.scroll.clamp(0.0, gr.max);
        gr.place.note(&tiles, cols, step, gr.scroll, followed, total);
        // of equal files some went elsewhere, others do not match the search: what is chosen has a tile
        let none = order.is_empty() && !words.is_empty();
        if (gr.dupes.is_some() || !words.is_empty())
            && !order.contains(&gr.sel)
            && let Some(&i) = order.iter().min_by_key(|i| i.abs_diff(gr.sel))
        {
            gr.sel = i;
            // (a menu open for the one before would act on this one)
            self.ui.menu = None;
        }
        // asked about a file that has no equal any more: it may be the last of its kind
        if gr.dupes.is_some() && self.ui.confirm.as_ref().is_some_and(|c| !order.iter().any(|&i| self.list[i].path == *c)) {
            self.ui.confirm = None;
        }
        gr.sel_shown = tiles.iter().any(|t| t.0 == gr.sel && t.2 + tile > gr.scroll && t.2 < gr.scroll + view_h);
        gr.order = order;
        gr.cells = cells;
        let (scroll, sel) = (gr.scroll, gr.sel);
        let oy = top - scroll;
        g.push_clip(rect(0.0, top, right, bottom - top));
        for (hy, gi) in heads {
            let yy = oy + hy;
            if yy > bottom || yy + head_h < top {
                continue;
            }
            let (t, sub, _) = &groups[gi];
            let (tw, sw) = head_widths(width - 4.0, g.measure(t, Font::Title).ceil(), g.measure(sub, Font::Small).ceil());
            g.text(t, Font::Title, rect(left + 2.0, yy + 10.0, tw, 26.0), T1, Align::Left);
            if sw > 0.0 {
                g.text(sub, Font::Small, rect(left + width - 2.0 - sw, yy + 16.0, sw, 20.0), T3, Align::Right);
            }
        }
        let hv = self.ui.hover;
        // what is missing on screen is asked for, then one screen ahead, so scrolling finds it
        // ready; never more at once than the queue holds (small tiles on a large screen are
        // hundreds): each would push out another one, which the next frame asks for again. The rest
        // follows as these come in. The newest job is made first: asked for from the last to the first
        let mut ask: Vec<(bool, usize)> = Vec::new();
        for &(i, _, ty) in &tiles {
            let yy = oy + ty;
            let near = !(yy > bottom + view_h || yy + tile < top - view_h);
            let shown = !(yy > bottom || yy + tile < top);
            if near && self.list.get(i).is_some_and(|e| !self.thumb_known(&e.path, px)) {
                ask.push((!shown, i));
            }
        }
        // (a stable sort: from the top on)
        ask.sort_by_key(|a| a.0);
        for &(_, i) in ask.iter().take(crate::thumbs::AT_ONCE).rev() {
            self.thumb_next(&self.list[i].path, px);
        }
        for &(i, tx0, ty) in &tiles {
            let yy = oy + ty;
            if yy > bottom || yy + tile < top {
                continue;
            }
            let Some(e) = self.list.get(i).cloned() else { continue };
            let r = rect(tx0, yy, tile, tile);
            let thumb = self.thumb_made(&e.path, px);
            let hov = hv == Hit::Grid(i);
            g.fill_round(r, 6.0, hexa(0x262A34, 1.0));
            match thumb {
                Some((b, bw, bh)) => {
                    g.push_round(r, 6.0);
                    g.draw_bitmap_src(&b, r, cover_src(bw, bh, &r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
                    g.pop_layer();
                }
                None => {
                    g.icon(kind_glyph(e.kind), Font::Icon, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0 - 8.0, T3);
                    g.text(&self.short_name(&e.path), Font::Small, rect(r.left + 8.0, r.bottom - 30.0, tile - 16.0, 18.0), T2, Align::Center);
                }
            }
            if e.kind == Kind::Video {
                g.circle(r.left + 14.0, r.bottom - 14.0, 9.0, hexa(0, 0.6));
                g.icon('\u{E768}', Font::IconSmall, r.left + 14.5, r.bottom - 14.0, hexa(0xFFFFFF, 0.95));
            }
            // the name on hover (and always in the groups of equal files, and for one in a
            // subfolder: there it matters)
            let sub = self.s.subfolders && self.list_dir.as_deref().is_some_and(|d| e.path.parent() != Some(d));
            if (hov || sub || self.grid.as_ref().is_some_and(|gr| gr.dupes.is_some())) && thumb_shown(&self.thumb_cache, &e.path, px) {
                g.push_round(r, 6.0);
                g.fill_vgrad(rect(r.left, r.bottom - 38.0, tile, 38.0), hexa(0, 0.0), hexa(0, 0.75));
                g.pop_layer();
                g.text(&self.short_name(&e.path), Font::Small, rect(r.left + 8.0, r.bottom - 24.0, tile - 16.0, 18.0), T1, Align::Left);
            }
            if hov {
                g.fill_round(r, 6.0, hexa(0xFFFFFF, 0.06));
            }
            if let Some(k) = self.mark_of(&e.path) {
                if !k {
                    g.fill_round(r, 6.0, hexa(0, 0.55));
                }
                crate::sheet::badge(g, r.right - 15.0, r.top + 15.0, 9.5, k);
            }
            if i == sel {
                g.stroke_round(gfx::inset(&r, -2.0), 8.0, hex(0xFFFFFF), 2.0);
            }
            if r.top >= top - tile {
                reg.push((rect(r.left, r.top.max(top), tile, r.bottom.min(bottom) - r.top.max(top)), Hit::Grid(i)));
            }
        }
        g.pop_clip();
        if scanning {
            let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
            g.fill_round(rect(cx - 150.0, cy - 40.0, 300.0, 80.0), 12.0, GLASS2);
            spinner(g, cx, cy - 10.0, 11.0, now);
            g.text(tx("Suche gleiche Dateien …", "Looking for equal files …"), Font::Ui, rect(cx - 150.0, cy + 10.0, 300.0, 22.0), T2, Align::Center);
        } else if none {
            let cy = (top + bottom) / 2.0;
            g.text(tx("Keine Datei mit diesem Namen", "No file of that name"), Font::Ui, rect(left, cy - 11.0, width, 22.0), T2, Align::Center);
        } else if self.grid.as_ref().is_some_and(|gr| gr.dupes.as_ref().is_some_and(|d| d.is_empty())) {
            let cy = (top + bottom) / 2.0;
            g.text(tx("Keine doppelten Dateien in dieser Liste", "No equal files in this list"), Font::Ui, rect(left, cy - 11.0, width, 22.0), T2, Align::Center);
        }
        let max = gr_max(&self.grid);
        self.scrollbar(g, reg, 2, right, top, view_h, view_h + max, scroll);
        let shown = self.grid.as_ref().map_or(0, |g| g.order.len());
        self.draw_grid_head(g, reg, left, right, shown);
        // the bar
        let dup_on = self.grid.as_ref().is_some_and(|gr| gr.dupes.is_some() || gr.scanning);
        let items: Vec<(char, Hit, bool)> = vec![
            ('\u{E71F}', Hit::GridSmaller, false),
            ('\u{E8A3}', Hit::GridLarger, false),
            ('|', Hit::None, false),
            ('\u{E787}', Hit::GridGroup, self.s.grid_group && !dup_on),
            ('\u{E8C8}', Hit::GridDupes, dup_on),
            ('|', Hit::None, false),
            ('\u{E8A7}', Hit::GridOpen, false),
            ('\u{E711}', Hit::GridClose, false),
        ];
        let bw: f32 = items.iter().map(|(c, _, _)| if *c == '|' { 9.0 } else { 32.0 }).sum::<f32>() + 12.0;
        let x0 = left + (width - bw) / 2.0;
        let y0 = bottom - 16.0 - 42.0;
        let br = rect(x0, y0, bw, 42.0);
        g.shadow(br, 12.0, 0.8);
        g.fill_round(br, 12.0, GLASS);
        g.stroke_round(br, 12.0, STROKE, 1.0);
        reg.push((br, Hit::Swallow));
        let mut x = x0 + 6.0;
        for (glyph, hit, on) in items {
            if glyph == '|' {
                g.fill(rect(x + 4.0, y0 + 12.0, 1.0, 18.0), STROKE);
                x += 9.0;
                continue;
            }
            let b = rect(x, y0 + 5.0, 32.0, 32.0);
            if hv == hit {
                g.fill_round(b, 7.0, HOVER);
            }
            if on {
                g.fill_round(b, 7.0, hexa(0xFFFFFF, 0.13));
            }
            g.icon(glyph, Font::IconSmall, x + 16.0, y0 + 21.0, T1);
            reg.push((b, hit));
            x += 32.0;
        }
        if cull {
            self.draw_cull(g, reg, rect(0.0, 0.0, right, h), y0 - 10.0);
        }
        scanning
    }

    /// Over the tiles: how many files, the subfolders' switch and the search.
    fn draw_grid_head(&mut self, g: &mut Gfx, reg: &mut Reg, left: f32, right: f32, shown: usize) {
        let hv = self.ui.hover;
        let y = TOP_H + 5.0;
        let mut x = right - 16.0;
        let all = self.list.len();
        let files = |n: usize| if n == 1 { tx("Datei", "file") } else { tx("Dateien", "files") };
        let Some(gr) = &mut self.grid else { return };
        // the field gives way in a narrow window
        let fw = (right - left - 190.0).clamp(110.0, 250.0);
        let f = rect(x - fw, y, fw, 30.0);
        g.fill_round(f, 8.0, hexa(0xFFFFFF, if gr.finding || hv == Hit::GridFind { 0.09 } else { 0.06 }));
        g.stroke_round(f, 8.0, if gr.finding { T2 } else { STROKE }, 1.0);
        g.icon('\u{E721}', Font::IconSmall, f.left + 16.0, y + 15.0, T2);
        reg.push((f, Hit::GridFind));
        let some = !gr.find.text.is_empty();
        let line = rect(f.left + 30.0, f.top, fw - 38.0 - if some { 24.0 } else { 0.0 }, 30.0);
        if !some && !gr.finding {
            g.text(tx("Suchen", "Search"), Font::Ui, line, T3, Align::Left);
        }
        gr.find.draw(g, line, gr.finding, "", T1, T3);
        if some {
            let c = rect(f.right - 28.0, y + 3.0, 24.0, 24.0);
            if hv == Hit::GridFindClear {
                g.fill_round(c, 6.0, HOVER);
            }
            g.icon('\u{E711}', Font::IconSmall, c.left + 12.0, y + 15.0, T2);
            reg.push((c, Hit::GridFindClear));
        }
        x -= fw + 10.0;
        // (a list put together by hand or an archive has none)
        if self.list_dir.is_some() && self.archive.is_none() {
            let on = self.s.subfolders;
            let label = tx("Unterordner", "Subfolders");
            let wide = right - left > 520.0;
            let bw = if wide { g.measure(label, Font::Ui) + 44.0 } else { 34.0 };
            let b = rect(x - bw, y, bw, 30.0);
            let c = if on { DARK_TEXT } else { T1 };
            g.fill_round(b, 8.0, if on { ACCENT } else { hexa(0xFFFFFF, if hv == Hit::GridTree { 0.12 } else { 0.06 }) });
            g.icon('\u{E8B7}', Font::IconSmall, b.left + 17.0, y + 15.0, c);
            if wide {
                g.text(label, Font::Ui, rect(b.left + 32.0, y, bw - 36.0, 30.0), c, Align::Left);
            }
            reg.push((b, Hit::GridTree));
            x -= bw + 10.0;
        }
        let text = if shown < all { format!("{shown} {} {all} {}", tx("von", "of"), files(all)) } else { format!("{all} {}", files(all)) };
        if x - left > g.measure(&text, Font::Small) {
            g.text(&text, Font::Small, rect(left + 2.0, y, x - left, 30.0), T2, Align::Left);
        }
    }

    fn draw_doc_bar(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect, bottom: f32) {
        let hv = self.ui.hover;
        let text = matches!(self.doc, Some(Doc::Text(_)));
        let pdf = matches!(self.doc, Some(Doc::Pdf(_)));
        let model = matches!(self.doc, Some(Doc::Model(_)));
        let mut items: Vec<(char, Hit, bool)> = Vec::new();
        if model {
            items.push(('\u{E71F}', Hit::ModelSmaller, false));
            items.push(('\u{E8A3}', Hit::ModelLarger, false));
            items.push(('\u{E72C}', Hit::ModelReset, false));
            items.push(('\u{E7AD}', Hit::ModelSpin, self.s.model_spin));
        }
        if pdf {
            items.push(('\u{E71F}', Hit::PdfSmaller, false));
            items.push(('\u{E8A3}', Hit::PdfLarger, false));
            items.push(('\u{E9A6}', Hit::PdfFit, matches!(&self.doc, Some(Doc::Pdf(v)) if (v.zoom - 1.0).abs() < 1e-3)));
        }
        if text {
            items.push(('\u{E71F}', Hit::TextSmaller, false));
            items.push(('\u{E8A3}', Hit::TextLarger, false));
            items.push(('\u{E751}', Hit::TextWrap, self.s.text_wrap));
            items.push(('\u{E8C8}', Hit::TextCopy, false));
        }
        items.push(('\u{E8A7}', Hit::OpenExternal, false));
        let width = items.len() as f32 * 32.0 + 12.0 + if text || pdf || model { 9.0 } else { 0.0 };
        let x0 = area.left + (gfx::rw(&area) - width) / 2.0;
        let y0 = bottom - 16.0 - 42.0;
        let r = rect(x0, y0, width, 42.0);
        g.shadow(r, 12.0, 0.8);
        g.fill_round(r, 12.0, GLASS);
        g.stroke_round(r, 12.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let mut x = x0 + 6.0;
        for (i, (glyph, hit, on)) in items.into_iter().enumerate() {
            if (text && i == 4) || (pdf && i == 3) || (model && i == 4) {
                g.fill(rect(x + 4.0, y0 + 12.0, 1.0, 18.0), STROKE);
                x += 9.0;
            }
            let br = rect(x, y0 + 5.0, 32.0, 32.0);
            if hv == hit {
                g.fill_round(br, 7.0, HOVER);
            }
            if on {
                g.fill_round(br, 7.0, hexa(0xFFFFFF, 0.13));
            }
            g.icon(glyph, Font::IconSmall, x + 16.0, y0 + 21.0, T1);
            reg.push((br, hit));
            x += 32.0;
        }
    }



    /// The song: cover, title, and its text beside them; whether something still moves.
    fn draw_song(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect) -> bool {
        let cover = self.cover.as_ref();
        // backdrop: the cover blown up from a tiny copy is a free, smooth blur
        if let Some(c) = cover {
            if let Some(b) = &c.blur {
                g.draw_bitmap(b, gfx::inset(&area, -60.0), 0.75, D2D1_INTERPOLATION_MODE_LINEAR);
                g.fill(area, hexa(0x000000, 0.42));
            }
        } else {
            g.fill(area, self.bg());
        }
        let whole = area;
        let mut moving = false;
        // with its text: cover and title keep the left, a narrow window shows the text alone
        let words = self.lyrics_shown();
        let mut area = area;
        if words {
            let wide = gfx::rw(&whole) >= 820.0;
            let left = if wide { whole.left + gfx::rw(&whole) * 0.52 } else { whole.left + 28.0 };
            let r = rect(left, whole.top + TOP_H, (whole.right - 28.0 - left).min(720.0), gfx::rh(&whole) - TOP_H - ISLAND_H - 28.0);
            moving = self.draw_lyrics(g, reg, r);
            if !wide {
                return moving;
            }
            area.right = left - 24.0;
        }
        let cover = self.cover.as_ref();
        let (aw, ah) = (gfx::rw(&area), gfx::rh(&area));
        if words {
            // one below the other
            let side = (ah * 0.42).clamp(120.0, 380.0).min(aw - 80.0);
            let x = area.left + (aw - side) / 2.0;
            let y = area.top + (ah - side) / 2.0 - ISLAND_H * 0.45 - 40.0;
            self.draw_song_card(g, rect(x, y, side, side), rect(area.left + 32.0, y + side + 22.0, aw - 64.0, 90.0), true);
            return moving;
        }
        let side = (ah * 0.36).clamp(120.0, 300.0).min(aw * 0.34);
        let text_w = (aw * 0.42).min(460.0);
        let total = side + 28.0 + text_w;
        let x0 = area.left + (aw - total) / 2.0;
        let y0 = area.top + (ah - side) / 2.0 - ISLAND_H * 0.45;
        let _ = cover;
        let mid = y0 + side / 2.0;
        self.draw_song_card(g, rect(x0, y0, side, side), rect(x0 + side + 28.0, mid - 46.0, text_w, 90.0), false);
        moving
    }

    /// The cover in `cr`, title and data in `tr` (`centred`: below it).
    fn draw_song_card(&self, g: &mut Gfx, cr: Rect, tr: Rect, centred: bool) {
        let cover = self.cover.as_ref();
        g.shadow(cr, 12.0, 1.6);
        match cover.and_then(|c| c.bmp.as_ref().map(|b| (b, c.w, c.h))) {
            Some((b, w, h)) => {
                g.push_round(cr, 12.0);
                g.draw_bitmap_src(b, cr, cover_src(w, h, &cr), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
                g.pop_layer();
            }
            None => {
                g.fill_round(cr, 12.0, hex(0x262A36));
                g.icon('\u{E8D6}', Font::IconBig, (cr.left + cr.right) / 2.0, (cr.top + cr.bottom) / 2.0, T2);
            }
        }
        let (tx0, text_w) = (tr.left, gfx::rw(&tr));
        let align = if centred { Align::Center } else { Align::Left };
        let p = &self.play;
        let title = if !p.title.is_empty() { p.title.clone() } else { self.cur.as_ref().map(|c| c.name.clone()).unwrap_or_default() };
        let mid = tr.top + 46.0;
        g.text(&title, Font::Big, rect(tx0, mid - 46.0, text_w, 32.0), T1, align);
        let mut line = p.artist.clone();
        if !p.album.is_empty() {
            if !line.is_empty() {
                line.push_str(" · ");
            }
            line.push_str(&p.album);
        }
        if !p.year.is_empty() {
            line.push_str(&format!(" ({})", p.year));
        }
        g.text(&line, Font::Ui, rect(tx0, mid - 14.0, text_w, 22.0), T2, align);
        // pills: format, quality, position in the folder
        let mut pills: Vec<String> = Vec::new();
        if let Some(t) = p.tracks.iter().find(|t| t.kind == "audio" && t.selected) {
            let codec = t.codec.split(' ').next().unwrap_or("").to_ascii_uppercase();
            if !codec.is_empty() {
                pills.push(codec);
            }
            if t.samplerate > 0 {
                pills.push(format!("{} kHz", util::dec(t.samplerate as f64 / 1000.0, if t.samplerate % 1000 == 0 { 0 } else { 1 })));
            }
            if t.channels > 0 {
                pills.push(channels(t.channels));
            }
        }
        let songs: Vec<usize> = (0..self.list.len()).filter(|&i| self.list[i].kind == Kind::Audio).collect();
        if songs.len() > 1 {
            if let Some(pos) = songs.iter().position(|&i| i == self.idx) {
                pills.push(format!("{} {} / {}", tx("Titel", "Track"), pos + 1, songs.len()));
            }
        }
        let all: f32 = pills.iter().map(|s| g.measure(s, Font::SmallSemi) + 20.0).sum::<f32>() - 6.0;
        let mut x = if centred { tx0 + ((text_w - all) / 2.0).max(0.0) } else { tx0 };
        for s in pills {
            let w = g.measure(&s, Font::SmallSemi) + 14.0;
            let r = rect(x, mid + 16.0, w, 22.0);
            g.fill_round(r, 6.0, hexa(0xFFFFFF, 0.10));
            g.text(&s, Font::SmallSemi, r, T1, Align::Center);
            x += w + 6.0;
        }
    }

    fn draw_failed(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect) {
        let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
        // as wide as there is room for; a narrow one goes without the sign and wraps its heading
        let w = (gfx::rw(&area) - 24.0).clamp(140.0, 440.0);
        let narrow = w < 340.0;
        let (side, tl) = if narrow { (16.0, 16.0) } else { (24.0, 80.0) };
        let tw = w - tl - if narrow { 16.0 } else { 20.0 };
        let title = tx("Kann nicht angezeigt werden", "Cannot be shown");
        let title_h = if narrow { g.measure_wrap(title, Font::Title, tw).ceil() } else { 24.0 };
        let title_y = if narrow { 16.0 } else { 24.0 };
        let msg_y = title_y + title_h + if narrow { 32.0 } else { 36.0 };
        let button = self.cur.as_ref().is_some_and(|c| c.url.is_none());
        let below = if button { 60.0 } else { 24.0 };
        let room = gfx::rh(&area) - TOP_H - 16.0 - msg_y - below;
        let msg_h = g.measure_wrap(&self.fail_msg, Font::Ui, w - 2.0 * side).ceil().min(room.max(20.0));
        let h = (msg_y + msg_h + below).max(if narrow { 0.0 } else { 168.0 });
        let r = rect(cx - w / 2.0, (cy - 8.0 - h / 2.0).max(area.top + TOP_H + 4.0), w, h);
        g.fill_round(r, 12.0, CARD);
        g.stroke_round(r, 12.0, STROKE, 1.0);
        if narrow {
            g.text_wrap(title, Font::Title, rect(r.left + tl, r.top + title_y, tw, title_h), T1);
        } else {
            g.circle(r.left + 44.0, r.top + 46.0, 22.0, RED.with_a(0.2));
            g.icon('\u{E783}', Font::IconBig, r.left + 44.0, r.top + 46.0, hex(0xFF8A8E));
            g.text(title, Font::Title, rect(r.left + tl, r.top + title_y, tw, title_h), T1, Align::Left);
        }
        let name = self.cur.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        g.text(&name, Font::Small, rect(r.left + tl, r.top + title_y + title_h + 2.0, tw, 18.0), T2, Align::Left);
        g.text_wrap(&self.fail_msg, Font::Ui, rect(r.left + side, r.top + msg_y, w - 2.0 * side, msg_h), T2);
        // the program Windows has for it may still open it
        if button {
            let t = tx("Mit Standard-App öffnen", "Open with the default app");
            let bw = (g.measure(t, Font::UiSemi) + 32.0).min(w - 32.0);
            let br = rect(r.right - if narrow { 16.0 } else { 20.0 } - bw, r.bottom - 48.0, bw, 32.0);
            g.fill_round(br, 8.0, if self.ui.hover == Hit::OpenExternal { hexa(0xFFFFFF, 0.16) } else { hexa(0xFFFFFF, 0.09) });
            g.stroke_round(br, 8.0, STROKE, 1.0);
            g.text(t, Font::UiSemi, br, T1, Align::Center);
            reg.push((br, Hit::OpenExternal));
        }
    }

    // ============================================================ chrome (fades)

    fn draw_chrome(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32, now: f64) {
        let area = self.view_area();
        let content = !matches!(self.mode, Mode::Start);
        if content {
            g.fill_vgrad(rect(0.0, 0.0, w, 72.0), hexa(0, 0.62), hexa(0, 0.0));
        }
        self.draw_top(g, reg, w);
        match self.mode {
            Mode::Player if !self.play.still => self.draw_island(g, reg, area, h),
            Mode::Picture | Mode::Svg | Mode::Player | Mode::Failed | Mode::Doc => {
                let strip = self.strip_visible();
                if strip {
                    self.draw_strip(g, reg, area, h);
                }
                let preview = matches!(self.doc, Some(Doc::Preview(_)));
                if self.mode == Mode::Doc {
                    if !preview {
                        self.draw_doc_bar(g, reg, area, h - if strip { STRIP_H } else { 0.0 });
                    }
                } else if self.mode != Mode::Failed {
                    self.draw_picture_bar(g, reg, area, h - if strip { STRIP_H } else { 0.0 });
                }
                // over Windows' preview the clicks go to the document
                if self.list.len() > 1 && !(self.mode == Mode::Doc && preview) {
                    let y = (area.top + area.bottom) / 2.0 - 32.0;
                    for (x, glyph, hit) in [(area.left + 14.0, '\u{E76B}', Hit::Prev), (area.right - 56.0, '\u{E76C}', Hit::Next)] {
                        let r = rect(x, y, 42.0, 64.0);
                        let hov = self.ui.hover == hit;
                        g.fill_round(r, 10.0, hexa(0, if hov { 0.6 } else { 0.38 }));
                        g.stroke_round(r, 10.0, STROKE, 1.0);
                        g.icon(glyph, Font::Icon, x + 21.0, y + 32.0, T1);
                        reg.push((r, hit));
                    }
                }
            }
            Mode::Start => {}
        }
        let clip = self.clip_range().is_some();
        if clip {
            let label = tx("Ausschnitt speichern …", "Save this piece …");
            let bw = g.measure(label, Font::Ui) + 50.0;
            let b = rect(area.left + (gfx::rw(&area) - bw) / 2.0, h - 18.0 - ISLAND_H - 10.0 - 36.0, bw, 36.0);
            let hov = self.ui.hover == Hit::Clip;
            g.shadow(b, 10.0, 0.8);
            g.fill_round(b, 10.0, GLASS2);
            if hov {
                g.fill_round(b, 10.0, HOVER);
            }
            g.stroke_round(b, 10.0, STROKE, 1.0);
            g.icon('\u{E8C6}', Font::Icon, b.left + 22.0, b.top + 18.0, AMP);
            g.text(label, Font::Ui, rect(b.left + 38.0, b.top, bw - 44.0, 36.0), T1, Align::Left);
            reg.push((b, Hit::Clip));
        }
        if content && self.culling() {
            let low = match self.mode {
                Mode::Player if !self.play.still => 18.0 + ISLAND_H,
                Mode::Failed => 8.0,
                _ => 16.0 + 42.0,
            };
            let strip = if self.strip_visible() { STRIP_H } else { 0.0 };
            self.draw_cull(g, reg, area, h - strip - low - 10.0 - if clip { 46.0 } else { 0.0 });
        }
        let _ = now;
    }

    fn draw_top(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32) {
        reg.push((rect(0.0, 0.0, w, TOP_H), Hit::Caption));
        // window buttons
        let hv = self.ui.hover;
        let mut x = w;
        let buttons: Vec<(char, Hit)> = if self.fullscreen {
            vec![('\u{E8BB}', Hit::Close), ('\u{E73F}', Hit::Fullscreen)]
        } else {
            let max = if unsafe { IsZoomed(self.hwnd).as_bool() } { '\u{E923}' } else { '\u{E922}' };
            vec![('\u{E8BB}', Hit::Close), (max, Hit::Max), ('\u{E921}', Hit::Min)]
        };
        for (glyph, hit) in buttons {
            x -= 46.0;
            let r = rect(x, 0.0, 46.0, TOP_H);
            if hv == hit {
                g.fill(r, if hit == Hit::Close { CLOSE_RED } else { HOVER });
            }
            g.icon(glyph, Font::IconSmall, x + 23.0, TOP_H / 2.0, T1);
            reg.push((r, hit));
        }
        x -= 8.0;
        let mut tools: Vec<(char, Hit, bool)> = vec![('\u{E713}', Hit::Settings, self.ui.settings)];
        if self.mode != Mode::Start {
            tools.push(('\u{E946}', Hit::Info, self.s.info_panel));
            if self.list.len() > 1 {
                tools.push(('\u{E80A}', Hit::GridClose, self.grid.is_some()));
            }
        }
        if self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Preview(_))) {
            tools.push(('\u{E8A7}', Hit::OpenExternal, false));
        }
        tools.push(('\u{E8E5}', Hit::Open, false));
        let upd = self.update_available().is_some();
        for (glyph, hit, on) in tools {
            x -= 34.0;
            icon_button(g, reg, rect(x, 5.0, 30.0, 30.0), glyph, hit, hv, on, true);
            if hit == Hit::Settings && upd {
                // a new version: a dot on the gear, as in the other Gimbo apps
                g.circle(x + 24.0, 10.0, 4.5, hex(0x15171D));
                g.circle(x + 24.0, 10.0, 3.2, ACCENT);
            }
        }
        // name and facts
        let left = 14.0;
        let avail = x - left - 12.0;
        let (name, meta) = self.title_texts();
        let nw = g.measure(&name, Font::UiSemi).min(avail * 0.62);
        g.text(&name, Font::UiSemi, rect(left, 0.0, nw + 2.0, TOP_H), T1, Align::Left);
        if !meta.is_empty() && avail - nw > 60.0 {
            let meta = format!("  ·  {meta}");
            g.text(&meta, Font::Small, rect(left + nw, 0.0, avail - nw, TOP_H), T2, Align::Left);
            let bx = left + nw + g.measure(&meta, Font::Small) + 10.0;
            if self.hdr_shown && bx + 36.0 < left + avail {
                let b = rect(bx, TOP_H / 2.0 - 8.0, 34.0, 16.0);
                g.fill_round(b, 4.0, hexa(0xFFFFFF, 0.14));
                g.text("HDR", Font::Caps, b, T1, Align::Center);
            }
        }
    }

    fn title_texts(&self) -> (String, String) {
        let Some(c) = &self.cur else { return ("Gimbo Viewer".into(), String::new()) };
        let mut parts: Vec<String> = Vec::new();
        if self.list.len() > 1 {
            parts.push(format!("{} / {}", self.idx + 1, self.list.len()));
        }
        match self.mode {
            Mode::Picture => {
                if let Some(p) = self.cur_pic() {
                    if p.full_w > 0 {
                        parts.push(format!("{} × {}", p.full_w, p.full_h));
                    }
                }
            }
            Mode::Svg => {
                if let Some(s) = &self.svg {
                    parts.push(format!("SVG {:.0} × {:.0}", s.w, s.h));
                }
            }
            Mode::Doc => match &self.doc {
                Some(Doc::Text(t)) => {
                    parts.push(t.kind.to_string());
                    let n = t.line_count();
                    parts.push(format!("{n} {}", if n == 1 { tx("Zeile", "line") } else { tx("Zeilen", "lines") }));
                }
                Some(Doc::Font(f)) => parts.push(format!("{} {}", f.faces.len(), if f.faces.len() == 1 { tx("Schnitt", "style") } else { tx("Schnitte", "styles") })),
                Some(Doc::Preview(_)) => parts.push(util::ext_lower(&c.path).to_ascii_uppercase()),
                // (still being opened: how many pages it has is not known)
                Some(Doc::Pdf(v)) if v.pdf.pages == 0 => parts.push("PDF".into()),
                Some(Doc::Pdf(v)) => parts.push(format!("{} {} / {}", tx("Seite", "Page"), v.current + 1, v.pdf.pages)),
                Some(Doc::Model(m)) => {
                    parts.push(m.mesh.format.to_string());
                    parts.push(format!("{} {}", crate::details::group_digits(m.mesh.tris() as u64), tx("Dreiecke", "triangles")));
                }
                Some(Doc::Busy(_)) | None => {}
            },
            Mode::Player => {
                if self.play.dw > 0 && self.play.has_video {
                    parts.push(format!("{} × {}", self.play.dw, self.play.dh));
                }
                if let Some(t) = self.play.tracks.iter().find(|t| t.kind == "video" && t.selected && !t.albumart) {
                    let mut codec = t.codec.split(&[' ', '/', '('][..]).next().unwrap_or("").to_string();
                    if codec.eq_ignore_ascii_case("hevc") {
                        codec = "HEVC".into();
                    }
                    if !codec.is_empty() && !self.play.still {
                        let hdr = matches!(self.play.gamma.as_str(), "pq" | "hlg");
                        parts.push(if hdr { format!("{} HDR", codec.to_ascii_uppercase()) } else { codec.to_ascii_uppercase() });
                    }
                }
            }
            _ => {}
        }
        if c.size > 0 {
            parts.push(util::fmt_bytes(c.size));
        }
        let mut name = if c.url.is_some() && !self.play.title.is_empty() { self.play.title.clone() } else { c.name.clone() };
        if let Some((arc, dir)) = &self.archive {
            if let Ok(rel) = c.path.strip_prefix(dir) {
                name = format!("{} › {}", util::file_name(arc), rel.to_string_lossy());
            }
        }
        (name, parts.join("  ·  "))
    }

    fn draw_island(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect, h: f32) {
        let aw = gfx::rw(&area);
        let iw = (aw * 0.86).min(760.0).max(300.0).min(aw - 16.0);
        let x = area.left + (aw - iw) / 2.0;
        let y = h - 18.0 - ISLAND_H;
        let r = rect(x, y, iw, ISLAND_H);
        g.shadow(r, 14.0, 1.0);
        g.fill_round(r, 14.0, GLASS);
        g.stroke_round(r, 14.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let p = &self.play;
        let hv = self.ui.hover;

        // seek bar
        let seek = rect(x + 14.0, y + 8.0, iw - 28.0, 18.0);
        self.ui.seek_rect = seek;
        let live = p.duration <= 0.0;
        let cy = (seek.top + seek.bottom) / 2.0;
        let active = hv == Hit::Seek || self.ui.drag == Drag::Seek;
        let th = if active { 5.0 } else { 4.0 };
        let rail = rect(seek.left, cy - th / 2.0, gfx::rw(&seek), th);
        g.fill_round(rail, th / 2.0, hexa(0xFFFFFF, 0.16));
        if !live {
            let frac = |t: f64| ((t / p.duration).clamp(0.0, 1.0)) as f32;
            let buf = frac(p.cache_time.max(p.time));
            let done = frac(p.time);
            if buf > done {
                g.fill_round(rect(seek.left, rail.top, gfx::rw(&seek) * buf, th), th / 2.0, hexa(0xFFFFFF, 0.26));
            }
            g.fill_round(rect(seek.left, rail.top, (gfx::rw(&seek) * done).max(th), th), th / 2.0, ACCENT);
            // A–B loop: the stretch that repeats, with its two ends
            if let (Some(a), b) = p.ab {
                let xa = seek.left + gfx::rw(&seek) * frac(a);
                let xb = b.map(|b| seek.left + gfx::rw(&seek) * frac(b)).unwrap_or(xa);
                if xb > xa {
                    g.fill(rect(xa, rail.top - 1.0, xb - xa, th + 2.0), AMP.with_a(0.55));
                }
                for x in [Some(xa), b.map(|_| xb)].into_iter().flatten() {
                    g.fill_round(rect(x - 1.5, cy - 7.0, 3.0, 14.0), 1.5, AMP);
                }
            }
            for (t, _) in &p.chapters {
                if *t > 0.5 {
                    let cxp = seek.left + gfx::rw(&seek) * frac(*t);
                    g.fill(rect(cxp - 1.0, rail.top, 2.0, th), hexa(0, 0.55));
                }
            }
            let kx = seek.left + gfx::rw(&seek) * done;
            g.circle(kx, cy, if active { 7.5 } else { 6.5 }, hex(0xFFFFFF));
            reg.push((rect(seek.left - 6.0, seek.top - 4.0, gfx::rw(&seek) + 12.0, gfx::rh(&seek) + 6.0), Hit::Seek));
            self.ui.painted_time = (p.time as u64, (gfx::rw(&seek) * done * 2.0) as i32);
        }

        // buttons row
        let by = y + 30.0;
        let mut bx = x + 10.0;
        let has_list = self.list.iter().filter(|e| e.kind.is_av()).count() > 1;
        icon_button(g, reg, rect(bx, by + 3.0, 32.0, 32.0), '\u{E892}', Hit::Prev, hv, false, has_list);
        bx += 36.0;
        let pr = rect(bx, by + 1.0, 36.0, 36.0);
        g.circle(bx + 18.0, by + 19.0, 18.0, if hv == Hit::PlayPause { hex(0xFFFFFF) } else { LIGHT });
        let glyph = if p.eof { '\u{E72C}' } else if p.paused { '\u{E768}' } else { '\u{E769}' };
        g.icon(glyph, Font::Icon, bx + 18.0 + if p.paused && !p.eof { 1.0 } else { 0.0 }, by + 19.0, DARK_TEXT);
        reg.push((pr, Hit::PlayPause));
        bx += 40.0;
        icon_button(g, reg, rect(bx, by + 3.0, 32.0, 32.0), '\u{E893}', Hit::Next, hv, false, has_list);
        bx += 40.0;
        let now_s = if !p.loaded { String::new() } else if live { tx("LIVE", "LIVE").to_string() } else { util::fmt_time(p.time) };
        let tw = g.measure(&now_s, Font::UiSemi);
        let total = format!(" / {}", util::fmt_time(p.duration));
        let total_w = if live { 0.0 } else { g.measure(&total, Font::Ui) };

        // right side, from the right edge; in a narrow island what does not fit beside the time
        // is left out (speed, loop, tracks, then the volume bar: they are in the menu and on keys)
        // (room taken as for the longest time this file shows: the buttons do not come and go
        // while it plays)
        let tw_room = if live { tw } else { tw.max(g.measure(&util::fmt_time(p.duration), Font::UiSemi)) + 4.0 };
        let left_end = bx + tw_room + total_w + 8.0;
        let fits = |rx: f32, w: f32| rx - w >= left_end;
        let mut rx = x + iw - 10.0;
        rx -= 32.0;
        icon_button(g, reg, rect(rx, by + 3.0, 32.0, 32.0), if self.fullscreen { '\u{E73F}' } else { '\u{E740}' }, Hit::Fullscreen, hv, false, true);
        // the time, with its length when there is room for it
        let show_total = !live && left_end <= rx - 32.0;
        let left_end = if show_total { left_end } else { bx + tw_room + 8.0 };
        let fits = |rx: f32, w: f32| if show_total { fits(rx, w) } else { rx - w >= left_end };
        g.text(&now_s, Font::UiSemi, rect(bx, by, tw + 2.0, 38.0), T1, Align::Left);
        if show_total {
            g.text(&total, Font::Ui, rect(bx + tw, by, total_w + 4.0, 38.0), T2, Align::Left);
        }
        // volume
        let bar = fits(rx, 96.0 + 32.0);
        if bar {
            rx -= 96.0;
        }
        if bar {
            let vr = rect(rx + 6.0, by + 12.0, 84.0, 14.0);
            self.ui.vol_rect = vr;
            let vcy = (vr.top + vr.bottom) / 2.0;
            // the bar goes to the highest volume; past 100 % it turns amber (amplified, like VLC)
            let vmax = self.s.vol_max.max(100) as f32;
            let at100 = 84.0 * 100.0 / vmax;
            g.fill_round(rect(vr.left, vcy - 2.0, 84.0, 4.0), 2.0, hexa(0xFFFFFF, 0.18));
            let vf = ((if p.muted { 0.0 } else { p.volume }) as f32 / vmax).clamp(0.0, 1.0);
            let vfw = (84.0 * vf).max(0.0);
            g.fill_round(rect(vr.left, vcy - 2.0, vfw.min(at100).max(4.0), 4.0), 2.0, T1);
            if vfw > at100 {
                g.fill_round(rect(vr.left + at100 - 2.0, vcy - 2.0, vfw - at100 + 2.0, 4.0), 2.0, AMP);
            }
            if vmax > 100.0 {
                g.fill(rect(vr.left + at100 - 0.5, vcy - 5.0, 1.0, 10.0), hexa(0xFFFFFF, 0.45));
            }
            if hv == Hit::Volume || self.ui.drag == Drag::Volume {
                g.circle(vr.left + vfw, vcy, 5.5, hex(0xFFFFFF));
            }
            reg.push((rect(vr.left - 4.0, by + 4.0, 92.0, 30.0), Hit::Volume));
        } else {
            self.ui.vol_rect = rect(0.0, 0.0, 0.0, 0.0);
        }
        // (M still mutes where there is no room for it)
        if fits(rx, 32.0) {
            rx -= 32.0;
            icon_button(g, reg, rect(rx, by + 3.0, 32.0, 32.0), vol_icon(p.volume, p.muted), Hit::Mute, hv, false, true);
        }
        let audio_tracks = p.tracks.iter().filter(|t| t.kind == "audio").count();
        let subs = p.tracks.iter().filter(|t| t.kind == "sub").count();
        if audio_tracks > 0 && fits(rx, 36.0) {
            rx -= 36.0;
            icon_button(g, reg, rect(rx, by + 3.0, 32.0, 32.0), '\u{E8D6}', Hit::AudioTrack, hv, false, true);
        }
        if subs > 0 && fits(rx, 36.0) {
            rx -= 36.0;
            let on = p.tracks.iter().any(|t| t.kind == "sub" && t.selected);
            icon_button(g, reg, rect(rx, by + 3.0, 32.0, 32.0), '\u{E7F0}', Hit::Subs, hv, on, true);
        }
        if p.loop_file && fits(rx, 36.0) {
            rx -= 36.0;
            icon_button(g, reg, rect(rx, by + 3.0, 32.0, 32.0), '\u{E8ED}', Hit::Loop, hv, true, true);
        }
        // speed pill: always there, shows the value when it is not 1×
        let sp = if (p.speed - 1.0).abs() < 1e-3 { "1×".to_string() } else { format!("{}×", trim_num(p.speed)) };
        let sw = g.measure(&sp, Font::SmallSemi) + 14.0;
        if fits(rx, sw + 6.0) {
            rx -= sw + 6.0;
            let sr = rect(rx, by + 8.0, sw, 22.0);
            let changed = (p.speed - 1.0).abs() > 1e-3;
            g.fill_round(sr, 6.0, if hv == Hit::Speed { hexa(0xFFFFFF, 0.16) } else { hexa(0xFFFFFF, if changed { 0.12 } else { 0.06 }) });
            g.text(&sp, Font::SmallSemi, sr, if changed { T1 } else { T2 }, Align::Center);
            reg.push((sr, Hit::Speed));
        }

        // hover bubble over the seek bar: picture, time and chapter
        if !live && (hv == Hit::Seek || self.ui.drag == Drag::Seek) {
            let frac = ((self.ui.mx - seek.left) / gfx::rw(&seek)).clamp(0.0, 1.0);
            let t = frac as f64 * self.play.duration;
            let pictures = self.want_seek_picture(t);
            let p = &self.play;
            let ts = util::fmt_time(t);
            let ch = self.chapter_at(t).map(str::to_string);
            let w1 = g.measure(&ts, Font::UiSemi);
            let w2 = ch.as_ref().map(|c| g.measure(c, Font::Small)).unwrap_or(0.0);
            // the picture of this file, even while the next one is on its way
            let seek_path = self.seek_path();
            let pic = pictures.then(|| self.seek_bmp.as_ref().filter(|(path, _, _)| seek_path.as_ref() == Some(path))).flatten();
            let (pw, ph) = if pictures {
                let pw = 192.0f32;
                (pw, (pw * p.dh as f32 / p.dw as f32).clamp(48.0, 192.0))
            } else {
                (0.0, 0.0)
            };
            let bw = w1.max(w2).max(pw) + if pictures { 8.0 } else { 20.0 };
            let text_h = if ch.is_some() { 44.0 } else { 28.0 };
            let bh = text_h + if pictures { ph + 4.0 } else { 0.0 };
            let bx = util::clamp(self.ui.mx - bw / 2.0, area.left + 8.0, area.right - bw - 8.0);
            let br = rect(bx, y - bh - 10.0, bw, bh);
            g.shadow(br, 8.0, 0.8);
            g.fill_round(br, 8.0, GLASS2);
            let mut ty = br.top;
            if pictures {
                let pr = rect(bx + (bw - pw) / 2.0, br.top + 4.0, pw, ph);
                g.fill_round(pr, 5.0, hexa(0, 0.5));
                if let Some((_, _, b)) = pic {
                    g.draw_bitmap(b, pr, 1.0, D2D1_INTERPOLATION_MODE_LINEAR);
                }
                ty = pr.bottom;
            }
            g.stroke_round(br, 8.0, STROKE, 1.0);
            g.text(&ts, Font::UiSemi, rect(bx, ty + 4.0, bw, 20.0), T1, Align::Center);
            if let Some(c) = ch {
                g.text(&c, Font::Small, rect(bx + 6.0, ty + 22.0, bw - 12.0, 18.0), T2, Align::Center);
            }
        }
    }

    fn draw_picture_bar(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect, bottom: f32) {
        let hv = self.ui.hover;
        let zoom = if self.mode == Mode::Player { String::from("—") } else { format!("{:.0} %", self.zoom_percent()) };
        let items: Vec<(Option<char>, Hit, bool)> = vec![
            (Some('\u{E71F}'), Hit::ZoomOut, false),
            (None, Hit::ZoomLabel, false),
            (Some('\u{E8A3}'), Hit::ZoomIn, false),
            (Some('|'), Hit::None, false),
            (Some('\u{E9A6}'), Hit::Fit, self.fit),
            (Some('1'), Hit::Actual, (self.t_scale * self.dpi_scale() - 1.0).abs() < 1e-3 && !self.fit),
            (Some('|'), Hit::None, false),
            (Some('\u{E7AD}'), Hit::Rotate, false),
            (Some('\u{E8AB}'), Hit::Flip, self.flip),
            (Some('|'), Hit::None, false),
            (Some('\u{E786}'), Hit::StripToggle, self.s.filmstrip),
            (Some('\u{E74D}'), Hit::Delete, false),
        ];
        let mut items = items;
        if self.live.is_some() || self.live_playing() {
            items.insert(0, (Some('|'), Hit::None, false));
            items.insert(0, (Some('\u{E768}'), Hit::Live, self.live_playing()));
        }
        let width_of = |items: &[(Option<char>, Hit, bool)]| {
            items
                .iter()
                .map(|(g, h, _)| match (g, h) {
                    (Some('|'), _) => 9.0,
                    (None, _) => 58.0,
                    _ => 32.0,
                })
                .sum::<f32>()
                + 12.0
        };
        // narrow (a small window, comparing beside the info panel): the less used buttons go
        // first, so the bar stays inside its half (they are in the menu and on their keys)
        for drop in [Hit::Flip, Hit::Actual, Hit::StripToggle, Hit::Delete, Hit::Rotate] {
            if width_of(&items) <= gfx::rw(&area) - 8.0 {
                break;
            }
            items.retain(|(_, h, _)| *h != drop);
            // no dividers left next to each other or at an end
            let mut kept: Vec<(Option<char>, Hit, bool)> = Vec::new();
            for it in items.drain(..) {
                if it.0 == Some('|') && kept.last().is_none_or(|l| l.0 == Some('|')) {
                    continue;
                }
                kept.push(it);
            }
            while kept.last().is_some_and(|l| l.0 == Some('|')) {
                kept.pop();
            }
            items = kept;
        }
        let width = width_of(&items);
        let x0 = (area.left + (gfx::rw(&area) - width) / 2.0).max(area.left + 4.0);
        let y0 = bottom - 16.0 - 42.0;
        let r = rect(x0, y0, width, 42.0);
        g.shadow(r, 12.0, 0.8);
        g.fill_round(r, 12.0, GLASS);
        g.stroke_round(r, 12.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let mut x = x0 + 6.0;
        let still_mpv = self.mode == Mode::Player;
        for (glyph, hit, on) in items {
            match glyph {
                Some('|') => {
                    g.fill(rect(x + 4.0, y0 + 12.0, 1.0, 18.0), STROKE);
                    x += 9.0;
                }
                None => {
                    let lr = rect(x, y0 + 5.0, 58.0, 32.0);
                    if hv == hit {
                        g.fill_round(lr, 7.0, HOVER);
                    }
                    g.text(&zoom, Font::SmallSemi, lr, T1, Align::Center);
                    reg.push((lr, hit));
                    x += 58.0;
                }
                Some('1') => {
                    let br = rect(x, y0 + 5.0, 32.0, 32.0);
                    if hv == hit {
                        g.fill_round(br, 7.0, HOVER);
                    }
                    if on {
                        g.fill_round(br, 7.0, hexa(0xFFFFFF, 0.13));
                    }
                    g.text("1:1", Font::SmallSemi, br, if still_mpv { T3 } else { T1 }, Align::Center);
                    if !still_mpv {
                        reg.push((br, hit));
                    }
                    x += 32.0;
                }
                Some(c) => {
                    let enabled = !(still_mpv && matches!(hit, Hit::ZoomIn | Hit::ZoomOut | Hit::Fit | Hit::Flip));
                    icon_button(g, reg, rect(x, y0 + 5.0, 32.0, 32.0), c, hit, hv, on, enabled);
                    x += 32.0;
                }
            }
        }
    }

    fn draw_strip(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect, h: f32) {
        let top = h - STRIP_H;
        g.fill_vgrad(rect(area.left, top - 20.0, gfx::rw(&area), STRIP_H + 20.0), hexa(0, 0.0), hexa(0, 0.78));
        let (tw, th, gap) = (64.0f32, 44.0f32, 6.0f32);
        let (cw, ch) = (76.0f32, 52.0f32);
        let n = self.list.len();
        let fit_count = (((gfx::rw(&area) - 40.0 - cw) / (tw + gap)) as usize).max(0);
        let side = (fit_count / 2).min(n.saturating_sub(1));
        let (before, after) = if self.s.wrap_around && n > 2 * side + 1 {
            (side, side)
        } else {
            let b = side.min(self.idx);
            let a = side.min(n - 1 - self.idx);
            (b, a)
        };
        let cy = top + STRIP_H / 2.0 + 4.0;
        let cx = (area.left + area.right) / 2.0;
        let size_px = (96.0 * g.scale) as u32;
        let mut slots: Vec<(usize, Rect, bool)> = Vec::new();
        for k in 0..=(before + after) {
            let d = k as i64 - before as i64;
            let i = (self.idx as i64 + d).rem_euclid(n as i64) as usize;
            let cur = d == 0;
            let x = if cur {
                cx - cw / 2.0
            } else if d < 0 {
                cx - cw / 2.0 - gap + d as f32 * (tw + gap) + 0.0
            } else {
                cx + cw / 2.0 + gap + (d - 1) as f32 * (tw + gap)
            };
            let r = if cur { rect(x, cy - ch / 2.0, cw, ch) } else { rect(x, cy - th / 2.0, tw, th) };
            slots.push((i, r, cur));
        }
        for (i, r, cur) in slots {
            let e = self.list[i].clone();
            let hov = self.ui.hover == Hit::Strip(i);
            let mark = self.mark_of(&e.path);
            let alpha = if mark == Some(false) { 0.3 } else if cur || hov { 1.0 } else { 0.62 };
            g.fill_round(r, 5.0, hexa(0x262A34, alpha));
            if let Some((b, bw, bh)) = self.thumb(&e.path, size_px) {
                g.push_round(r, 5.0);
                g.draw_bitmap_src(&b, r, cover_src(bw, bh, &r), alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
                g.pop_layer();
            } else {
                let glyph = kind_glyph(e.kind);
                g.icon(glyph, Font::IconSmall, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, T3);
            }
            if e.kind == Kind::Video {
                g.circle(r.left + 11.0, r.bottom - 11.0, 7.5, hexa(0, 0.6));
                g.icon('\u{E768}', Font::IconSmall, r.left + 11.5, r.bottom - 11.0, hexa(0xFFFFFF, 0.95));
            }
            if let Some(k) = mark {
                crate::sheet::badge(g, r.right - 9.0, r.top + 9.0, 7.5, k);
            }
            if cur {
                g.stroke_round(gfx::inset(&r, -2.5), 7.0, hex(0xFFFFFF), 2.0);
            }
            reg.push((r, Hit::Strip(i)));
        }
    }

    // ============================================================ info panel

    fn draw_info(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32) {
        let pw = self.info_w().min(w * 0.5);
        let r = rect(self.info_left(), 0.0, pw, h);
        if !self.info_pinned() {
            // slid in at the edge: lies over the picture
            g.shadow(r, 0.0, 1.2);
        }
        g.fill(r, hex(0x101217));
        g.fill(rect(r.left, 0.0, 1.0, h), STROKE);
        reg.push((rect(r.left, TOP_H, pw, h - TOP_H), Hit::Swallow));
        let x = r.left + 18.0;
        let cw = pw - 36.0;
        let Some(c) = self.cur.clone() else { return };
        let scroll = self.ui.info_scroll;
        let top = TOP_H + 12.0;
        let mut y = top - scroll;
        let clip = rect(r.left + 1.0, TOP_H, pw - 1.0, h - TOP_H);
        g.push_clip(clip);
        let mut vals: Vec<String> = Vec::new();
        g.text(&c.name, Font::UiSemi, rect(x, y, cw, 20.0), T1, Align::Left);
        y += 20.0;
        let folder = c.path.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if c.url.is_none() {
            g.text(&folder, Font::Small, rect(x, y, cw, 18.0), T2, Align::Left);
            y += 20.0;
        }
        let mut sections: Vec<(&str, Vec<(String, String)>)> = Vec::new();
        let mut hist = None;
        let mut place = None;
        let date = if c.mtime > 0 { crate::decode::fmt_filetime(c.mtime) } else { String::new() };
        match self.mode {
            Mode::Picture => {
                if let Some(p) = self.cur_pic() {
                    let mut rows = vec![];
                    if p.full_w > 0 {
                        let mp = p.full_w as f64 * p.full_h as f64 / 1e6;
                        rows.push((tx("Größe", "Size").to_string(), format!("{} × {} ({} MP)", p.full_w, p.full_h, util::dec(mp, 1))));
                    }
                    let fmt = p.meta.as_ref().map(|m| m.format.clone()).unwrap_or_default();
                    rows.push((tx("Datei", "File").to_string(), [util::fmt_bytes(c.size), fmt].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ")));
                    if let Some(m) = &p.meta {
                        let mut col = Vec::new();
                        if m.bits > 0 {
                            col.push(format!("{} bit", m.bits));
                        }
                        col.push(if m.profile.is_empty() { "sRGB".to_string() } else { m.profile.clone() });
                        if !p.opaque {
                            col.push(tx("Transparenz", "transparency").to_string());
                        }
                        rows.push((tx("Farbe", "Colour").to_string(), col.join(" · ")));
                    }
                    if !date.is_empty() {
                        rows.push((tx("Geändert", "Modified").to_string(), date.clone()));
                    }
                    rows.push((tx("Geladen in", "Loaded in").to_string(), format!("{} ms", util::dec(p.ms as f64, 0))));
                    sections.push((tx("BILD", "PICTURE"), rows));
                    if let Some(m) = &p.meta {
                        let mut cap = vec![];
                        for (k, v) in [
                            (tx("Kamera", "Camera"), &m.camera),
                            (tx("Objektiv", "Lens"), &m.lens),
                            (tx("Belichtung", "Exposure"), &m.exposure),
                        ] {
                            if !v.is_empty() {
                                cap.push((k.to_string(), v.clone()));
                            }
                        }
                        let fi: Vec<String> = [m.focal.clone(), m.iso.clone()].into_iter().filter(|s| !s.is_empty()).collect();
                        if !fi.is_empty() {
                            cap.push((tx("Brennweite", "Focal").to_string(), fi.join(" · ")));
                        }
                        if !m.taken.is_empty() {
                            cap.push((tx("Aufgenommen", "Taken").to_string(), m.taken.clone()));
                        }
                        if !cap.is_empty() {
                            sections.push((tx("AUFNAHME", "CAPTURE"), cap));
                        }
                    }
                    hist = p.hist.clone();
                    place = p.meta.as_ref().and_then(|m| m.gps);
                }
            }
            Mode::Svg => {
                if let Some(s) = &self.svg {
                    sections.push((
                        tx("BILD", "PICTURE"),
                        vec![
                            (tx("Größe", "Size").into(), format!("{:.0} × {:.0}", s.w, s.h)),
                            (tx("Datei", "File").into(), format!("{} · SVG", util::fmt_bytes(c.size))),
                            (tx("Geändert", "Modified").into(), date.clone()),
                        ],
                    ));
                }
            }
            Mode::Player => {
                let p = &self.play;
                if let Some(t) = p.tracks.iter().find(|t| t.kind == "video" && t.selected && !t.albumart) {
                    let mut rows = vec![(tx("Auflösung", "Resolution").to_string(), format!("{} × {}", p.dw, p.dh))];
                    rows.push(("Codec".into(), t.codec.clone()));
                    if p.fps > 0.0 {
                        rows.push((tx("Bildrate", "Frame rate").into(), format!("{} fps", util::dec(p.fps, if p.fps.fract().abs() < 0.01 { 0 } else { 3 }))));
                    }
                    if !p.gamma.is_empty() {
                        let hdr = match p.gamma.as_str() {
                            "pq" => "HDR10 (PQ)",
                            "hlg" => "HLG",
                            _ => "SDR",
                        };
                        rows.push(("HDR".into(), hdr.into()));
                    }
                    let dec = if p.hwdec.is_empty() || p.hwdec == "no" { tx("Prozessor (Software)", "Processor (software)").to_string() } else { format!("{} ({})", tx("Grafikkarte", "Graphics card"), p.hwdec) };
                    rows.push((tx("Dekodierung", "Decoding").into(), dec));
                    if p.vbitrate > 0.0 {
                        rows.push(("Bitrate".into(), format!("{} Mbit/s", util::dec(p.vbitrate / 1e6, 1))));
                    }
                    sections.push(("VIDEO", rows));
                }
                if let Some(t) = p.tracks.iter().find(|t| t.kind == "audio" && t.selected) {
                    let mut rows = vec![("Codec".to_string(), t.codec.clone())];
                    if t.channels > 0 {
                        rows.push((tx("Kanäle", "Channels").into(), channels(t.channels)));
                    }
                    if t.samplerate > 0 {
                        rows.push((tx("Abtastrate", "Sample rate").into(), format!("{} kHz", util::dec(t.samplerate as f64 / 1000.0, 1))));
                    }
                    if p.abitrate > 0.0 {
                        rows.push(("Bitrate".into(), format!("{:.0} kbit/s", p.abitrate / 1000.0)));
                    }
                    if !t.lang.is_empty() {
                        rows.push((tx("Sprache", "Language").into(), lang_name(&t.lang)));
                    }
                    sections.push(("AUDIO", rows));
                }
                let mut rows = vec![];
                if p.duration > 0.0 {
                    rows.push((tx("Dauer", "Duration").to_string(), util::fmt_time(p.duration)));
                }
                if c.size > 0 {
                    rows.push((tx("Größe", "Size").into(), util::fmt_bytes(c.size)));
                }
                if !p.fmt.is_empty() {
                    rows.push(("Container".into(), p.fmt.to_ascii_uppercase()));
                }
                if !p.chapters.is_empty() {
                    rows.push((tx("Kapitel", "Chapters").into(), p.chapters.len().to_string()));
                }
                let subs = p.tracks.iter().filter(|t| t.kind == "sub").count();
                if subs > 0 {
                    rows.push((tx("Untertitel", "Subtitles").into(), subs.to_string()));
                }
                if !date.is_empty() {
                    rows.push((tx("Geändert", "Modified").into(), date.clone()));
                }
                sections.push((tx("DATEI", "FILE"), rows));
            }
            Mode::Doc => {
                let mut rows: Vec<(String, String)> = Vec::new();
                match &self.doc {
                    Some(Doc::Text(t)) => {
                        rows.push((tx("Art", "Kind").into(), t.kind.into()));
                        rows.push((tx("Zeilen", "Lines").into(), format!("{}{}", t.line_count(), if t.cut { tx(" (gekürzt)", " (cut)") } else { "" })));
                        rows.push((tx("Kodierung", "Encoding").into(), t.encoding.into()));
                    }
                    Some(Doc::Font(f)) => {
                        rows.push((tx("Familie", "Family").into(), f.faces[0].0.clone()));
                        rows.push((tx("Schnitte", "Styles").into(), f.faces.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(", ")));
                        rows.push(("Version".into(), f.version.clone()));
                        rows.push((tx("Gestaltung", "Design").into(), f.designer.clone()));
                        rows.push(("Copyright".into(), f.copyright.clone()));
                    }
                    Some(Doc::Pdf(v)) => {
                        if v.pdf.pages > 0 {
                            rows.push((tx("Seiten", "Pages").into(), v.pdf.pages.to_string()));
                        }
                        if let Some((w, h)) = v.pdf.sizes.get(v.current as usize) {
                            rows.push((tx("Seitengröße", "Page size").into(), paper(*w, *h)));
                        }
                        rows.push((tx("Anzeige", "Shown by").into(), tx("PDF-Engine von Windows", "Windows' PDF engine").into()));
                    }
                    Some(Doc::Preview(_)) => {
                        rows.push((tx("Art", "Kind").into(), util::ext_lower(&c.path).to_ascii_uppercase()));
                        rows.push((tx("Anzeige", "Shown by").into(), tx("Vorschau von Windows", "Windows preview").into()));
                    }
                    Some(Doc::Model(m)) => {
                        rows.push((tx("Format", "Format").into(), m.mesh.format.into()));
                        rows.push((tx("Dreiecke", "Triangles").into(), crate::details::group_digits(m.mesh.tris() as u64)));
                        rows.push((tx("Punkte", "Points").into(), crate::details::group_digits(m.mesh.points as u64)));
                        let d = m.mesh.dims;
                        rows.push((tx("Maße", "Dimensions").into(), format!("{} × {} × {}", num3(d[0]), num3(d[1]), num3(d[2]))));
                    }
                    Some(Doc::Busy(_)) | None => {}
                }
                rows.push((tx("Größe", "Size").into(), util::fmt_bytes(c.size)));
                if !date.is_empty() {
                    rows.push((tx("Geändert", "Modified").into(), date.clone()));
                }
                sections.push((tx("DOKUMENT", "DOCUMENT"), rows));
            }
            _ => {}
        }
        for (head, rows) in sections {
            y += 14.0;
            g.text(head, Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
            y += 20.0;
            for (k, v) in rows {
                y = self.info_row(g, reg, &mut vals, x, y, cw, 96.0, &k, &v);
            }
        }
        if let Some((lat, lon)) = place {
            y += 14.0;
            g.text(tx("ORT", "PLACE"), Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
            y += 20.0;
            let ns = if lat >= 0.0 { "N" } else { "S" };
            let ew = if lon >= 0.0 { tx("O", "E") } else { "W" };
            let coords = format!("{}° {ns}, {}° {ew}", util::dec(lat.abs(), 5), util::dec(lon.abs(), 5));
            y = self.info_row(g, reg, &mut vals, x, y, cw, 0.0, "", &coords);
            let link = tx("Auf der Karte zeigen ↗", "Show on the map ↗");
            let lw = g.measure(link, Font::Small) + 16.0;
            let lr = rect(x - 8.0, y, lw, 26.0);
            if self.ui.hover == Hit::MapLink {
                g.fill_round(lr, 6.0, HOVER);
            }
            g.text(link, Font::Small, rect(x, y, lw, 26.0), ACCENT, Align::Left);
            if lr.top >= TOP_H {
                reg.push((lr, Hit::MapLink));
            }
            y += 28.0;
        }
        if let Some(hs) = hist {
            y += 14.0;
            g.text(tx("HISTOGRAMM", "HISTOGRAM"), Font::Caps, rect(x, y, cw, 16.0), T3, Align::Left);
            y += 22.0;
            let hh = 64.0f32;
            let box_r = rect(x, y, cw, hh);
            g.fill_round(gfx::inset(&box_r, -4.0), 6.0, hexa(0xFFFFFF, 0.03));
            let colors = [hexa(0xFF6B6B, 0.55), hexa(0x6BE38A, 0.5), hexa(0x6B9BFF, 0.55)];
            let max = hs.iter().skip(1).flat_map(|c| c.iter()).copied().max().unwrap_or(1).max(1) as f32;
            let bw = cw / 64.0;
            for (ci, col) in colors.iter().enumerate() {
                for (i, v) in hs[ci + 1].iter().enumerate() {
                    let vh = (*v as f32 / max).sqrt() * hh;
                    g.fill(rect(x + i as f32 * bw, y + hh - vh, bw + 0.3, vh), *col);
                }
            }
            for (i, v) in hs[0].iter().enumerate() {
                let vh = (*v as f32 / max).sqrt() * hh;
                g.fill(rect(x + i as f32 * bw, y + hh - vh, bw + 0.3, 1.5), hexa(0xFFFFFF, 0.7));
            }
            y += hh + 4.0;
        }
        // ---- all details, folded in or out
        y += 18.0;
        let head = rect(x - 8.0, y, cw + 16.0, 30.0);
        if self.ui.hover == Hit::InfoAll {
            g.fill_round(head, 6.0, HOVER);
        }
        g.text(tx("ALLE DETAILS", "ALL DETAILS"), Font::Caps, rect(x, y, cw, 30.0), T2, Align::Left);
        g.icon(if self.s.info_all { '\u{E70D}' } else { '\u{E76C}' }, Font::IconSmall, x + cw - 10.0, y + 15.0, T2);
        if head.top >= TOP_H {
            reg.push((head, Hit::InfoAll));
        }
        y += 34.0;
        if self.s.info_all {
            y = self.draw_all_details(g, reg, &mut vals, &c, x, y, cw);
        }
        g.pop_clip();
        self.ui.info_vals = vals;
        self.ui.info_max_scroll = (y + scroll + 16.0 - h).max(0.0);
        if self.ui.info_scroll > self.ui.info_max_scroll {
            self.ui.info_scroll = self.ui.info_max_scroll;
        }
        let view = h - TOP_H;
        self.scrollbar(g, reg, 1, r.right, TOP_H, view, view + self.ui.info_max_scroll, self.ui.info_scroll);
    }

    /// One "name: value" row; long values wrap. A click copies the value.
    #[allow(clippy::too_many_arguments)]
    fn info_row(&self, g: &mut Gfx, reg: &mut Reg, vals: &mut Vec<String>, x: f32, y: f32, cw: f32, kw: f32, k: &str, v: &str) -> f32 {
        if v.is_empty() {
            return y;
        }
        let vx = if kw > 0.0 { x + kw + 2.0 } else { x };
        let vw = cw - (vx - x);
        let kh = if k.is_empty() { 0.0 } else { g.measure_wrap(k, Font::Small, kw) };
        let vh = g.measure_wrap(v, Font::Small, vw).min(16.0 * 6.0);
        let rh = kh.max(vh).max(17.0) + 4.0;
        let row = rect(x - 8.0, y, cw + 16.0, rh);
        let i = vals.len();
        vals.push(v.to_string());
        // only rows that can be seen take part in painting and clicking
        if row.bottom >= TOP_H && row.top <= g.size().1 {
            if self.ui.hover == Hit::InfoRow(i) {
                g.fill_round(row, 5.0, HOVER);
            }
            if !k.is_empty() {
                g.text_wrap(k, Font::Small, rect(x, y + 2.0, kw, rh), T2);
            }
            g.text_wrap(v, Font::Small, rect(vx, y + 2.0, vw, vh + 2.0), T1);
            if row.top >= TOP_H {
                reg.push((row, Hit::InfoRow(i)));
            }
        }
        y + rh
    }

    /// File data, every track with all values, tags, chapters, and what Windows knows.
    #[allow(clippy::too_many_arguments)]
    fn draw_all_details(&mut self, g: &mut Gfx, reg: &mut Reg, vals: &mut Vec<String>, c: &crate::app::Cur, x: f32, mut y: f32, cw: f32) -> f32 {
        let kw = 116.0;
        let caps = |g: &mut Gfx, y: &mut f32, t: &str| {
            *y += 10.0;
            g.text(t, Font::Caps, rect(x, *y, cw, 16.0), T3, Align::Left);
            *y += 20.0;
        };
        if c.url.is_none() {
            caps(g, &mut y, tx("DATEI", "FILE"));
            // read on a worker at most every 2 s (a file on a network drive would hold each frame up)
            let now = util::now();
            let fresh = self.file_rows.as_ref().is_some_and(|(p, t, _)| *p == c.path && now - t < 2.0);
            let asked = self.rows_asked.as_ref().is_some_and(|(p, t)| *p == c.path && now - t < 2.0);
            if !fresh && !asked {
                self.rows_asked = Some((c.path.clone(), now));
                self.read_in_background(&c.path, |p| crate::app::Read::Rows(crate::details::file_rows(p)));
            }
            let rows = self.file_rows.as_ref().filter(|(p, _, _)| *p == c.path).map(|f| f.2.clone()).unwrap_or_default();
            for (k, v) in rows {
                y = self.info_row(g, reg, vals, x, y, cw, kw, &k, &v);
            }
            // checksum on request: it reads the whole file
            let sum = self.checksum.lock().ok().and_then(|g| g.as_ref().filter(|(p, _)| *p == c.path).map(|(_, s)| s.clone()));
            match sum {
                Some(Some(s)) => y = self.info_row(g, reg, vals, x, y, cw, kw, "SHA-256", &s),
                Some(None) => y = self.info_row(g, reg, vals, x, y, cw, kw, "SHA-256", tx("wird berechnet …", "computing …")),
                None => {
                    g.text("SHA-256", Font::Small, rect(x, y + 2.0, kw, 20.0), T2, Align::Left);
                    let t = tx("Berechnen", "Compute");
                    let lw = g.measure(t, Font::Small) + 16.0;
                    let lr = rect(x + kw + 2.0 - 8.0, y, lw, 24.0);
                    if self.ui.hover == Hit::Checksum {
                        g.fill_round(lr, 6.0, HOVER);
                    }
                    g.text(t, Font::Small, rect(x + kw + 2.0, y, lw, 24.0), ACCENT, Align::Left);
                    if lr.top >= TOP_H {
                        reg.push((lr, Hit::Checksum));
                    }
                    y += 26.0;
                }
            }
        }
        if self.mode == Mode::Player {
            let tracks = self.play.track_raw.list().to_vec();
            for t in &tracks {
                let kind = t.get("type").str();
                let name = match kind.as_str() {
                    "video" if t.get("albumart").flag() => tx("COVER", "COVER"),
                    "video" => "VIDEO",
                    "audio" => "AUDIO",
                    "sub" => tx("UNTERTITEL", "SUBTITLES"),
                    _ => continue,
                };
                let sel = if t.get("selected").flag() { tx(" · AKTIV", " · ACTIVE") } else { "" };
                caps(g, &mut y, &format!("{} {} {}{sel}", tx("SPUR", "TRACK"), t.get("id").i64(), name));
                let mut rows: Vec<(String, String)> = Vec::new();
                let codec = t.get("codec").str();
                let desc = t.get("codec-desc").str();
                rows.push(("Codec".into(), if desc.is_empty() || desc == codec { codec.clone() } else { format!("{desc} ({codec})") }));
                let prof = t.get("codec-profile").str();
                if !prof.is_empty() {
                    rows.push((tx("Profil", "Profile").into(), prof));
                }
                rows.push((tx("Titel", "Title").into(), t.get("title").str()));
                let lang = t.get("lang").str();
                if !lang.is_empty() {
                    rows.push((tx("Sprache", "Language").into(), format!("{} ({lang})", lang_name(&lang))));
                }
                let (dw, dh) = (t.get("demux-w").i64(), t.get("demux-h").i64());
                if dw > 0 {
                    rows.push((tx("Auflösung", "Resolution").into(), format!("{dw} × {dh}")));
                }
                let fps = t.get("demux-fps").f64();
                if fps > 0.0 {
                    rows.push((tx("Bildrate", "Frame rate").into(), format!("{} fps", util::dec(fps, if fps.fract().abs() < 0.01 { 0 } else { 3 }))));
                }
                let chs = t.get("demux-channels").str();
                let chn = t.get("demux-channel-count").i64();
                if chn > 0 {
                    rows.push((tx("Kanäle", "Channels").into(), if chs.is_empty() { channels(chn) } else { format!("{} ({chs})", channels(chn)) }));
                }
                let sr = t.get("demux-samplerate").i64();
                if sr > 0 {
                    rows.push((tx("Abtastrate", "Sample rate").into(), format!("{} Hz", sr)));
                }
                let br = t.get("demux-bitrate").i64();
                if br > 0 {
                    rows.push(("Bitrate".into(), format!("{} kbit/s", br / 1000)));
                }
                let mut flags = Vec::new();
                if t.get("default").flag() {
                    flags.push(tx("Standard", "default"));
                }
                if t.get("forced").flag() {
                    flags.push(tx("erzwungen", "forced"));
                }
                if t.get("hearing-impaired").flag() {
                    flags.push(tx("für Hörgeschädigte", "hearing impaired"));
                }
                if t.get("visual-impaired").flag() {
                    flags.push(tx("Audiodeskription", "audio description"));
                }
                if !flags.is_empty() {
                    rows.push((tx("Merkmale", "Flags").into(), flags.join(" · ")));
                }
                rows.push((tx("Externe Datei", "External file").into(), t.get("external-filename").str()));
                for (k, v) in rows {
                    y = self.info_row(g, reg, vals, x, y, cw, kw, &k, &v);
                }
            }
            if let mpv::Node::Map(tags) = self.play.meta_raw.clone() {
                if !tags.is_empty() {
                    caps(g, &mut y, "TAGS");
                    for (k, v) in tags.iter().take(200) {
                        let v = match v {
                            mpv::Node::Str(s) => s.clone(),
                            mpv::Node::I64(i) => i.to_string(),
                            mpv::Node::F64(f) => util::dec(*f, 3),
                            mpv::Node::Flag(b) => b.to_string(),
                            _ => continue,
                        };
                        y = self.info_row(g, reg, vals, x, y, cw, kw, &k.to_lowercase(), &v);
                    }
                }
            }
            if !self.play.chapters.is_empty() {
                caps(g, &mut y, tx("KAPITEL", "CHAPTERS"));
                let chapters = self.play.chapters.clone();
                for (i, (t, title)) in chapters.iter().enumerate() {
                    let title = if title.is_empty() { format!("{} {}", tx("Kapitel", "Chapter"), i + 1) } else { title.clone() };
                    y = self.info_row(g, reg, vals, x, y, cw, 64.0, &util::fmt_time(*t), &title);
                }
            }
        }
        if c.url.is_none() {
            self.want_details();
            let props = self.details.lock().ok().and_then(|g| g.as_ref().filter(|(p, _)| *p == c.path).and_then(|(_, v)| v.as_ref()).map(|v| v.iter().map(|p| (p.group, p.name.clone(), p.value.clone())).collect::<Vec<_>>()));
            match props {
                None => {
                    y += 8.0;
                    g.text(tx("Windows-Angaben werden gelesen …", "Reading what Windows knows …"), Font::Small, rect(x, y, cw, 20.0), T3, Align::Left);
                    y += 24.0;
                }
                Some(list) => {
                    let mut last = None;
                    for (grp, k, v) in list {
                        if last != Some(grp) {
                            caps(g, &mut y, grp.title());
                            last = Some(grp);
                        }
                        y = self.info_row(g, reg, vals, x, y, cw, kw, &k, &v);
                    }
                }
            }
        }
        y
    }

    // ============================================================ start page

    /// Which recent files still exist. A worker checks them one by one (a sleeping network drive
    /// takes seconds) and again every few seconds while the start page shows, one check at a
    /// time; a path not answered yet counts as there, so one slow path hides nothing else.
    fn recent_alive(&mut self) -> Vec<bool> {
        use std::sync::atomic::Ordering;
        let paths: Vec<String> = self.recent.iter().map(|r| r.path.clone()).collect();
        let known = self.recent_alive.lock().unwrap().clone();
        let now = util::now();
        let unknown = paths.iter().any(|p| !crate::media::is_url(p) && !known.contains_key(p));
        if (unknown || now - self.recent_checked > 5.0) && !self.recent_busy.swap(true, Ordering::AcqRel) {
            self.recent_checked = now;
            let out = self.recent_alive.clone();
            let busy = self.recent_busy.clone();
            let reached = self.recent_reached.clone();
            let ask: Vec<String> = paths.iter().filter(|p| !crate::media::is_url(p)).cloned().collect();
            let hwnd = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                let repaint = || unsafe {
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(windows::Win32::Foundation::HWND(hwnd as *mut _)), None, false);
                };
                reached.lock().unwrap().clear();
                for p in ask {
                    let alive = std::path::Path::new(&p).exists();
                    // a network file there now may have its picture made
                    if alive && util::on_network(&p) {
                        reached.lock().unwrap().insert(p.clone());
                        repaint();
                    }
                    // repaint when the card changes, and once a path first answers (a network path
                    // only asks for its picture then)
                    let before = out.lock().unwrap().insert(p, alive);
                    if before != Some(alive) {
                        repaint();
                    }
                }
                busy.store(false, Ordering::Release);
            });
        }
        paths.iter().map(|p| crate::media::is_url(p) || known.get(p).copied().unwrap_or(true)).collect()
    }

    fn draw_start(&mut self, g: &mut Gfx, reg: &mut Reg) {
        let (w, h) = g.size();
        let hv = self.ui.hover;
        crate::settings::take_saved(&mut self.recent);
        let alive = self.recent_alive();
        // a network path is only asked for its picture once it answered in this check: one on a
        // NAS out of reach would hold up the one worker that makes all the pictures (filmstrip,
        // overview); a picture made before is still shown
        let reached = self.recent_reached.lock().unwrap().clone();
        let mut recent: Vec<(usize, PathBuf, String, String)> = self
            .recent
            .iter()
            .enumerate()
            .filter(|_| self.s.history)
            .filter(|(i, _)| alive.get(*i).copied().unwrap_or(false))
            .take(8)
            .map(|(i, r)| {
                let p = PathBuf::from(&r.path);
                let name = if crate::media::is_url(&r.path) { r.path.clone() } else { util::file_name(&p) };
                let sub = if r.pos > 1.0 {
                    format!("{} {}", tx("bei", "at"), util::fmt_time(r.pos))
                } else {
                    p.parent().and_then(|d| d.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
                };
                (i, p, name, sub)
            })
            .collect();
        let cw = (w * 0.62).clamp(420.0, 760.0).min(w - 32.0);
        // only whole rows: one cut off at the bottom could not be reached (the first row ends
        // 328 below the card's top, each further one 100 lower)
        let first_end = TOP_H + 8.0 + 328.0;
        let fit = if h - 8.0 < first_end { 0 } else { ((h - 8.0 - first_end) / 100.0) as usize + 1 };
        recent.truncate(fit * 4);
        let rows = recent.len().div_ceil(4) as f32;
        let ch = 232.0 + if recent.is_empty() { 0.0 } else { 26.0 + rows * 100.0 };
        let x = (w - cw) / 2.0;
        let y = ((h - ch) / 2.0).max(TOP_H + 8.0);
        let card = rect(x, y, cw, ch);
        let dragging = false;
        g.stroke_round(card, 16.0, hexa(0xFFFFFF, if dragging { 0.3 } else { 0.13 }), 1.5);
        // logo tile
        let lr = rect(w / 2.0 - 27.0, y + 28.0, 54.0, 54.0);
        draw_logo(g, lr);
        g.text(tx("Datei hierher ziehen", "Drop a file here"), Font::Title, rect(x, y + 94.0, cw, 26.0), T1, Align::Center);
        g.text(
            tx("Bilder, Videos, Musik, auch Ordner und Links", "Pictures, videos, music, also folders and links"),
            Font::Ui,
            rect(x, y + 120.0, cw, 20.0),
            T2,
            Align::Center,
        );
        // buttons
        let b1t = tx("Öffnen …", "Open …");
        let b2t = tx("Link einfügen", "Paste link");
        let b1w = g.measure(b1t, Font::UiSemi) + 50.0;
        // the keys set for it now, each part in its own cap ("Strg", "V")
        let paste = crate::keys::shown(&self.s, tx("Strg+V", "Ctrl+V"));
        let caps: Vec<(&str, f32)> = crate::keys::parts(&paste).into_iter().map(|k| (k, g.measure(k, Font::Caps) + 10.0)).collect();
        let b2w = g.measure(b2t, Font::Ui) + 28.0 + caps.iter().map(|(_, kw)| kw + 4.0).sum::<f32>();
        let bx = (w - b1w - 8.0 - b2w) / 2.0;
        let by = y + 156.0;
        let r1 = rect(bx, by, b1w, 34.0);
        g.fill_round(r1, 8.0, if hv == Hit::Open { hex(0xFFFFFF) } else { LIGHT });
        g.icon('\u{E8E5}', Font::Icon, r1.left + 18.0, by + 17.0, DARK_TEXT);
        g.text(b1t, Font::UiSemi, rect(r1.left + 32.0, by, b1w - 36.0, 34.0), DARK_TEXT, Align::Left);
        reg.push((r1, Hit::Open));
        let r2 = rect(r1.right + 8.0, by, b2w, 34.0);
        g.fill_round(r2, 8.0, if hv == Hit::Paste { hexa(0xFFFFFF, 0.12) } else { hexa(0xFFFFFF, 0.07) });
        g.stroke_round(r2, 8.0, STROKE, 1.0);
        g.text(b2t, Font::Ui, rect(r2.left + 14.0, by, b2w, 34.0), T1, Align::Left);
        let mut kx = r2.left + 14.0 + g.measure(b2t, Font::Ui) + 8.0;
        for (k, kw) in &caps {
            let kr = rect(kx, by + 8.0, *kw, 18.0);
            g.fill_round(kr, 4.0, hexa(0xFFFFFF, 0.08));
            g.text(k, Font::Caps, kr, T1, Align::Center);
            kx += kw + 4.0;
        }
        reg.push((r2, Hit::Paste));
        // recent
        if !recent.is_empty() {
            let gy = by + 58.0;
            g.text(tx("ZULETZT GEÖFFNET", "RECENTLY OPENED"), Font::Caps, rect(x + 24.0, gy, cw - 48.0, 16.0), T3, Align::Left);
            let gx = x + 24.0;
            let gw = cw - 48.0;
            let tw = (gw - 3.0 * 10.0) / 4.0;
            let size_px = (160.0 * g.scale) as u32;
            for (k, (i, p, name, sub)) in recent.iter().enumerate() {
                let col = (k % 4) as f32;
                let row = (k / 4) as f32;
                let r = rect(gx + col * (tw + 10.0), gy + 24.0 + row * 100.0, tw, 90.0);
                let hov = hv == Hit::Recent(*i);
                g.fill_round(r, 9.0, hexa(0xFFFFFF, if hov { 0.08 } else { 0.04 }));
                g.stroke_round(r, 9.0, STROKE, 1.0);
                let ir = rect(r.left, r.top, tw, 54.0);
                g.push_round(r, 9.0);
                let ask = !util::on_network(&p.to_string_lossy()) || reached.contains(&*p.to_string_lossy());
                match if ask { self.thumb(p, size_px) } else { self.thumb_made(p, size_px) } {
                    Some((b, bw, bh)) => g.draw_bitmap_src(&b, ir, cover_src(bw, bh, &ir), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC),
                    None => {
                        g.fill(ir, hex(0x20232B));
                        let glyph = match crate::media::kind_of(p) {
                            Kind::Video => '\u{E714}',
                            Kind::Audio => '\u{E8D6}',
                            Kind::Text | Kind::Doc => '\u{E8A5}',
                            Kind::Font => '\u{E8D2}',
                            _ => '\u{E91B}',
                        };
                        g.icon(glyph, Font::Icon, (ir.left + ir.right) / 2.0, (ir.top + ir.bottom) / 2.0, T3);
                    }
                }
                g.pop_layer();
                g.text(name, Font::Small, rect(r.left + 8.0, r.top + 56.0, tw - 14.0, 17.0), T1, Align::Left);
                g.text(sub, Font::Small, rect(r.left + 8.0, r.top + 71.0, tw - 14.0, 16.0), T3, Align::Left);
                reg.push((r, Hit::Recent(*i)));
                // take it out of the list
                if hov || hv == Hit::RecentRemove(*i) {
                    let xr = rect(r.right - 30.0, r.top + 6.0, 24.0, 24.0);
                    g.fill_round(xr, 12.0, if hv == Hit::RecentRemove(*i) { hexa(0x000000, 0.75) } else { hexa(0x000000, 0.5) });
                    g.icon('\u{E711}', Font::IconSmall, (xr.left + xr.right) / 2.0, (xr.top + xr.bottom) / 2.0, T1);
                    reg.push((xr, Hit::RecentRemove(*i)));
                }
            }
        }
        // keys and player state at the bottom
        let mut hint: Vec<String> = [
            (tx("Strg+O", "Ctrl+O"), tx("öffnen", "open")),
            ("F11", tx("Vollbild", "full screen")),
            ("I", tx("Info", "info")),
            ("T", tx("Filmstreifen", "film strip")),
        ]
        .iter()
        .map(|(k, what)| (crate::keys::shown(&self.s, k), what))
        .filter(|(k, _)| !k.is_empty())
        .map(|(k, what)| format!("{k} {what}"))
        .collect();
        hint.push(tx("Rechtsklick für mehr", "right-click for more").into());
        // (not over the card, where a low window has no room below it)
        if y + ch <= h - 36.0 {
            g.text(&hint.join("  ·  "), Font::Small, rect(0.0, h - 34.0, w, 20.0), T3, Align::Center);
        }
        if let MpvState::Failed(m) = &self.mpv_state {
            g.text(m, Font::Small, rect(16.0, h - 56.0, w - 32.0, 20.0), hex(0xFFB86B), Align::Center);
        }
    }

    // ============================================================ messages and overlays

    /// What a button does and its key, for the hint that shows after the pointer rests on it.
    /// (title, longer text, key)
    fn tip_for(&self, h: Hit) -> Option<(String, String, String)> {
        let t = |de: &'static str, en: &'static str, kde: &'static str, ken: &'static str| Some((tx(de, en).to_string(), String::new(), tx(kde, ken).to_string()));
        let player = self.mode == Mode::Player && !self.play.still;
        let file = |i: usize| {
            self.list.get(i).map(|e| {
                let name = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let mut facts = Vec::new();
                if e.size > 0 {
                    facts.push(util::fmt_bytes(e.size));
                }
                if e.mtime > 0 {
                    facts.push(crate::decode::fmt_filetime(e.mtime));
                }
                (name, facts.join(" · "), String::new())
            })
        };
        match h {
            Hit::Min => t("Minimieren", "Minimise", "", ""),
            Hit::Max => {
                if unsafe { IsZoomed(self.hwnd).as_bool() } {
                    t("Wiederherstellen", "Restore", "", "")
                } else {
                    t("Maximieren", "Maximise", "", "")
                }
            }
            Hit::Close => t("Schließen", "Close", "Esc", "Esc"),
            Hit::Fullscreen => {
                if self.fullscreen {
                    t("Vollbild beenden", "Leave full screen", "F11", "F11")
                } else {
                    t("Vollbild", "Full screen", "F11", "F11")
                }
            }
            Hit::Settings => t("Einstellungen", "Settings", "Strg+,", "Ctrl+,"),
            Hit::Info => t("Info-Leiste", "Info panel", "I", "I"),
            Hit::Open => t("Datei öffnen", "Open a file", "Strg+O", "Ctrl+O"),
            Hit::Paste => t("Link oder Datei einfügen", "Paste a link or file", "Strg+V", "Ctrl+V"),
            Hit::OpenExternal => t("Mit Standard-App öffnen", "Open with the default app", "", ""),
            Hit::Prev if player => t("Vorherige Datei", "Previous file", "Bild ↑", "PgUp"),
            Hit::Next if player => t("Nächste Datei", "Next file", "Bild ↓", "PgDn"),
            Hit::Prev => t("Vorherige Datei", "Previous file", "←", "←"),
            Hit::Next => t("Nächste Datei", "Next file", "→", "→"),
            Hit::PlayPause => {
                if self.play.paused || self.play.eof {
                    t("Abspielen", "Play", "Leertaste", "Space")
                } else {
                    t("Pause", "Pause", "Leertaste", "Space")
                }
            }
            Hit::Mute => {
                if self.s.muted {
                    t("Ton an", "Sound on", "M", "M")
                } else {
                    t("Ton aus", "Mute", "M", "M")
                }
            }
            Hit::Volume => Some((
                format!("{} {:.0} %", tx("Lautstärke", "Volume"), self.play.volume),
                if self.s.vol_max > 100 { tx("Über 100 % wird der Ton verstärkt", "Above 100 % the sound is amplified").to_string() } else { String::new() },
                "↑ ↓".to_string(),
            )),
            Hit::Subs => t("Untertitel", "Subtitles", "S", "S"),
            Hit::AudioTrack => t("Tonspur", "Audio track", "A", "A"),
            Hit::Speed => t("Geschwindigkeit", "Speed", "", ""),
            Hit::Loop => t("Wiederholen", "Repeat", "L", "L"),
            Hit::ZoomIn => t("Vergrößern", "Zoom in", "+", "+"),
            Hit::ZoomOut => t("Verkleinern", "Zoom out", "−", "−"),
            Hit::ZoomLabel | Hit::Actual => t("Originalgröße (1:1)", "Actual size (1:1)", "1", "1"),
            Hit::Fit => t("Einpassen", "Fit", "0", "0"),
            Hit::Rotate => Some((tx("Drehen", "Rotate").into(), {
                // (the key as set; turned off, there is none to name)
                let key = crate::keys::shown(&self.s, tx("Strg+S", "Ctrl+S"));
                if key.is_empty() { String::new() } else { format!("{key} {}", tx("speichert die Drehung in der Datei", "saves the rotation in the file")) }
            }, "R".into())),
            Hit::Flip => t("Spiegeln", "Mirror", "H", "H"),
            Hit::Delete if self.cur.as_ref().is_some_and(|c| win::no_bin(&c.path)) => t("Endgültig löschen", "Delete for good", "Entf", "Del"),
            Hit::Delete => t("In den Papierkorb", "Move to the recycle bin", "Entf", "Del"),
            Hit::Live => {
                if self.live_playing() {
                    t("Live-Foto anhalten", "Stop the live photo", "L", "L")
                } else {
                    t("Live-Foto abspielen", "Play the live photo", "L", "L")
                }
            }
            Hit::StripToggle => t("Filmstreifen", "Film strip", "T", "T"),
            Hit::Strip(i) | Hit::Grid(i) => file(i),
            Hit::Recent(i) => self.recent.get(i).map(|r| (r.path.clone(), String::new(), String::new())),
            Hit::RecentRemove(_) => t("Aus dem Verlauf entfernen", "Remove from history", "", ""),
            Hit::GridClose if self.grid.is_some() => t("Übersicht schließen", "Close the overview", "G", "G"),
            Hit::GridClose => t("Übersicht aller Dateien", "Overview of all files", "G", "G"),
            Hit::GridSmaller => t("Kleinere Kacheln", "Smaller tiles", "Strg+Mausrad", "Ctrl+wheel"),
            Hit::GridLarger => t("Größere Kacheln", "Larger tiles", "Strg+Mausrad", "Ctrl+wheel"),
            Hit::GridGroup => t("Nach Monat ordnen", "Group by month", "", ""),
            Hit::GridDupes => t("Gleiche Dateien suchen", "Find equal files", "D", "D"),
            Hit::GridOpen => t("Gewählte Datei öffnen", "Open the chosen file", "Enter", "Enter"),
            Hit::MapLink => t("Ort auf der Karte öffnen", "Open the place on a map", "", ""),
            Hit::InfoAll => t("Alle Details", "All details", "Umschalt+I", "Shift+I"),
            Hit::Checksum => t("Prüfsummen berechnen", "Compute checksums", "", ""),
            Hit::InfoRow(i) => {
                let v = self.ui.info_vals.get(i).cloned().unwrap_or_default();
                let body = if v.chars().count() > 90 { v } else { String::new() };
                Some((tx("Klick kopiert den Wert", "A click copies the value").into(), body, String::new()))
            }
            Hit::ModelSmaller => t("Verkleinern", "Zoom out", "−", "−"),
            Hit::ModelLarger => t("Vergrößern", "Zoom in", "+", "+"),
            Hit::ModelReset => t("Ansicht zurücksetzen", "Reset the view", "0", "0"),
            Hit::ModelSpin => t("Langsam drehen", "Turn slowly", "Leertaste", "Space"),
            Hit::PdfSmaller => t("Verkleinern", "Zoom out", "−", "−"),
            Hit::PdfLarger => t("Vergrößern", "Zoom in", "+", "+"),
            Hit::PdfFit => t("Seitenbreite", "Page width", "Strg+0", "Ctrl+0"),
            Hit::TextSmaller => t("Kleinere Schrift", "Smaller text", "−", "−"),
            Hit::TextLarger => t("Größere Schrift", "Larger text", "+", "+"),
            Hit::TextWrap => t("Zeilen umbrechen", "Wrap lines", "W", "W"),
            Hit::TextCopy => t("Text kopieren", "Copy the text", "Strg+C", "Ctrl+C"),
            Hit::SizeField(0) => t("Breite in Pixeln (bei 100 %)", "Width in pixels (at 100 %)", "", ""),
            Hit::SizeField(_) => t("Höhe in Pixeln (bei 100 %)", "Height in pixels (at 100 %)", "", ""),
            Hit::SizeTake => t("Jetzige Größe des Fensters übernehmen", "Use the window's present size", "", ""),
            Hit::SettingsSearch => t("Einstellung suchen", "Find a setting", "Strg+F", "Ctrl+F"),
            Hit::MenuPart(i, part) => match &self.ui.menu.as_ref()?.items.get(i)?.row {
                Row::Icons(v) => v.get(part as usize).map(|ic| (ic.label.to_string(), String::new(), ic.key.to_string())),
                Row::Step { .. } if part == 2 => t("Zurücksetzen", "Reset", "", ""),
                _ => None,
            },
            Hit::Sheet(n) => self.sheet_tip(n),
            Hit::Keep => Some((tx("Behalten", "Keep").into(), tx("Noch einmal nimmt die Markierung zurück", "Once more takes the mark back").into(), "V".into())),
            Hit::Reject => Some((tx("Aussortieren", "Sort out").into(), tx("Gelöscht wird erst nach „Fertig …“", "Nothing is deleted before “Done …”").into(), "X".into())),
            Hit::Clip => Some((tx("Ausschnitt speichern", "Save this piece").into(), tx("Als Video ohne Verlust oder als GIF", "As a film without loss or as a GIF").into(), String::new())),
            Hit::GridFind => t("Dateien suchen", "Find files", "Strg+F", "Ctrl+F"),
            Hit::GridFindClear => t("Suche leeren", "Clear the search", "Esc", "Esc"),
            Hit::GridTree => Some((tx("Unterordner einbeziehen", "Include subfolders").into(), tx("Auch beim Blättern", "For browsing too").into(), String::new())),
            Hit::CullDone => Some((tx("Aussortieren abschließen", "Finish sorting out").into(), String::new(), String::new())),
            Hit::SettingsTab(i) if self.ui.cut.contains(&h) => Some((pick(TABS[i].0).to_string(), String::new(), String::new())),
            Hit::SettingRow(i) | Hit::Setting(i) if self.ui.cut.contains(&h) => {
                let r = rows();
                let row = r.get(if matches!(h, Hit::Setting(_)) { i / 16 } else { i })?;
                Some((pick(row.label).to_string(), self.conflict_text(row, false).unwrap_or_else(|| pick(row.desc).to_string()), pick(row.key).to_string()))
            }
            _ => None,
        }
    }

    /// The hint for the button under the resting pointer: dark, rounded, with its key as a cap.
    fn draw_tip(&mut self, g: &mut Gfx, w: f32, h: f32, now: f64) {
        if !self.ui.inside || self.ui.drag != Drag::None || now - self.ui.hover_at < 0.45 || (self.ui.menu.is_some() && !matches!(self.ui.hover, Hit::MenuPart(..))) {
            return;
        }
        let hit = self.ui.hover;
        // the dimmed area around the settings closes them: no hint for that
        let Some(&(hr, _)) = self.ui.regions.iter().rev().find(|(_, k)| *k == hit) else { return };
        if hit == Hit::SettingsClose && gfx::rw(&hr) > 80.0 {
            return;
        }
        let Some((title, body, key)) = self.tip_for(hit) else { return };
        let key = crate::keys::shown(&self.s, &key);
        let pad = 10.0;
        let kw = if key.is_empty() { 0.0 } else { g.measure(&key, Font::Caps) + 10.0 };
        let tw = g.measure(&title, Font::SmallSemi);
        let max_w = 340.0f32.min(w - 16.0);
        let mut bw = (tw + if kw > 0.0 { kw + 8.0 } else { 0.0 }).min(max_w - 2.0 * pad);
        let bh = if body.is_empty() { 0.0 } else { g.measure_wrap(&body, Font::Small, max_w - 2.0 * pad) };
        if !body.is_empty() {
            bw = bw.max((g.measure(&body, Font::Small) + 2.0).min(max_w - 2.0 * pad));
        }
        let box_w = bw + 2.0 * pad;
        let box_h = 28.0 + if bh > 0.0 { bh + 4.0 } else { 0.0 };
        // below the button, or above it near the bottom; inside the window
        let cx = (hr.left + hr.right) / 2.0;
        let mut x = (cx - box_w / 2.0).clamp(8.0, (w - 8.0 - box_w).max(8.0));
        let mut y = hr.bottom + 6.0;
        if y + box_h > h - 8.0 {
            y = hr.top - 6.0 - box_h;
        }
        // rows of the settings and the info panel are wide: beside the pointer instead
        if gfx::rw(&hr) > 200.0 {
            x = (self.ui.mx + 14.0).min(w - 8.0 - box_w).max(8.0);
            y = if self.ui.my + 22.0 + box_h < h - 8.0 { self.ui.my + 22.0 } else { self.ui.my - 12.0 - box_h };
        }
        let r = rect(x, y.max(4.0), box_w, box_h);
        g.shadow(r, 8.0, 0.8);
        g.fill_round(r, 8.0, hex(0x23262F));
        g.stroke_round(r, 8.0, hexa(0xFFFFFF, 0.1), 1.0);
        let tw = tw.min(bw - if kw > 0.0 { kw + 8.0 } else { 0.0 });
        g.text(&title, Font::SmallSemi, rect(r.left + pad, r.top + 5.0, tw + 2.0, 18.0), T1, Align::Left);
        if kw > 0.0 {
            let kr = rect(r.left + pad + tw + 8.0, r.top + 5.0, kw, 18.0);
            g.fill_round(kr, 4.0, hexa(0xFFFFFF, 0.08));
            g.stroke_round(kr, 4.0, hexa(0xFFFFFF, 0.08), 1.0);
            g.text(&key, Font::Caps, kr, T2, Align::Center);
        }
        if bh > 0.0 {
            g.text_wrap(&body, Font::Small, rect(r.left + pad, r.top + 26.0, bw, bh + 2.0), T2);
        }
    }

    fn draw_osd(&mut self, g: &mut Gfx) {
        let Some((text, icon, _)) = self.ui.osd.clone() else { return };
        let area = self.view_area();
        g.alpha = self.ui.osd_fade;
        let tw = g.measure(&text, Font::UiSemi);
        let w = tw + 46.0;
        let x = (area.left + area.right - w) / 2.0;
        let r = rect(x, 54.0, w, 34.0);
        g.fill_round(r, 17.0, GLASS2);
        g.stroke_round(r, 17.0, STROKE, 1.0);
        g.icon(icon, Font::Icon, x + 20.0, 71.0, T1);
        g.text(&text, Font::UiSemi, rect(x + 34.0, 54.0, tw + 4.0, 34.0), T1, Align::Left);
        g.alpha = 1.0;
    }

    /// Where the menu and its items are; `scroll` moves the items when the window is too low for
    /// all of them. Returns the menu, the items and how far it can scroll.
    pub fn menu_layout(m: &Menu, w: f32, h: f32, scroll: f32) -> (Rect, Vec<Rect>, f32) {
        let mw = 268.0;
        let head = if m.title.is_some() { 30.0 } else { 0.0 };
        let full = 8.0 + head + m.items.iter().map(|it| it.height()).sum::<f32>() + m.seps.len() as f32 * 9.0 + 8.0;
        let mh = full.min((h - 12.0).max(80.0));
        let x = m.x.min(w - mw - 6.0).max(6.0);
        // below the pointer, else above it, else as high as fits
        let y = if m.y + mh <= h - 6.0 {
            m.y
        } else if m.y - mh >= 6.0 {
            m.y - mh
        } else {
            (h - 6.0 - mh).max(6.0)
        };
        let r = rect(x, y, mw, mh);
        let max = full - mh;
        let mut items = Vec::new();
        let mut cy = y + 8.0 + head - scroll.clamp(0.0, max);
        for (i, it) in m.items.iter().enumerate() {
            if m.seps.contains(&i) {
                cy += 9.0;
            }
            let ih = it.height();
            items.push(rect(x + 5.0, cy, mw - 10.0, ih));
            cy += ih;
        }
        (r, items, max)
    }

    fn draw_menu(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32) {
        let Some(m) = &self.ui.menu else { return };
        reg.push((rect(0.0, 0.0, w, h), Hit::Swallow));
        let (r, items, max) = Self::menu_layout(m, w, h, self.ui.menu_scroll);
        g.shadow(r, 10.0, 1.2);
        g.fill_round(r, 10.0, hex(0x1E2129));
        g.stroke_round(r, 10.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        if let Some(t) = &m.title {
            g.text(t, Font::Caps, rect(r.left + 16.0, r.top + 8.0, gfx::rw(&r) - 32.0, 24.0), T3, Align::Left);
        }
        // too low a window: the items scroll inside the menu
        let head = if m.title.is_some() { 30.0 } else { 0.0 };
        let inner = rect(r.left, r.top + 4.0 + head, gfx::rw(&r), gfx::rh(&r) - 8.0 - head);
        g.push_clip(inner);
        for (i, (it, ir)) in m.items.iter().zip(items.iter()).enumerate() {
            if m.seps.contains(&i) {
                g.fill(rect(r.left + 12.0, ir.top - 5.0, gfx::rw(&r) - 24.0, 1.0), STROKE);
            }
            let seen = ir.bottom > inner.top + 4.0 && ir.top < inner.bottom - 4.0;
            match &it.row {
                Row::Item => {}
                Row::Head => {
                    g.text(&it.label, Font::Caps, rect(ir.left + 11.0, ir.top, gfx::rw(ir) - 22.0, gfx::rh(ir)), T3, Align::Left);
                    continue;
                }
                Row::Step { value, .. } => {
                    let cy = (ir.top + ir.bottom) / 2.0;
                    g.text(&it.label, Font::Ui, rect(ir.left + 40.0, ir.top, 100.0, gfx::rh(ir)), T1, Align::Left);
                    let b = rect(ir.right - 130.0, cy - 13.0, 122.0, 26.0);
                    g.fill_round(b, 7.0, hexa(0xFFFFFF, 0.06));
                    for (part, r, s) in [
                        (0u8, rect(b.left, b.top, 28.0, 26.0), "−"),
                        (1, rect(b.right - 28.0, b.top, 28.0, 26.0), "+"),
                        (2, rect(b.left + 28.0, b.top, 66.0, 26.0), value.as_str()),
                    ] {
                        let hov = self.ui.hover == Hit::MenuPart(i, part);
                        if hov {
                            g.fill_round(r, 7.0, HOVER);
                        }
                        g.text(s, Font::Ui, r, if hov || part == 2 { T1 } else { T2 }, Align::Center);
                        if seen {
                            reg.push((r, Hit::MenuPart(i, part)));
                        }
                    }
                    continue;
                }
                Row::Icons(v) => {
                    let iw = gfx::rw(ir) / v.len().max(1) as f32;
                    for (n, ic) in v.iter().enumerate() {
                        let r = rect(ir.left + n as f32 * iw + 3.0, ir.top + 2.0, iw - 6.0, gfx::rh(ir) - 6.0);
                        let hit = Hit::MenuPart(i, n as u8);
                        let hov = ic.enabled && self.ui.hover == hit;
                        if hov {
                            g.fill_round(r, 7.0, HOVER);
                        }
                        let c = if !ic.enabled { T3.with_a(0.5) } else if ic.action == Action::Delete { RED } else { T1 };
                        g.icon(ic.icon, Font::Icon, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, c);
                        if seen {
                            reg.push((r, hit));
                        }
                    }
                    continue;
                }
            }
            let hov = self.ui.hover == Hit::MenuItem(i) && it.enabled;
            if hov {
                g.fill_round(*ir, 6.0, HOVER);
            }
            let c = if it.enabled { T1 } else { T3 };
            let cy = (ir.top + ir.bottom) / 2.0;
            let glyph = if it.checked == Some(true) { '\u{E73E}' } else { it.icon };
            if glyph != ' ' {
                g.icon(glyph, Font::Icon, ir.left + 18.0, cy, if it.checked == Some(true) { ACCENT } else if it.enabled { T2 } else { T3 });
            }
            let key = crate::keys::shown(&self.s, it.key);
            let keep = if key.is_empty() { 50.0 } else { 120.0 };
            g.text(&it.label, Font::Ui, rect(ir.left + 40.0, ir.top, gfx::rw(ir) - keep, gfx::rh(ir)), c, Align::Left);
            if !key.is_empty() {
                g.text(&key, Font::Small, rect(ir.right - 112.0, ir.top, 102.0, gfx::rh(ir)), T3, Align::Right);
            }
            if it.enabled && seen {
                reg.push((*ir, Hit::MenuItem(i)));
            }
        }
        g.pop_clip();
        if max > 0.0 {
            let full = gfx::rh(&inner) + max;
            let scroll = self.ui.menu_scroll.clamp(0.0, max);
            self.scrollbar(g, reg, 3, r.right - 2.0, inner.top, gfx::rh(&inner), full, scroll);
        } else {
            self.ui.sb[3] = (0.0, 0.0);
        }
    }

    fn settings_frame(w: f32, h: f32) -> Rect {
        let cw = (w - 48.0).min(1080.0);
        let ch = (h - 72.0).min(860.0);
        rect((w - cw) / 2.0, (h - ch) / 2.0 + 8.0, cw, ch)
    }

    /// Width of the tab column for a dialog this wide; in a narrow one only the symbols are left.
    fn settings_nav_w(fw: f32) -> f32 {
        if fw < 560.0 {
            return NAV_SMALL;
        }
        (fw * 0.24).clamp(150.0, 214.0)
    }

    fn draw_settings(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32) {
        g.fill(rect(0.0, 0.0, w, h), hexa(0, 0.5));
        reg.push((rect(0.0, 0.0, w, h), Hit::SettingsClose));
        let fr = Self::settings_frame(w, h);
        g.shadow(fr, 14.0, 1.5);
        g.fill_round(fr, 14.0, hex(0x15171D));
        g.stroke_round(fr, 14.0, STROKE, 1.0);
        reg.push((fr, Hit::SettingsPanel));
        let hv = self.ui.hover;
        // head: title, search, close
        g.icon('\u{E713}', Font::IconBig, fr.left + 34.0, fr.top + 31.0, ACCENT);
        let title = tx("Einstellungen", "Settings");
        g.text(title, Font::Title, rect(fr.left + 56.0, fr.top + 17.0, 300.0, 28.0), T1, Align::Left);
        let close = rect(fr.right - 48.0, fr.top + 14.0, 34.0, 34.0);
        icon_button(g, reg, close, '\u{E711}', Hit::SettingsClose, hv, false, true);
        let sx = fr.left + 56.0 + g.measure(title, Font::Title) + 28.0;
        let sw = (close.left - 16.0 - sx).min(300.0);
        if sw > 120.0 {
            let sr = rect(sx, fr.top + 15.0, sw, 32.0);
            let focus = self.ui.edit == 1;
            g.fill_round(sr, 7.0, hex(0x0F1116));
            g.stroke_round(sr, 7.0, if focus { ACCENT.with_a(0.7) } else if hv == Hit::SettingsSearch { hexa(0xFFFFFF, 0.18) } else { STROKE }, 1.0);
            g.icon('\u{E721}', Font::IconSmall, sr.left + 16.0, sr.top + 16.0, T3);
            let tr = rect(sr.left + 32.0, sr.top, sw - 40.0, 32.0);
            if self.ui.search.is_empty() && !focus {
                g.text(tx("Einstellung suchen (Strg+F)", "Find a setting (Ctrl+F)"), Font::Small, tr, T3, Align::Left);
            } else {
                g.text(&self.ui.search, Font::Ui, tr, T1, Align::Left);
                if focus {
                    let cx = (tr.left + g.measure(&self.ui.search, Font::Ui) + 1.0).min(tr.right);
                    g.fill(rect(cx, sr.top + 8.0, 1.5, 16.0), T1);
                }
            }
            reg.push((sr, Hit::SettingsSearch));
        }
        let top = fr.top + 62.0;
        g.fill(rect(fr.left + 1.0, top, gfx::rw(&fr) - 2.0, 1.0), STROKE);
        // tabs
        let nav_w = Self::settings_nav_w(gfx::rw(&fr));
        let searching = !self.ui.search.trim().is_empty();
        let rows = rows();
        let mut ty = top + 12.0;
        // in a low window the tabs move closer together, so all of them stay inside
        let step = ((fr.bottom - ty - 8.0) / TABS.len() as f32).clamp(16.0, 38.0);
        let th = step - 2.0;
        for (i, (name, glyph)) in TABS.iter().enumerate() {
            let tr = rect(fr.left + 10.0, ty, nav_w - 20.0, th);
            let on = i == self.ui.settings_tab && !searching;
            if on {
                g.fill_round(tr, 7.0, hex(0x2A3142));
                g.fill_round(rect(tr.left, tr.top + (th - 16.0) / 2.0, 3.0, 16.0), 1.5, ACCENT);
            } else if hv == Hit::SettingsTab(i) {
                g.fill_round(tr, 7.0, HOVER);
            }
            g.icon(*glyph, Font::IconSmall, tr.left + 20.0, tr.top + th / 2.0, if on { T1 } else { T2 });
            reg.push((tr, Hit::SettingsTab(i)));
            ty += step;
            if nav_w == NAV_SMALL {
                self.ui.cut.push(Hit::SettingsTab(i));
                continue;
            }
            let n = rows.iter().filter(|r| r.tab == i).count();
            g.text(pick(*name), Font::Ui, rect(tr.left + 38.0, tr.top, gfx::rw(&tr) - 38.0 - if n > 0 { 24.0 } else { 6.0 }, th), if on { T1 } else { T2 }, Align::Left);
            if n > 0 {
                g.text(&n.to_string(), Font::Small, rect(tr.right - 28.0, tr.top, 20.0, th), T3, Align::Right);
            }
        }
        g.fill(rect(fr.left + nav_w, top + 1.0, 1.0, fr.bottom - top - 2.0), STROKE);
        // the page
        let body = rect(fr.left + nav_w + 1.0, top + 1.0, fr.right - fr.left - nav_w - 2.0, fr.bottom - top - 2.0);
        g.push_clip(body);
        let first_reg = reg.len();
        let x = body.left + 22.0;
        let cw = gfx::rw(&body) - 22.0 - 24.0;
        let mut y = body.top + 6.0 - self.ui.settings_scroll;
        let tab = self.ui.settings_tab;
        if searching || tab < TAB_UPDATE {
            let shown = visible_rows(&rows, tab, &self.ui.search, &self.s);
            if shown.is_empty() {
                g.text(tx("Keine Einstellung gefunden", "No setting found"), Font::Ui, rect(x, y + 40.0, cw, 22.0), T2, Align::Center);
                y += 80.0;
            }
            let mut k = 0;
            while k < shown.len() {
                // a group: rows that follow each other with the same heading (and, searching, the same tab)
                let first = &rows[shown[k]];
                let n = shown[k..].iter().take_while(|&&i| rows[i].group == first.group && rows[i].tab == first.tab).count();
                y += if k == 0 { 4.0 } else { 16.0 };
                let head = if searching { format!("{} · {}", pick(TABS[first.tab].0), pick(first.group)) } else { pick(first.group).to_string() };
                g.text(&head, Font::UiSemi, rect(x, y, cw, 22.0), T1, Align::Left);
                y += 28.0;
                let bh: f32 = shown[k..k + n].iter().map(|&i| row_h(&rows[i])).sum();
                g.fill_round(rect(x, y, cw, bh), 8.0, hex(0x1C1F27));
                g.stroke_round(rect(x, y, cw, bh), 8.0, STROKE, 1.0);
                for (j, &i) in shown[k..k + n].iter().enumerate() {
                    if j > 0 {
                        g.fill(rect(x + 1.0, y, cw - 2.0, 1.0), hexa(0xFFFFFF, 0.06));
                    }
                    y = self.draw_setting_row(g, reg, &rows[i], i, x, y, cw, &body);
                }
                k += n;
            }
        } else if tab == TAB_UPDATE {
            y -= 14.0;
            y = self.draw_update(g, reg, x, y, cw, &body);
            y = self.draw_changelog(g, reg, x, y, cw, &body);
        } else {
            y = self.draw_about(g, x, y, cw);
        }
        y += 18.0;
        let view = gfx::rh(&body);
        let content_h = y + self.ui.settings_scroll - body.top;
        self.ui.settings_max_scroll = (content_h - view).max(0.0);
        if self.ui.settings_scroll > self.ui.settings_max_scroll {
            // jumped past the end (End key): settle there on the next frame
            self.ui.settings_scroll = self.ui.settings_max_scroll;
            self.redraw();
        }
        g.pop_clip();
        // a row scrolled half under the head or past the bottom is clickable only where it shows
        // (else it catches the clicks meant for the close button, the search or the backdrop)
        let mut k = first_reg;
        while k < reg.len() {
            let r = &mut reg[k].0;
            r.top = r.top.max(body.top);
            r.bottom = r.bottom.min(body.bottom);
            if r.bottom <= r.top {
                reg.remove(k);
            } else {
                k += 1;
            }
        }
        let scroll = self.ui.settings_scroll;
        self.scrollbar(g, reg, 0, body.right, body.top, view, content_h, scroll);
    }

    /// The caps of an action's keys: text, width, click code (0/1 its keys, 2 a new one,
    /// 4 take the recorded one away) and whether it is being recorded. `room`: what the row has
    /// for its name and them.
    fn key_caps(&self, g: &Gfx, ci: usize, room: f32) -> Vec<(String, f32, usize, bool)> {
        let list = crate::keys::keys_of(&self.s, ci);
        let rec = self.ui.key_rec.filter(|r| r.0 == ci).map(|r| r.1);
        // a key pressed that belongs to another action: its name only, the question needs the room
        let asked = self.ui.key_conflict.filter(|c| c.0 == ci);
        let press = match asked {
            Some(c) => crate::keys::label(c.2),
            None if room < 440.0 => tx("Taste …", "Key …").to_string(),
            None => tx("Taste drücken … Esc bricht ab", "Press a key … Esc cancels").to_string(),
        };
        let mut out: Vec<(String, usize, bool)> = Vec::new();
        for (k, c) in list.iter().enumerate() {
            let on = rec == Some(k);
            out.push((if on { press.clone() } else { crate::keys::label(*c) }, k, on));
        }
        if list.len() < 2 {
            let on = rec == Some(list.len());
            out.push((if on { press } else { "+".to_string() }, 2, on));
        }
        if rec.is_some_and(|r| r < list.len()) {
            out.push(("\u{00D7}".to_string(), 4, false));
        }
        if asked.is_some() {
            out.retain(|c| c.2);
        }
        out.into_iter().map(|(t, code, on)| {
            let w = (g.measure(&t, Font::Small) + 16.0).max(30.0);
            (t, w, code, on)
        }).collect()
    }

    /// The question under an action's name when the key pressed for it belongs to another one.
    /// `short`: what to press comes first, the end may be cut off.
    fn conflict_text(&self, row: &SRow, short: bool) -> Option<String> {
        let SKind::Keys(ci) = row.kind else { return None };
        let c = self.ui.key_conflict.filter(|c| c.0 == ci)?;
        let whose = format!("{} {} „{}“", crate::keys::label(c.2), tx("gehört zu", "belongs to"), pick(crate::keys::CMDS[c.3].name));
        let how = tx("Eingabe tauscht, Esc bricht ab", "Enter swaps, Esc cancels");
        Some(if short { format!("{how} · {whose}") } else { format!("{whose} · {how}") })
    }

    /// One row of the settings at `y`; returns the y below it.
    #[allow(clippy::too_many_arguments)]
    fn draw_setting_row(&mut self, g: &mut Gfx, reg: &mut Reg, row: &SRow, i: usize, x: f32, y: f32, cw: f32, body: &Rect) -> f32 {
        let s = self.s.clone();
        let hv = self.ui.hover;
        let rh = row_h(row);
        let rr = rect(x, y, cw, rh);
        let visible = rr.bottom > body.top && rr.top < body.bottom;
        let enabled = row.sub.is_none_or(|f| f(&s));
        let a = if enabled { 1.0 } else { 0.4 };
        let tx0 = x + if row.sub.is_some() { 38.0 } else { 18.0 };
        if visible {
            reg.push((rr, Hit::SettingRow(i)));
        }
        // the control on the right first: the texts get what is left
        let room = rr.right - 18.0 - 16.0 - tx0;
        // too little room for all the choices: only the one set, a click takes the next
        let mut one = false;
        // likewise the button for the present size: only its symbol
        let take = g.measure(tx("Aktuelle Größe", "Current size"), Font::Small) + 24.0;
        let small_take = room < 158.0 + take + 130.0;
        let ctrl_w = match &row.kind {
            SKind::Toggle(..) => 40.0,
            SKind::Choice(opts, get, _) => {
                let all = opts.iter().map(|o| g.measure(pick(*o), Font::Small) + 18.0).sum::<f32>() + 4.0;
                one = opts.len() > 2 && all > room - 130.0;
                if one { g.measure(pick(opts[get(&s).min(opts.len() - 1)]), Font::SmallSemi) + 44.0 } else { all }
            }
            SKind::Button(de, en, _) => g.measure(tx(de, en), Font::Ui) + 28.0,
            SKind::Keys(ci) => self.key_caps(g, *ci, room).iter().map(|c| c.1 + 6.0).sum::<f32>() + 40.0 + 14.0,
            SKind::Size => 64.0 * 2.0 + 20.0 + 10.0 + if small_take { 32.0 } else { take },
        };
        let text_w = (rr.right - 18.0 - ctrl_w - 16.0 - tx0).max(40.0);
        // a key that belongs to another action: say so under the name
        let conflict = self.conflict_text(row, false).and_then(|t| if g.measure(&t, Font::Small) > text_w { self.conflict_text(row, true) } else { Some(t) });
        let empty = pick(row.desc).is_empty() && conflict.is_none();
        let (ly, dy) = if empty { (y + rh / 2.0 - 10.0, 0.0) } else if row.sub.is_some() || matches!(row.kind, SKind::Keys(_)) { (y + 4.0, y + 23.0) } else { (y + 8.0, y + 28.0) };
        let label = pick(row.label);
        let lw = g.measure(label, Font::Ui).min(text_w);
        g.text(label, Font::Ui, rect(tx0, ly, lw + 2.0, 20.0), T1.with_a(a), Align::Left);
        let key = crate::keys::shown(&s, pick(row.key));
        if !key.is_empty() && lw + 60.0 < text_w {
            let kw = g.measure(&key, Font::Caps) + 10.0;
            let kr = rect(tx0 + lw + 8.0, ly + 1.0, kw, 18.0);
            g.fill_round(kr, 4.0, hexa(0xFFFFFF, 0.08 * a));
            g.stroke_round(kr, 4.0, hexa(0xFFFFFF, 0.08 * a), 1.0);
            g.text(&key, Font::Caps, kr, T2.with_a(a), Align::Center);
        }
        let desc = conflict.as_deref().unwrap_or(pick(row.desc));
        if !empty {
            g.text(desc, Font::Small, rect(tx0, dy, text_w, 18.0), if conflict.is_some() { hex(0xF0B45A) } else { T2.with_a(a) }, Align::Left);
        }
        if visible && (g.measure(desc, Font::Small) > text_w || g.measure(label, Font::Ui) > text_w) {
            self.ui.cut.push(Hit::SettingRow(i));
            self.ui.cut.push(Hit::Setting(i * 16));
        }
        let cy = y + rh / 2.0;
        match &row.kind {
            SKind::Toggle(get, _) => {
                toggle(g, rr.right - 58.0, cy, get(&s), enabled);
                if visible && enabled {
                    reg.push((rr, Hit::Setting(i * 16)));
                }
            }
            SKind::Choice(opts, get, _) if one => {
                let cur = get(&s).min(opts.len() - 1);
                let hit = Hit::Setting(i * 16 + (cur + 1) % opts.len());
                let r = rect(rr.right - 18.0 - ctrl_w, cy - 14.0, ctrl_w, 28.0);
                g.fill_round(r, 7.0, hexa(0xFFFFFF, if enabled && hv == hit { 0.12 } else { 0.05 } * a));
                g.stroke_round(r, 7.0, STROKE, 1.0);
                g.text(pick(opts[cur]), Font::SmallSemi, rect(r.left + 12.0, r.top, ctrl_w - 34.0, 28.0), T1.with_a(a), Align::Left);
                g.icon('\u{E76C}', Font::IconSmall, r.right - 14.0, cy, T2.with_a(a));
                if visible && enabled {
                    reg.push((r, hit));
                }
            }
            SKind::Choice(opts, get, _) => {
                let cur = get(&s);
                let widths: Vec<f32> = opts.iter().map(|o| g.measure(pick(*o), Font::Small) + 18.0).collect();
                let mut cx = rr.right - 18.0 - ctrl_w;
                let seg = rect(cx, cy - 14.0, ctrl_w, 28.0);
                g.fill_round(seg, 7.0, hexa(0xFFFFFF, 0.05 * a));
                g.stroke_round(seg, 7.0, STROKE, 1.0);
                cx += 2.0;
                for (k, o) in opts.iter().enumerate() {
                    let cr = rect(cx, cy - 12.0, widths[k], 24.0);
                    let on = k == cur;
                    if on {
                        g.fill_round(cr, 5.5, hex(0x2A3142).with_a(a));
                    } else if enabled && hv == Hit::Setting(i * 16 + k) {
                        g.fill_round(cr, 5.5, HOVER);
                    }
                    g.text(pick(*o), if on { Font::SmallSemi } else { Font::Small }, cr, if on { T1.with_a(a) } else { T2.with_a(a) }, Align::Center);
                    if visible && enabled {
                        reg.push((cr, Hit::Setting(i * 16 + k)));
                    }
                    cx += widths[k];
                }
            }
            SKind::Keys(ci) => {
                let caps = self.key_caps(g, *ci, room);
                let off = crate::keys::is_off(&s, *ci);
                let mut cx = rr.right - 18.0 - ctrl_w;
                for (text, w, code, rec) in caps {
                    let cr = rect(cx, cy - 12.0, w, 24.0);
                    let hov = hv == Hit::Setting(i * 16 + code);
                    let plus = code == 2 && !rec;
                    let fill = if rec { ACCENT.with_a(0.22) } else if hov { hexa(0xFFFFFF, 0.13) } else if plus { hexa(0xFFFFFF, 0.0) } else { hexa(0xFFFFFF, 0.06) };
                    g.fill_round(cr, 6.0, fill);
                    g.stroke_round(cr, 6.0, if rec { ACCENT } else if plus { hexa(0xFFFFFF, 0.16) } else { hexa(0xFFFFFF, 0.14) }, 1.0);
                    let tc = if plus || code == 4 { T3 } else if off { T2.with_a(0.45) } else { T1 };
                    g.text(&text, Font::Small, cr, tc, Align::Center);
                    if visible {
                        reg.push((cr, Hit::Setting(i * 16 + code)));
                    }
                    cx += w + 6.0;
                }
                // the switch is drawn from right − 58 to right − 18: clickable there
                let tr = rect(rr.right - 60.0, cy - 12.0, 44.0, 24.0);
                toggle(g, rr.right - 58.0, cy, !off, true);
                if visible {
                    reg.push((tr, Hit::Setting(i * 16 + 3)));
                }
            }
            SKind::Button(de, en, _) => {
                let t = tx(de, en);
                let br = rect(rr.right - 18.0 - ctrl_w, cy - 15.0, ctrl_w, 30.0);
                let hov = hv == Hit::Setting(i * 16);
                g.fill_round(br, 7.0, hexa(0xFFFFFF, if hov { 0.12 } else { 0.07 }));
                g.stroke_round(br, 7.0, STROKE, 1.0);
                g.text(t, Font::Ui, br, T1, Align::Center);
                if visible {
                    reg.push((br, Hit::Setting(i * 16)));
                }
            }
            SKind::Size => {
                let mut fx = rr.right - 18.0 - ctrl_w;
                for k in 0..2u8 {
                    let fr = rect(fx, cy - 14.0, 64.0, 28.0);
                    let focus = self.ui.edit == 2 + k;
                    g.fill_round(fr, 6.0, hex(0x0F1116).with_a(a));
                    g.stroke_round(fr, 6.0, if focus { ACCENT.with_a(0.7) } else if enabled && hv == Hit::SizeField(k) { hexa(0xFFFFFF, 0.18) } else { STROKE }, 1.0);
                    let v = if focus { self.ui.edit_buf.clone() } else if k == 0 { s.own_w.to_string() } else { s.own_h.to_string() };
                    g.text(&v, Font::Ui, fr, T1.with_a(a), Align::Center);
                    if focus {
                        let cx = (fr.left + gfx::rw(&fr) / 2.0 + g.measure(&v, Font::Ui) / 2.0 + 1.0).min(fr.right - 4.0);
                        g.fill(rect(cx, fr.top + 6.0, 1.5, 16.0), T1);
                    }
                    if visible && enabled {
                        reg.push((fr, Hit::SizeField(k)));
                    }
                    fx += 64.0;
                    if k == 0 {
                        g.text("×", Font::Ui, rect(fx, cy - 14.0, 20.0, 28.0), T2.with_a(a), Align::Center);
                        fx += 20.0;
                    }
                }
                fx += 10.0;
                let t = tx("Aktuelle Größe", "Current size");
                let br = rect(fx, cy - 14.0, rr.right - 18.0 - fx, 28.0);
                let hov = enabled && hv == Hit::SizeTake;
                g.fill_round(br, 7.0, hexa(0xFFFFFF, if hov { 0.12 } else { 0.07 } * a));
                g.stroke_round(br, 7.0, STROKE, 1.0);
                if small_take {
                    g.icon('\u{E9A6}', Font::IconSmall, br.left + 16.0, cy, T1.with_a(a));
                } else {
                    g.text(t, Font::Small, br, T1.with_a(a), Align::Center);
                }
                if visible && enabled {
                    reg.push((br, Hit::SizeTake));
                }
            }
        }
        y + rh
    }

    fn draw_about(&self, g: &mut Gfx, x: f32, mut y: f32, cw: f32) -> f32 {
        y += 4.0;
        draw_logo(g, rect(x, y, 56.0, 56.0));
        g.text(&format!("Gimbo Viewer {}", env!("CARGO_PKG_VERSION")), Font::Title, rect(x + 72.0, y + 4.0, cw - 72.0, 26.0), T1, Align::Left);
        g.text(tx("Bilder, Videos und Musik in einem schlanken, sehr schnellen Fenster", "Pictures, videos and music in one lean, very fast window"), Font::Small, rect(x + 72.0, y + 32.0, cw - 72.0, 18.0), T2, Align::Left);
        y += 76.0;
        let player = match &self.mpv_state {
            MpvState::Ready => tx("libmpv geladen", "libmpv loaded").to_string(),
            MpvState::Loading => tx("libmpv lädt …", "libmpv loading …").to_string(),
            MpvState::Off if !mpv::cpu_ok() => mpv::cpu_text().to_string(),
            MpvState::Off if mpv::available() => tx("libmpv bereit (lädt beim ersten Video)", "libmpv ready (loads with the first video)").to_string(),
            MpvState::Off => tx("libmpv-2.dll fehlt", "libmpv-2.dll is missing").to_string(),
            MpvState::Failed(m) => m.clone(),
        };
        let lines: [(&str, String); 4] = [
            (tx("Wiedergabe", "Playback"), player),
            (tx("Bilder", "Pictures"), tx("Windows Imaging (WIC), zune-jpeg", "Windows Imaging (WIC), zune-jpeg").to_string()),
            (tx("Lizenz", "Licence"), "GPL-3.0".to_string()),
            ("GitHub", "github.com/Hiarni/Gimbo-Viewer".to_string()),
        ];
        let bh = lines.len() as f32 * 44.0;
        g.fill_round(rect(x, y, cw, bh), 8.0, hex(0x1C1F27));
        g.stroke_round(rect(x, y, cw, bh), 8.0, STROKE, 1.0);
        for (k, (name, val)) in lines.iter().enumerate() {
            if k > 0 {
                g.fill(rect(x + 1.0, y, cw - 2.0, 1.0), hexa(0xFFFFFF, 0.06));
            }
            g.text(name, Font::Ui, rect(x + 18.0, y, 160.0, 44.0), T2, Align::Left);
            g.text(val, Font::Ui, rect(x + 180.0, y, cw - 198.0, 44.0), T1, Align::Left);
            y += 44.0;
        }
        y
    }

    /// Group "Programm-Update": version with a badge, last check, one button, what is new, the
    /// switch for the daily look.
    fn draw_update(&mut self, g: &mut Gfx, reg: &mut Reg, x: f32, mut y: f32, cw: f32, body: &Rect) -> f32 {
        use crate::update::{Status, ver_text};
        let (status, checked) = {
            let u = self.upd.lock().unwrap();
            (u.status.clone(), u.checked.max(crate::settings::past(self.s.update_checked, crate::settings::unix_now())))
        };
        y += 18.0;
        g.text(tx("Programm-Update", "Program update"), Font::UiSemi, rect(x, y, cw, 22.0), T1, Align::Left);
        y += 28.0;
        // first the height of the box
        let news_w = cw - 52.0;
        let mut news_h = 0.0;
        if let Status::Available(r) = &status {
            news_h += 30.0;
            for n in &r.news {
                news_h += g.measure_wrap(n, Font::Small, news_w) + 5.0;
            }
            if !r.signed {
                news_h += 24.0;
            }
            news_h += 8.0;
        }
        let bar_h = if matches!(status, Status::Loading { .. } | Status::Installing) { 34.0 } else { 0.0 };
        let title = format!("Gimbo Viewer {}", env!("CARGO_PKG_VERSION"));
        let tw = g.measure(&title, Font::Ui);
        let badge: Option<(String, Color, Color)> = match &status {
            Status::Current => Some((tx("Aktuell", "Up to date").into(), hexa(0xFFFFFF, 0.07), T2)),
            Status::Available(r) => Some((format!("v{} {}", ver_text(r.version), tx("verfügbar", "available")), ACCENT.with_a(0.24), T1)),
            Status::Failed(_) => Some((tx("Prüfung fehlgeschlagen", "Check failed").into(), RED.with_a(0.2), hex(0xF2A7A9))),
            Status::Checking => Some((tx("Prüfe …", "Checking …").into(), hexa(0xFFFFFF, 0.07), T2)),
            Status::Loading { .. } => Some((tx("Lädt …", "Loading …").into(), ACCENT.with_a(0.24), T1)),
            Status::Installing => Some((tx("Installiert …", "Installing …").into(), ACCENT.with_a(0.24), T1)),
            Status::Staged(r, _) => Some((format!("v{} {}", ver_text(r.version), tx("bereit", "ready")), ACCENT.with_a(0.24), T1)),
            Status::Idle => None,
        };
        let sub = match &status {
            Status::Failed(e) => e.clone(),
            Status::Staged(..) => tx("Wird beim Schließen installiert", "Installs when you close the program").into(),
            _ if checked > 0 => format!("{} {}", tx("Zuletzt geprüft:", "Last checked:"), fmt_unix(checked)),
            _ => tx("Noch nicht geprüft", "Not checked yet").into(),
        };
        let label = match &status {
            Status::Available(r) if r.signed => tx("Jetzt aktualisieren", "Update now"),
            Status::Loading { .. } => tx("Abbrechen", "Cancel"),
            _ => tx("Jetzt prüfen", "Check now"),
        };
        let bw = g.measure(label, Font::Ui) + 28.0;
        // no room beside the button: it goes below the texts, and a long error takes more lines
        let head_w = tw + badge.as_ref().map_or(0.0, |b| g.measure(&b.0, Font::SmallSemi) + 26.0);
        let below = head_w.max(g.measure(&sub, Font::Small)) + bw + 52.0 > cw;
        let sub_h = if below { g.measure_wrap(&sub, Font::Small, cw - 36.0).max(18.0) } else { 18.0 };
        let head_h = if below { 33.0 + sub_h + 10.0 + 30.0 + 14.0 } else { 64.0 };
        let mode = match self.s.update_mode {
            0 => tx("Signierte Updates laden und beim Schließen installieren", "Load signed updates, install when closing"),
            1 => tx("Einmal am Tag nachsehen und Bescheid geben", "Look once a day and let you know"),
            _ => tx("Nur mit „Jetzt prüfen“", "Only with “Check now”"),
        };
        let opts = [tx("Automatisch", "Automatic"), tx("Nur Hinweis", "Hint only"), tx("Aus", "Off")];
        let widths: Vec<f32> = opts.iter().map(|o| g.measure(o, Font::Small) + 18.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.0;
        // the same for the choice below
        let mode_below = g.measure(mode, Font::Small) + total + 52.0 > cw;
        let mode_h = if mode_below { 94.0 } else { 60.0 };
        let box_h = head_h + news_h + bar_h + mode_h;
        let bx = rect(x, y, cw, box_h);
        g.fill_round(bx, 8.0, hex(0x1C1F27));
        g.stroke_round(bx, 8.0, STROKE, 1.0);
        let visible = |r: &Rect| r.bottom > body.top && r.top < body.bottom;
        // version line
        g.text(&title, Font::Ui, rect(x + 18.0, y + 11.0, cw * 0.6, 20.0), T1, Align::Left);
        if let Some((t, bgc, fg)) = badge {
            let bw = g.measure(&t, Font::SmallSemi) + 16.0;
            let br = rect(x + 18.0 + tw + 10.0, y + 12.0, bw, 19.0);
            g.fill_round(br, 9.5, bgc);
            g.text(&t, Font::SmallSemi, br, fg, Align::Center);
        }
        if below {
            g.text_wrap(&sub, Font::Small, rect(x + 18.0, y + 33.0, cw - 36.0, sub_h), T2);
        } else {
            g.text(&sub, Font::Small, rect(x + 18.0, y + 33.0, cw - 52.0 - bw, 18.0), T2, Align::Left);
        }
        let br = if below { rect(x + 18.0, y + 43.0 + sub_h, bw, 30.0) } else { rect(x + cw - 18.0 - bw, y + 17.0, bw, 30.0) };
        let busy = matches!(status, Status::Checking | Status::Installing | Status::Staged(..));
        let hov = self.ui.hover == Hit::UpdateButton;
        let primary = matches!(&status, Status::Available(r) if r.signed);
        if primary {
            g.fill_round(br, 7.0, if hov { LIGHT } else { ACCENT });
            g.text(label, Font::Ui, br, DARK_TEXT, Align::Center);
        } else {
            g.fill_round(br, 7.0, hexa(0xFFFFFF, if hov && !busy { 0.12 } else { 0.07 }));
            g.stroke_round(br, 7.0, STROKE, 1.0);
            g.text(label, Font::Ui, br, if busy { T3 } else { T1 }, Align::Center);
        }
        if !busy && visible(&br) {
            reg.push((br, Hit::UpdateButton));
        }
        let mut yy = y + head_h;
        // what the new version brings, indented under the version line
        if let Status::Available(r) = &status {
            g.fill(rect(x + 1.0, yy, cw - 2.0, 1.0), hexa(0xFFFFFF, 0.06));
            g.text(&format!("{} {}", tx("Das ist neu in", "New in"), ver_text(r.version)), Font::SmallSemi, rect(x + 18.0, yy + 8.0, cw - 36.0, 18.0), T1, Align::Left);
            yy += 30.0;
            for n in &r.news {
                g.circle(x + 26.0, yy + 8.0, 2.0, T2);
                yy += g.text_wrap(n, Font::Small, rect(x + 34.0, yy, news_w, 200.0), T2) + 5.0;
            }
            if !r.signed {
                g.text(
                    tx("Ohne gültige Gimbo-Signatur: wird nicht installiert", "Without a valid Gimbo signature: not installed"),
                    Font::Small,
                    rect(x + 18.0, yy + 2.0, cw - 36.0, 18.0),
                    hex(0xF2A7A9),
                    Align::Left,
                );
                yy += 24.0;
            }
            yy += 8.0;
        }
        if bar_h > 0.0 {
            let (done, total) = match status {
                Status::Loading { done, total } => (done, total),
                _ => (1, 1),
            };
            let f = if total > 0 { (done as f64 / total as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
            g.text(
                &if matches!(status, Status::Installing) {
                    tx("Prüfen und installieren …", "Checking and installing …").to_string()
                } else {
                    format!("{} {} {}", util::fmt_bytes(done), tx("von", "of"), util::fmt_bytes(total))
                },
                Font::Small,
                rect(x + 18.0, yy, cw - 36.0, 16.0),
                T2,
                Align::Left,
            );
            g.text(&format!("{:.0} %", f * 100.0), Font::Small, rect(x + 18.0, yy, cw - 36.0, 16.0), T2, Align::Right);
            let track = rect(x + 18.0, yy + 21.0, cw - 36.0, 4.0);
            g.fill_round(track, 2.0, hexa(0xFFFFFF, 0.1));
            g.fill_round(rect(track.left, track.top, gfx::rw(&track) * f, 4.0), 2.0, ACCENT);
            yy += bar_h;
        }
        // how updates come: automatically, as a hint, or not at all
        g.fill(rect(x + 1.0, yy, cw - 2.0, 1.0), hexa(0xFFFFFF, 0.06));
        g.text(tx("Updates", "Updates"), Font::Ui, rect(x + 18.0, yy + 10.0, cw * 0.5, 20.0), T1, Align::Left);
        g.text(
            mode,
            Font::Small,
            rect(x + 18.0, yy + 30.0, cw - 36.0, 18.0),
            T2,
            Align::Left,
        );
        let mut sx = if mode_below { x + 18.0 } else { x + cw - 18.0 - total };
        let sy = yy + if mode_below { 54.0 } else { 16.0 };
        let seg = rect(sx, sy, total, 28.0);
        g.fill_round(seg, 7.0, hexa(0xFFFFFF, 0.05));
        g.stroke_round(seg, 7.0, STROKE, 1.0);
        sx += 2.0;
        for (k, o) in opts.iter().enumerate() {
            let cr = rect(sx, sy + 2.0, widths[k], 24.0);
            let on = k == self.s.update_mode as usize;
            if on {
                g.fill_round(cr, 5.5, hex(0x2A3142));
            } else if self.ui.hover == Hit::UpdateMode(k) {
                g.fill_round(cr, 5.5, HOVER);
            }
            g.text(o, if on { Font::SmallSemi } else { Font::Small }, cr, if on { T1 } else { T2 }, Align::Center);
            if visible(&cr) {
                reg.push((cr, Hit::UpdateMode(k)));
            }
            sx += widths[k];
        }
        y + box_h
    }

    /// Group "Änderungen": the installed version folded, earlier ones in a folded group.
    fn draw_changelog(&mut self, g: &mut Gfx, reg: &mut Reg, x: f32, mut y: f32, cw: f32, body: &Rect) -> f32 {
        if self.changelog.is_empty() {
            return y;
        }
        y += 18.0;
        g.text(tx("Änderungen", "Changes"), Font::UiSemi, rect(x, y, cw, 22.0), T1, Align::Left);
        y += 28.0;
        let n = self.changelog.len();
        let earlier = n - 1;
        let shown_earlier = if self.cl_all { earlier } else { earlier.min(5) };
        // rows: (entry index or special, indent)
        let mut rows: Vec<(i64, f32)> = vec![(0, 0.0)];
        if earlier > 0 {
            rows.push((-1, 0.0));
            if self.cl_earlier {
                for i in 1..=shown_earlier {
                    rows.push((i as i64, 14.0));
                }
                if earlier > 5 {
                    rows.push((-2, 14.0));
                }
            }
        }
        let text_w = cw - 70.0;
        // what each text takes with the gap below it, measured once for the width it is drawn at
        if self.cl_heights.0 != text_w {
            self.cl_heights = (text_w, Default::default());
        }
        for &(k, indent) in rows.iter().filter(|(k, _)| *k >= 0) {
            let i = k as usize;
            if self.cl_open.contains(&i) && !self.cl_heights.1.contains_key(&i) {
                let e = &self.changelog[i];
                let points = e.points.iter().map(|p| g.measure_wrap(p, Font::Small, text_w - indent) + 5.0);
                let fixes = e.fixes.iter().map(|(_, t)| g.measure_wrap(t, Font::Small, text_w - 90.0 - indent).max(18.0) + 6.0);
                let all = std::rc::Rc::new(points.chain(fixes).collect());
                self.cl_heights.1.insert(i, all);
            }
        }
        let entry_h = |i: usize| -> f32 {
            let texts = self.cl_heights.1.get(&i).filter(|_| self.cl_open.contains(&i));
            texts.map_or(44.0, |t| 44.0 + t.iter().sum::<f32>() + if self.changelog[i].fixes.is_empty() { 8.0 } else { 34.0 })
        };
        let heights: Vec<f32> = rows
            .iter()
            .map(|&(k, _)| match k {
                -1 | -2 => 44.0,
                i => entry_h(i as usize),
            })
            .collect();
        let total: f32 = heights.iter().sum();
        let bx = rect(x, y, cw, total);
        g.fill_round(bx, 8.0, hex(0x1C1F27));
        g.stroke_round(bx, 8.0, STROKE, 1.0);
        let mut yy = y;
        for (k, ((key, indent), h)) in rows.iter().zip(heights.iter()).enumerate() {
            if k > 0 {
                g.fill(rect(x + 1.0 + indent, yy, cw - 2.0 - indent, 1.0), hexa(0xFFFFFF, 0.06));
            }
            let head = rect(x, yy, cw, 44.0);
            let vis = head.bottom > body.top && head.top < body.bottom;
            let lx = x + 18.0 + indent;
            match *key {
                -1 => {
                    let hit = Hit::ChangelogEarlier;
                    if self.ui.hover == hit {
                        g.fill_round(gfx::inset(&head, 2.0), 6.0, HOVER);
                    }
                    g.icon(if self.cl_earlier { '\u{E70D}' } else { '\u{E76C}' }, Font::IconSmall, lx + 6.0, yy + 22.0, T2);
                    g.text(&format!("{} · {earlier}", tx("Frühere Versionen", "Earlier versions")), Font::Ui, rect(lx + 22.0, yy, cw - 60.0, 44.0), T1, Align::Left);
                    if vis {
                        reg.push((head, hit));
                    }
                }
                -2 => {
                    let t = if self.cl_all {
                        tx("Weniger anzeigen", "Show fewer").to_string()
                    } else {
                        format!("{} {}", earlier - 5, tx("ältere Versionen anzeigen", "older versions"))
                    };
                    let tw = g.measure(&t, Font::Ui) + 8.0;
                    let r = rect(lx + 22.0, yy + 10.0, tw, 24.0);
                    g.text(&t, Font::Ui, r, if self.ui.hover == Hit::ChangelogMore { T1 } else { ACCENT }, Align::Left);
                    if vis {
                        reg.push((r, Hit::ChangelogMore));
                    }
                }
                i => {
                    let i = i as usize;
                    let open = self.cl_open.contains(&i);
                    let e = &self.changelog[i];
                    let hit = Hit::ChangelogEntry(i);
                    if self.ui.hover == hit {
                        g.fill_round(gfx::inset(&rect(x + indent, yy, cw - indent, 44.0), 2.0), 6.0, HOVER);
                    }
                    g.icon(if open { '\u{E70D}' } else { '\u{E76C}' }, Font::IconSmall, lx + 6.0, yy + 22.0, T2);
                    let vw = g.measure(&e.version, Font::UiSemi);
                    g.text(&e.version, Font::UiSemi, rect(lx + 22.0, yy, vw + 4.0, 44.0), T1, Align::Left);
                    if !open {
                        if let Some(p) = e.points.first() {
                            g.text(p, Font::Small, rect(lx + 34.0 + vw, yy, cw - (lx - x) - vw - 60.0, 44.0), T3, Align::Left);
                        }
                    }
                    if vis {
                        reg.push((head, hit));
                    }
                    if open {
                        let mut py = yy + 40.0;
                        let texts = self.cl_heights.1.get(&i).cloned().unwrap_or_default();
                        let mut texts = texts.iter().copied();
                        // only what is in view is drawn
                        let seen = |py: f32, th: f32| py < body.bottom && py + th > body.top;
                        for p in &e.points {
                            let th = texts.next().unwrap_or(0.0);
                            if seen(py, th) {
                                g.circle(lx + 30.0, py + 8.0, 2.0, T2);
                                g.text_wrap(p, Font::Small, rect(lx + 38.0, py, text_w - indent, 400.0), T2);
                            }
                            py += th;
                        }
                        if !e.fixes.is_empty() {
                            py += 4.0;
                            g.text(
                                &format!("{} · {}", tx("Fehlerbehebungen", "Fixes"), e.fixes.len()),
                                Font::SmallSemi,
                                rect(lx + 22.0, py, cw, 18.0),
                                T2,
                                Align::Left,
                            );
                            py += 22.0;
                            for (area, t) in &e.fixes {
                                let th = texts.next().unwrap_or(0.0);
                                if !seen(py, th) {
                                    py += th;
                                    continue;
                                }
                                let aw = (g.measure(area, Font::SmallSemi) + 12.0).min(84.0);
                                let ar = rect(lx + 22.0, py, aw, 18.0);
                                g.fill_round(ar, 9.0, hexa(0xFFFFFF, 0.08));
                                g.text(area, Font::SmallSemi, ar, T2, Align::Center);
                                g.text_wrap(t, Font::Small, rect(lx + 112.0, py, text_w - 90.0 - indent, 400.0), T2);
                                py += th;
                            }
                        }
                    }
                }
            }
            yy += h;
        }
        y + total
    }

    fn draw_confirm(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32) {
        let Some(p) = self.ui.confirm.clone() else { return };
        g.fill(rect(0.0, 0.0, w, h), hexa(0, 0.5));
        reg.push((rect(0.0, 0.0, w, h), Hit::ConfirmNo));
        let cw = 460.0f32.min(w - 32.0);
        let r = rect((w - cw) / 2.0, (h - 214.0) / 2.0, cw, 214.0);
        g.shadow(r, 14.0, 1.5);
        g.fill_round(r, 14.0, hex(0x1A1D24));
        // tinted head, fading into the card
        g.push_round(r, 14.0);
        g.fill_vgrad(rect(r.left, r.top, cw, 92.0), RED.with_a(0.24), RED.with_a(0.0));
        g.pop_layer();
        g.stroke_round(r, 14.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let tile = rect(r.left + 22.0, r.top + 22.0, 48.0, 48.0);
        g.fill_round(tile, 12.0, RED.with_a(0.9));
        g.icon('\u{E74D}', Font::IconBig, tile.left + 24.0, tile.top + 24.0, hex(0xFFFFFF));
        let gone = win::no_bin(&p);
        g.text(if gone { tx("Endgültig löschen?", "Delete for good?") } else { tx("In den Papierkorb verschieben?", "Move to the recycle bin?") }, Font::Title, rect(r.left + 86.0, r.top + 22.0, cw - 104.0, 26.0), T1, Align::Left);
        g.text(&util::file_name(&p), Font::Ui, rect(r.left + 86.0, r.top + 48.0, cw - 104.0, 22.0), T2, Align::Left);
        g.text_wrap(
            if gone {
                tx("Auf diesem Laufwerk gibt es keinen Papierkorb, oder er ist in Windows aus. Die Datei lässt sich nicht zurückholen.", "This drive has no recycle bin, or Windows has it off. The file cannot be brought back.")
            } else {
                tx("Die Datei lässt sich aus dem Papierkorb wiederherstellen.", "The file can be restored from the recycle bin.")
            },
            Font::Ui,
            rect(r.left + 24.0, r.top + 104.0, cw - 48.0, 40.0),
            T2,
        );
        let yes = if gone { tx("Endgültig löschen", "Delete for good") } else { tx("In den Papierkorb", "Move to recycle bin") };
        let no = tx("Abbrechen", "Cancel");
        let yw = g.measure(yes, Font::UiSemi) + 30.0;
        let nw = g.measure(no, Font::Ui) + 30.0;
        let by = r.bottom - 54.0;
        let yr = rect(r.right - 22.0 - yw, by, yw, 34.0);
        let nr = rect(yr.left - 8.0 - nw, by, nw, 34.0);
        g.fill_round(yr, 8.0, if self.ui.hover == Hit::ConfirmYes { hex(0xF0565B) } else { RED });
        g.text(yes, Font::UiSemi, yr, hex(0xFFFFFF), Align::Center);
        g.fill_round(nr, 8.0, hexa(0xFFFFFF, if self.ui.hover == Hit::ConfirmNo { 0.12 } else { 0.07 }));
        g.stroke_round(nr, 8.0, STROKE, 1.0);
        g.text(no, Font::Ui, nr, T1, Align::Center);
        reg.push((yr, Hit::ConfirmYes));
        reg.push((nr, Hit::ConfirmNo));
    }

    // ============================================================ mouse

    pub fn hit_at(&self, x: f32, y: f32) -> Hit {
        self.ui.regions.iter().rev().find(|(r, _)| gfx::contains(r, x, y)).map(|(_, h)| *h).unwrap_or(Hit::None)
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) {
        let moved = (x - self.ui.mx).abs() > 0.5 || (y - self.ui.my).abs() > 0.5;
        self.ui.mx = x;
        self.ui.my = y;
        if !self.ui.tracking {
            self.ui.tracking = true;
            let mut t = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut t);
            }
        }
        self.ui.inside = true;
        if moved {
            let was_hidden = self.ui.fade < 0.99;
            self.ui.last_move = util::now();
            if was_hidden {
                self.arm_timer();
                self.redraw();
            } else {
                self.arm_timer();
            }
        }
        match self.ui.drag {
            Drag::Seek => {
                let r = self.ui.seek_rect;
                let f = ((x - r.left) / gfx::rw(&r)).clamp(0.0, 1.0) as f64;
                let t = f * self.play.duration;
                if (t - self.play.time).abs() > 0.05 {
                    self.seek_abs(t, false);
                }
            }
            Drag::Volume => self.volume_at(x),
            Drag::Band(i) => self.drag_band(i, y),
            Drag::Field => self.drag_field(x),
            Drag::Pan { y: py, moved: m, .. } if self.grid.is_some() => {
                if m || (y - py).abs() > 4.0 {
                    if let Some(gr) = &mut self.grid {
                        gr.scroll = (gr.scroll - (y - py)).clamp(0.0, gr.max);
                    }
                    self.ui.drag = Drag::Pan { x, y, moved: true };
                    self.redraw();
                }
            }
            Drag::Pan { x: px, y: py, .. } if self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Model(_))) => {
                let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
                self.model_orbit(x - px, y - py, shift);
                self.ui.drag = Drag::Pan { x, y, moved: true };
            }
            Drag::Pan { x: px, y: py, moved: m } => {
                let (dx, dy) = (x - px, y - py);
                if m || dx.abs() + dy.abs() > 3.0 {
                    let pannable = self.content_size().is_some() && !self.fit;
                    if pannable {
                        self.pan_by(dx, dy);
                        self.ui.drag = Drag::Pan { x, y, moved: true };
                    } else if !m && !self.fullscreen && !unsafe { IsZoomed(self.hwnd).as_bool() } {
                        // nothing to pan: dragging the picture moves the window
                        self.ui.drag = Drag::None;
                        win::start_window_drag(self.hwnd);
                        return;
                    }
                }
            }
            Drag::Scroll { y: sy, start } => {
                self.ui.settings_scroll = (start - (y - sy)).clamp(0.0, self.ui.settings_max_scroll);
                self.redraw();
            }
            Drag::Thumb { which, y: sy, start } => {
                let (free, max) = self.ui.sb[which as usize];
                if free > 0.0 {
                    self.set_scroll(which, start + (y - sy) * max / free);
                }
            }
            Drag::Select => {
                // past the top or bottom the text moves along
                let (_, h) = self.size();
                let text = matches!(self.doc, Some(Doc::Text(_)));
                if y < TOP_H + 6.0 {
                    self.doc_scroll_by(if text { -1.0 } else { -40.0 });
                } else if y > h - 12.0 {
                    self.doc_scroll_by(if text { 1.0 } else { 40.0 });
                }
                if let (Some(p), Some((a, _))) = (self.text_pos_at(x, y), self.ui.tsel) {
                    self.ui.tsel = Some((a, p));
                }
                self.redraw();
            }
            Drag::Crop { x: sx, y: sy } => {
                if let (Some(a), Some(b)) = (self.screen_to_pic(sx, sy), self.screen_to_pic(x, y)) {
                    self.crop = Some((a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)));
                    self.redraw();
                }
            }
            _ => {}
        }
        // the magnifier follows the mouse
        if moved && self.s.loupe && self.mode == Mode::Picture && alt_held() {
            self.redraw();
        }
        self.edge_peek(x, y);
        let h = self.hit_at(x, y);
        if h != self.ui.hover {
            self.ui.hover = h;
            self.ui.hover_at = util::now();
            if self.tip_for(h).is_some() {
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), crate::app::TIMER_TIP, 480, None);
                }
            }
            self.redraw();
        } else if h == Hit::Seek {
            self.redraw();
        }
        self.update_cursor();
    }

    pub fn on_mouse_leave(&mut self) {
        self.ui.tracking = false;
        self.ui.inside = false;
        self.peek_off_window();
        if self.ui.hover != Hit::None {
            self.ui.hover = Hit::None;
        }
        self.arm_timer();
        self.redraw();
    }

    /// Off the window (not only onto its resize border): the panel at the edge goes too. Called
    /// when the mouse leaves the inside and when it leaves the border.
    pub fn peek_off_window(&mut self) {
        if self.ui.info_peek && !win::cursor_in_window(self.hwnd) {
            self.ui.info_peek = false;
            self.arm_timer();
            self.redraw();
        }
    }

    pub fn on_lbutton_down(&mut self, x: f32, y: f32) {
        self.on_mouse_move(x, y);
        let h = self.hit_at(x, y);
        self.ui.pressed = h;
        self.ui.down = true;
        // a click hides the hint until the pointer moves to something else
        self.ui.hover_at = f64::INFINITY;
        // a click beside a text field ends typing in it
        if self.ui.edit != 0 && !matches!(h, Hit::SettingsSearch | Hit::SizeField(_)) {
            self.commit_edit();
        }
        if h != Hit::GridFind {
            self.end_finding();
        }
        unsafe {
            SetCapture(self.hwnd);
        }
        match h {
            Hit::Seek if self.play.duration > 0.0 => {
                self.ui.drag = Drag::Seek;
                let r = self.ui.seek_rect;
                let f = ((x - r.left) / gfx::rw(&r)).clamp(0.0, 1.0) as f64;
                self.seek_abs(f * self.play.duration, false);
            }
            Hit::Volume => {
                self.ui.drag = Drag::Volume;
                self.volume_at(x);
            }
            Hit::SettingsPanel => {
                self.ui.drag = Drag::Scroll { y, start: self.ui.settings_scroll };
            }
            Hit::ScrollThumb(w) => {
                self.ui.drag = Drag::Thumb { which: w, y, start: self.scroll_of(w) };
            }
            Hit::ScrollTrack(w) => self.scroll_page(w, y),
            Hit::Sheet(n) => self.sheet_down(n, x, y),
            Hit::GridFind => {
                if let Some(gr) = &mut self.grid {
                    gr.finding = true;
                    gr.find.mouse(x, false);
                    self.ui.drag = Drag::Field;
                    self.redraw();
                }
            }
            // between the tiles of the overview: it is moved, not the hidden picture or text
            Hit::None if self.grid.is_some() => self.ui.drag = Drag::Pan { x, y, moved: false },
            Hit::None if self.crop_mode && self.mode == Mode::Picture => {
                self.ui.drag = Drag::Crop { x, y };
                self.crop = None;
            }
            Hit::None if self.mode == Mode::Doc && self.sel_starts_at(x, y) => {
                let third = util::now() - self.ui.last_dbl < unsafe { GetDoubleClickTime() }.clamp(200, 900) as f64 / 1000.0;
                if let Some(p) = self.text_pos_at(x, y) {
                    if third {
                        self.ui.last_dbl = 0.0;
                        self.select_line(p.line);
                    } else {
                        let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
                        self.ui.tsel = match self.ui.tsel {
                            Some((a, _)) if shift => Some((a, p)),
                            _ => Some((p, p)),
                        };
                        self.ui.drag = Drag::Select;
                    }
                }
            }
            Hit::None => {
                if self.mode == Mode::Doc {
                    self.ui.tsel = None;
                }
                self.ui.drag = Drag::Pan { x, y, moved: false };
            }
            _ => {}
        }
        self.redraw();
    }

    /// The mouse went elsewhere mid-drag (no button-up will come): the drag ends where it is,
    /// or every later move would go on seeking, turning or scrolling.
    pub fn on_capture_lost(&mut self) {
        if unsafe { GetCapture() } == self.hwnd || (!self.ui.down && self.ui.drag == Drag::None) {
            return;
        }
        let drag = std::mem::replace(&mut self.ui.drag, Drag::None);
        self.ui.down = false;
        self.ui.pressed = Hit::None;
        if drag == Drag::Seek {
            let r = self.ui.seek_rect;
            let f = ((self.ui.mx - r.left) / gfx::rw(&r)).clamp(0.0, 1.0) as f64;
            self.seek_abs(f * self.play.duration, true);
        }
        self.update_cursor();
        self.redraw();
    }

    pub fn on_lbutton_up(&mut self, x: f32, y: f32) {
        unsafe {
            let _ = ReleaseCapture();
        }
        let drag = self.ui.drag;
        self.ui.drag = Drag::None;
        let pressed = self.ui.pressed;
        self.ui.pressed = Hit::None;
        if !std::mem::take(&mut self.ui.down) {
            return;
        }
        match drag {
            Drag::Seek => {
                let r = self.ui.seek_rect;
                let f = ((x - r.left) / gfx::rw(&r)).clamp(0.0, 1.0) as f64;
                self.seek_abs(f * self.play.duration, true);
                return;
            }
            Drag::Volume | Drag::Crop { .. } | Drag::Thumb { .. } | Drag::Field => return,
            Drag::Band(_) => {
                self.s.save();
                self.redraw();
                return;
            }
            Drag::Select => {
                if self.ui.tsel.is_some_and(|(a, b)| a == b) {
                    self.ui.tsel = None;
                }
                self.update_cursor();
                self.redraw();
                return;
            }
            Drag::Pan { moved: true, .. } => {
                self.update_cursor();
                return;
            }
            Drag::Scroll { y: sy, .. } if (y - sy).abs() > 3.0 => return,
            _ => {}
        }
        let h = self.hit_at(x, y);
        if h != pressed {
            return;
        }
        if h == Hit::None {
            // a click on the video pauses, once it is clear it is no double click: as long as Windows
            // itself waits for the second click (shorter and a quick double click paused as well)
            // a gap between tiles of the overview is no click on the video behind it
            if self.mode == Mode::Player && !self.play.still && self.ui.menu.is_none() && self.grid.is_none() && self.s.click_video == 0 {
                // without a double click there is nothing to wait for
                if self.s.dbl_click == 2 {
                    self.toggle_pause();
                    return;
                }
                self.ui.click_pending = true;
                let t = unsafe { GetDoubleClickTime() }.clamp(200, 900);
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), TIMER_CLICK, t, None);
                }
            }
            return;
        }
        self.click(h);
    }

    pub fn on_click_timer(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_CLICK);
        }
        if self.ui.click_pending {
            self.ui.click_pending = false;
            // the overview, a menu or the settings opened since (G within the double-click time):
            // the click was on the video, not on them
            if self.grid.is_some() || self.ui.menu.is_some() || self.ui.settings || self.mode != Mode::Player {
                return;
            }
            util::trace("Klick aufs Video: Pause");
            self.toggle_pause();
        }
    }

    pub fn on_lbutton_dbl(&mut self, x: f32, y: f32) {
        let h = self.hit_at(x, y);
        // the first click opened a file or closed a layer: the second is only its double, and
        // whatever lies under the mouse now (film strip, arrow, delete) is not clicked
        if util::now() - self.ui.view_click < unsafe { GetDoubleClickTime() }.clamp(200, 900) as f64 / 1000.0 {
            return;
        }
        // the second click of a quick removal: the next × still removes (a click of its own),
        // the empty space where the last entry was is no double click on the window
        if h == Hit::None && util::now() - self.ui.recent_removed < unsafe { GetDoubleClickTime() }.clamp(200, 900) as f64 / 1000.0 {
            return;
        }
        // between the tiles of the overview nothing behind it is meant
        if h == Hit::None && self.grid.is_some() {
            return;
        }
        // in text: the word
        if h == Hit::None && self.mode == Mode::Doc && self.sel_starts_at(x, y) {
            if let Some(p) = self.text_pos_at(x, y) {
                self.select_word(p);
                self.ui.last_dbl = util::now();
            }
            return;
        }
        if h == Hit::None {
            self.ui.click_pending = false;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_CLICK);
            }
            match self.s.dbl_click {
                1 if matches!(self.mode, Mode::Picture | Mode::Svg) => {
                    if self.fit {
                        self.actual_size()
                    } else {
                        self.reset_view(false)
                    }
                }
                0 | 1 => win::toggle_fullscreen(self),
                _ => {}
            }
        } else if h.is_button() || matches!(h, Hit::ScrollThumb(_) | Hit::ScrollTrack(_)) {
            // a fast second click on a button (or a scroll bar) is a second click
            self.on_lbutton_down(x, y);
        }
    }

    /// A click elsewhere: the keys are for the tiles again, what was searched for stays.
    fn end_finding(&mut self) {
        if let Some(gr) = self.grid.as_mut().filter(|gr| gr.finding) {
            gr.finding = false;
            self.redraw();
        }
    }

    pub fn on_rbutton_up(&mut self, x: f32, y: f32) {
        if self.ui.settings || self.ui.asking() {
            return;
        }
        if self.hit_at(x, y) != Hit::GridFind {
            self.end_finding();
        }
        // a menu open already goes, with the areas it laid over the rest: what lies under it is meant
        if self.ui.menu.take().is_some() {
            let (w, h) = self.size();
            if let Some(i) = self.ui.regions.iter().position(|(r, hit)| *hit == Hit::Swallow && r.left <= 0.0 && r.top <= 0.0 && r.right >= w && r.bottom >= h) {
                self.ui.regions.truncate(i);
            }
        }
        self.open_context_menu(x, y);
    }

    /// The volume at a point of the bar; it sticks to 100 % on the way past.
    fn volume_at(&mut self, x: f32) {
        let r = self.ui.vol_rect;
        // (no bar in a narrow island)
        if gfx::rw(&r) <= 0.0 {
            return;
        }
        let max = self.s.vol_max.max(100) as f64;
        let mut v = ((x - r.left) / gfx::rw(&r)).clamp(0.0, 1.0) as f64 * max;
        if max > 100.0 && (v - 100.0).abs() < max * 0.04 {
            v = 100.0;
        }
        self.set_volume(v);
    }

    pub fn on_xbutton(&mut self, back: bool) {
        // over the overview, the settings, a menu or a question the file behind stays as it is
        if self.s.side_buttons == 1 || self.grid.is_some() || self.ui.settings || self.ui.menu.is_some() || self.ui.asking() {
            return;
        }
        self.go(if back { -1 } else { 1 });
    }

    /// Whole notches for actions that go one step at a time (next file, tile or text size):
    /// a touchpad sends many small turns, each would otherwise be a whole step.
    fn wheel_steps(&mut self, delta: f32) -> i32 {
        if self.ui.wheel_acc * delta < 0.0 {
            self.ui.wheel_acc = 0.0;
        }
        self.ui.wheel_acc += delta;
        let n = (self.ui.wheel_acc / 120.0).trunc();
        self.ui.wheel_acc -= n * 120.0;
        n as i32
    }

    /// The wheel tilted, or a touchpad swiped sideways: a document wider than the window moves.
    pub fn on_hwheel(&mut self, delta: f32) {
        if self.mode == Mode::Doc && !self.ui.settings && self.ui.menu.is_none() && self.grid.is_none() && matches!(self.doc, Some(Doc::Text(_)) | Some(Doc::Pdf(_))) {
            self.doc_hscroll_by(delta);
        }
    }

    pub fn on_wheel(&mut self, delta: f32, x: f32, y: f32, ctrl: bool) {
        let notches = delta / 120.0;
        let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
        // one step back (turned up) or on per whole notch, none for a part of one
        let step = |a: &mut Self| -> i32 { -a.wheel_steps(delta).signum() };
        if self.ui.settings {
            if ctrl {
                let n = self.wheel_steps(delta).signum();
                self.step_ui_size(n);
                return;
            }
            self.ui.settings_scroll = (self.ui.settings_scroll - notches * 72.0).clamp(0.0, self.ui.settings_max_scroll);
            self.redraw();
            return;
        }
        if let Some(m) = &self.ui.menu {
            let (w, h) = self.size();
            let max = Self::menu_layout(m, w, h, 0.0).2;
            if max > 0.0 {
                self.ui.menu_scroll = (self.ui.menu_scroll - notches * 64.0).clamp(0.0, max);
                self.redraw();
            }
            return;
        }
        if self.ui.asking() {
            return;
        }
        // over the info panel the wheel scrolls it (also with the overview open)
        if self.info_open() && x >= self.info_left() {
            self.ui.info_scroll = (self.ui.info_scroll - notches * 60.0).clamp(0.0, self.ui.info_max_scroll);
            self.redraw();
            return;
        }
        if self.grid.is_some() {
            if ctrl {
                let s = step(self);
                if s != 0 {
                    self.grid_size(-s);
                }
            } else if let Some(gr) = &mut self.grid {
                gr.scroll = (gr.scroll - notches * 140.0).clamp(0.0, gr.max);
                self.redraw();
            }
            return;
        }
        let h = self.hit_at(x, y);
        if matches!(h, Hit::Strip(_)) {
            let s = step(self);
            if s != 0 {
                self.go(s as i64);
            }
            return;
        }
        match self.mode {
            Mode::Picture | Mode::Svg => {
                if self.s.wheel_navigates != ctrl {
                    let s = step(self);
                    if s != 0 {
                        self.go(s as i64);
                    }
                } else {
                    self.zoom_at(1.2f32.powf(notches), x, y);
                }
            }
            Mode::Player if !self.play.still && (self.s.wheel_video == 1) != ctrl => self.seek_rel(notches as f64 * 5.0),
            Mode::Player if !self.play.still => self.change_volume(notches as f64 * 5.0),
            Mode::Doc if matches!(self.doc, Some(Doc::Text(_))) && ctrl => {
                let s = step(self);
                if s != 0 {
                    self.change_text_size(-s);
                }
            }
            Mode::Doc if matches!(self.doc, Some(Doc::Text(_)) | Some(Doc::Pdf(_))) && shift && !ctrl && self.doc_hmax > 0.0 => self.doc_hscroll_by(-notches * 120.0),
            Mode::Doc if matches!(self.doc, Some(Doc::Text(_))) => self.doc_scroll_by(-notches * 3.0),
            Mode::Doc if matches!(self.doc, Some(Doc::Font(_))) => self.doc_scroll_by(-notches * 90.0),
            Mode::Doc if matches!(self.doc, Some(Doc::Model(_))) => self.model_zoom(1.12f32.powf(notches)),
            Mode::Doc if matches!(self.doc, Some(Doc::Pdf(_))) && ctrl => self.pdf_zoom(1.1f32.powf(notches)),
            Mode::Doc if matches!(self.doc, Some(Doc::Pdf(_))) => self.doc_scroll_by(-notches * 120.0),
            _ => {
                let s = step(self);
                if s != 0 {
                    self.go(s as i64);
                }
            }
        }
    }

    // ============================================================ clicks

    fn click(&mut self, h: Hit) {
        // (also a menu item, and a click beside an open menu that closes it)
        if matches!(h, Hit::Grid(_) | Hit::GridOpen | Hit::Recent(_) | Hit::Strip(_) | Hit::Delete | Hit::SheetOut | Hit::CullDone | Hit::UpdateButton | Hit::ConfirmYes | Hit::ConfirmNo | Hit::SettingsClose | Hit::MenuItem(_) | Hit::MenuPart(..))
            || (h == Hit::Swallow && self.ui.menu.is_some())
        {
            self.ui.view_click = util::now();
        }
        match h {
            Hit::Close => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, Default::default(), Default::default());
            },
            Hit::Min => unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            Hit::Max => win::toggle_maximize(self.hwnd),
            Hit::Fullscreen => win::toggle_fullscreen(self),
            Hit::Info => self.do_action(Action::Info),
            Hit::Settings => self.do_action(Action::Settings),
            Hit::Open => self.do_action(Action::Open),
            Hit::Paste => self.do_action(Action::Paste),
            Hit::Prev => {
                if self.mode == Mode::Player && !self.play.still {
                    self.go_av(-1)
                } else {
                    self.go(-1)
                }
            }
            Hit::Next => {
                if self.mode == Mode::Player && !self.play.still {
                    self.go_av(1)
                } else {
                    self.go(1)
                }
            }
            Hit::PlayPause => self.toggle_pause(),
            Hit::Mute => self.toggle_mute(),
            Hit::Subs => self.track_menu("sub"),
            Hit::AudioTrack => self.track_menu("audio"),
            Hit::Speed => self.speed_menu(),
            Hit::Loop => self.toggle_loop(),
            Hit::ZoomIn => self.zoom_center(1.25),
            Hit::ZoomOut => self.zoom_center(0.8),
            Hit::ZoomLabel | Hit::Actual => self.actual_size(),
            Hit::Fit => self.reset_view(false),
            Hit::Rotate => self.rotate(true),
            Hit::Live => {
                if self.live_playing() {
                    self.end_live()
                } else {
                    self.play_live()
                }
            }
            Hit::Flip => self.flip_h(),
            Hit::Delete => self.do_action(Action::Delete),
            Hit::StripToggle => self.do_action(Action::Filmstrip),
            Hit::Grid(i) => {
                if let Some(gr) = &mut self.grid {
                    gr.sel = i;
                }
                self.grid_open(i);
            }
            Hit::GridOpen => {
                self.grid_key(windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN, false);
            }
            Hit::GridSmaller => self.grid_size(-1),
            Hit::GridLarger => self.grid_size(1),
            Hit::GridGroup => {
                self.stop_dupes();
                if let Some(gr) = &mut self.grid {
                    gr.dupes = None;
                    gr.scanning = false;
                    gr.reveal = true;
                }
                self.s.grid_group = !self.s.grid_group;
                self.s.save();
                self.redraw();
            }
            Hit::GridDupes => self.grid_dupes(),
            Hit::GridClose => self.toggle_grid(),
            Hit::Strip(i) => {
                if i != self.idx {
                    self.go_to(i)
                }
            }
            Hit::Recent(i) => {
                if let Some(r) = self.recent.get(i).cloned() {
                    self.open_arg(&r.path);
                }
            }
            Hit::RecentRemove(i) => {
                self.ui.recent_removed = util::now();
                if i < self.recent.len() {
                    crate::settings::forget_recent(&mut self.recent, i);
                    crate::settings::save_recent(&mut self.recent, false);
                }
            }
            Hit::MenuPart(i, part) => {
                let a = self.ui.menu.as_ref().and_then(|m| m.items.get(i)).and_then(|it| match &it.row {
                    Row::Step { less, more, .. } => Some([*less, *more, it.action][part.min(2) as usize]),
                    Row::Icons(v) => v.get(part as usize).filter(|ic| ic.enabled).map(|ic| ic.action),
                    _ => None,
                });
                match a {
                    Some(a) if Self::stays_open(a) => {
                        let open = self.ui.menu.take();
                        self.do_action(a);
                        self.renew_menu(open);
                    }
                    Some(a) => {
                        self.ui.menu = None;
                        self.do_action(a);
                    }
                    None => {}
                }
            }
            Hit::MenuItem(i) => {
                let a = self.ui.menu.as_ref().and_then(|m| m.items.get(i)).map(|it| it.action);
                self.ui.menu = None;
                if let Some(a) = a {
                    self.do_action(a);
                }
            }
            Hit::Swallow => {
                if self.ui.menu.is_some() {
                    // a click beside the menu closes it
                    let (x, y) = (self.ui.mx, self.ui.my);
                    let (w, hh) = self.size();
                    let inside = self.ui.menu.as_ref().map(|m| gfx::contains(&Self::menu_layout(m, w, hh, 0.0).0, x, y)).unwrap_or(false);
                    if !inside {
                        self.ui.menu = None;
                    }
                }
            }
            Hit::Setting(code) => self.setting_click(code / 16, code % 16),
            Hit::SettingsClose => self.close_settings(),
            Hit::SettingsTab(i) => self.settings_tab(i),
            Hit::SettingsSearch => self.begin_edit(1),
            Hit::SizeField(k) => self.begin_edit(2 + k),
            Hit::SizeTake => {
                self.commit_edit();
                let (w, h) = win::window_dip_size(self.hwnd);
                self.s.own_w = w.clamp(crate::settings::MIN_W, 7680);
                self.s.own_h = h.clamp(crate::settings::MIN_H, 4320);
                self.s.save();
                self.osd(&format!("{} {} × {}", tx("Startgröße:", "Start size:"), self.s.own_w, self.s.own_h), '\u{E740}');
            }
            Hit::ConfirmYes => {
                if let Some(p) = self.ui.confirm.clone() {
                    self.delete_now(&p);
                }
            }
            Hit::ConfirmNo => self.ui.confirm = None,
            Hit::Sheet(n) => {
                self.sheet_click(n);
                // (the second click of a double one is not for what lay behind the dialog)
                if self.ui.sheet.is_none() {
                    self.ui.view_click = util::now();
                }
            }
            Hit::SheetOut => self.close_sheet(),
            Hit::Keep => self.mark(true),
            Hit::Reject => self.mark(false),
            Hit::CullDone => self.ask_finish(),
            Hit::Clip => self.ask_clip(),
            Hit::Lyric(i) => {
                if let Some(t) = self.lyrics.as_ref().and_then(|l| l.lines.get(i)).map(|l| l.0) {
                    self.seek_abs(t, true);
                }
            }
            Hit::GridFind => {}
            Hit::GridFindClear => {
                if let Some(gr) = &mut self.grid {
                    gr.find = Default::default();
                }
                self.find_changed();
            }
            Hit::GridTree => {
                self.s.subfolders = !self.s.subfolders;
                self.s.save();
                self.subfolders_switched();
            }
            Hit::UpdateButton => self.update_click(),
            Hit::MapLink => self.open_map(),
            Hit::OpenExternal => self.open_external(),
            Hit::ModelSmaller => self.model_zoom(0.8),
            Hit::ModelLarger => self.model_zoom(1.25),
            Hit::ModelReset => self.model_zoom(0.0),
            Hit::ModelSpin => {
                self.s.model_spin = !self.s.model_spin;
                self.s.save();
                self.redraw();
            }
            Hit::PdfSmaller => self.pdf_zoom(0.8),
            Hit::PdfLarger => self.pdf_zoom(1.25),
            Hit::PdfFit => self.pdf_zoom(0.0),
            Hit::TextSmaller => self.change_text_size(-1),
            Hit::TextLarger => self.change_text_size(1),
            Hit::TextWrap => {
                self.s.text_wrap = !self.s.text_wrap;
                self.s.save();
            }
            Hit::TextCopy => {
                let _ = self.on_key(0x43, true, false);
            }
            Hit::InfoAll => self.toggle_info_all(),
            Hit::Checksum => self.start_checksum(),
            Hit::InfoRow(i) => {
                if let Some(v) = self.ui.info_vals.get(i).cloned() {
                    if !self.clip_text(&v) {
                        return;
                    }
                    let short: String = v.chars().take(48).collect();
                    self.osd_text(format!("{} {short}{}", tx("Kopiert:", "Copied:"), if v.chars().count() > 48 { " …" } else { "" }), '\u{E8C8}');
                }
            }
            Hit::UpdateMode(m) => {
                self.s.update_mode = m as u8;
                self.s.save();
                // switched to automatic with an update waiting: load it now
                if m == 0 {
                    self.on_update();
                }
            }
            Hit::ChangelogEntry(i) => {
                if !self.cl_open.remove(&i) {
                    self.cl_open.insert(i);
                }
            }
            Hit::ChangelogEarlier => self.cl_earlier = !self.cl_earlier,
            Hit::ChangelogMore => self.cl_all = !self.cl_all,
            Hit::None | Hit::Caption | Hit::Seek | Hit::Volume | Hit::SettingsPanel | Hit::SettingRow(_) | Hit::ScrollThumb(_) | Hit::ScrollTrack(_) => {}
        }
        self.redraw();
    }

    /// Previous/next video or song, skipping pictures.
    pub fn go_av(&mut self, d: i64) {
        // (a live photo is a picture, also while it plays)
        if self.live_playing() {
            return self.go(d);
        }
        let n = self.list.len() as i64;
        let mut i = self.idx as i64;
        for _ in 0..n {
            i += d;
            if !(0..n).contains(&i) && !self.s.wrap_around {
                self.osd(if d < 0 { tx("Erste Datei im Ordner", "First file in the folder") } else { tx("Letzte Datei im Ordner", "Last file in the folder") }, '\u{E946}');
                return;
            }
            i = i.rem_euclid(n);
            if self.list[i as usize].kind.is_av() {
                self.go_to(i as usize);
                return;
            }
        }
    }

    pub fn close_settings(&mut self) {
        self.ui.key_rec = None;
        self.ui.key_conflict = None;
        self.commit_edit();
        self.ui.settings = false;
        self.ui.search.clear();
        self.s.save();
        self.redraw();
    }

    pub fn settings_tab(&mut self, i: usize) {
        // a key being recorded on the tab left would take the next key unseen
        self.ui.key_rec = None;
        self.ui.key_conflict = None;
        self.commit_edit();
        self.ui.settings_tab = i.min(TABS.len() - 1);
        self.ui.search.clear();
        self.ui.settings_scroll = 0.0;
        self.redraw();
    }

    /// Typing goes to a text field: 1 the search, 2 the width, 3 the height of the own size.
    pub fn begin_edit(&mut self, field: u8) {
        if self.ui.edit == field {
            return;
        }
        // typing goes to the field now, not to a key being recorded
        self.ui.key_rec = None;
        self.ui.key_conflict = None;
        self.commit_edit();
        self.ui.edit = field;
        self.ui.edit_buf.clear();
        self.redraw();
    }

    /// Ends typing; a width or height typed in is taken (within sane limits).
    pub fn commit_edit(&mut self) {
        let f = std::mem::replace(&mut self.ui.edit, 0);
        if f >= 2 {
            if let Ok(v) = self.ui.edit_buf.trim().parse::<u32>() {
                if f == 2 {
                    self.s.own_w = v.clamp(crate::settings::MIN_W, 7680);
                } else {
                    self.s.own_h = v.clamp(crate::settings::MIN_H, 4320);
                }
                self.s.save();
            }
        }
        self.ui.edit_buf.clear();
        self.redraw();
    }

    /// A typed character (WM_CHAR): into the search or a size field; in the settings, typing
    /// without a field starts a search.
    pub fn on_char(&mut self, c: char) {
        if std::mem::take(&mut self.ui.eat_char) || c.is_control() {
            return;
        }
        if self.ui.sheet.is_some() {
            return self.sheet_char(c);
        }
        if !self.ui.settings {
            if let Some(gr) = self.grid.as_mut().filter(|g| g.finding) {
                gr.find.insert(c.encode_utf8(&mut [0; 4]), 100);
                self.find_changed();
            }
            return;
        }
        match self.ui.edit {
            2 | 3 => {
                if c.is_ascii_digit() && self.ui.edit_buf.len() < 4 {
                    self.ui.edit_buf.push(c);
                }
            }
            1 => {
                self.ui.search.push(c);
                self.ui.settings_scroll = 0.0;
            }
            _ if !c.is_whitespace() => {
                self.ui.edit = 1;
                self.ui.search.push(c);
                self.ui.settings_scroll = 0.0;
            }
            _ => return,
        }
        self.redraw();
    }

    pub fn on_tip_timer(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), crate::app::TIMER_TIP);
        }
        self.redraw();
    }

    fn setting_click(&mut self, row: usize, chip: usize) {
        let rows = rows();
        let Some(r) = rows.get(row) else { return };
        let before = self.s.clone();
        // a click on anything but a key row ends a recording, and its conflict note with it
        // (also for the buttons, which return early)
        if !matches!(r.kind, SKind::Keys(_)) {
            self.ui.key_rec = None;
            self.ui.key_conflict = None;
        }
        match &r.kind {
            SKind::Toggle(get, set) => {
                let v = get(&self.s);
                set(&mut self.s, !v);
            }
            SKind::Choice(_, _, set) => set(&mut self.s, chip),
            SKind::Button(_, _, 0) => {
                win::reset_window(self);
                return;
            }
            SKind::Button(_, _, 2) => {
                let n = self.recent.len();
                self.recent.clear();
                crate::settings::save_recent(&mut self.recent, true);
                self.osd(&format!("{} {}", n, if n == 1 { tx("Eintrag gelöscht", "entry cleared") } else { tx("Einträge gelöscht", "entries cleared") }), '\u{E74D}');
                return;
            }
            SKind::Button(..) => {
                let d = Settings::default();
                self.s.keys.clear();
                self.s.keys_off.clear();
                self.s.wheel_navigates = d.wheel_navigates;
                self.s.wheel_video = d.wheel_video;
                self.s.click_video = d.click_video;
                self.s.dbl_click = d.dbl_click;
                self.s.middle_click = d.middle_click;
                self.s.side_buttons = d.side_buttons;
                self.ui.key_rec = None;
                self.ui.key_conflict = None;
            }
            SKind::Keys(ci) => {
                let ci = *ci;
                self.ui.key_conflict = None;
                match chip {
                    3 => {
                        self.ui.key_rec = None;
                        let id = crate::keys::CMDS[ci].id.to_string();
                        if !self.s.keys_off.remove(&id) {
                            self.s.keys_off.insert(id);
                        }
                    }
                    4 => {
                        if let Some((_, slot)) = self.ui.key_rec.take() {
                            self.set_key(ci, slot, None, None);
                        }
                        return;
                    }
                    _ => {
                        let slot = if chip == 2 { crate::keys::keys_of(&self.s, ci).len() } else { chip };
                        self.ui.key_rec = if self.ui.key_rec == Some((ci, slot)) { None } else { Some((ci, slot)) };
                        self.redraw();
                        return;
                    }
                }
            }
            SKind::Size => return,
        }
        self.apply_settings(&before);
    }

    /// The next larger (1) or smaller (-1) size of the interface, starting from the one in use.
    fn step_ui_size(&mut self, dir: i32) {
        let Some(p) = next_ui_size(win::ui_percent(), dir) else { return };
        let before = self.s.clone();
        self.s.ui_size = p;
        self.apply_settings(&before);
        self.osd_text(format!("{} {p} %", tx("Größe der Oberfläche:", "Interface size:")), '\u{E8E9}');
    }

    /// Every picture is read anew, the one shown keeps its turn and its place in the window.
    fn read_pictures_again(&mut self) {
        self.pics.clear();
        self.crop_mode = false;
        self.crop = None;
        if let Some(p) = self.cur.as_ref().filter(|_| self.mode == Mode::Picture).map(|c| c.path.clone()) {
            self.request(&p, true, true);
            self.prefetch();
        }
    }

    pub fn apply_settings(&mut self, before: &Settings) {
        let s = self.s.clone();
        if s.lang != before.lang {
            util::set_german(match s.lang {
                1 => true,
                2 => false,
                _ => util::system_is_german(),
            });
            // the changelog comes in the language chosen
            if !self.changelog.is_empty() {
                self.changelog = crate::update::changelog();
                self.cl_heights = Default::default();
            }
        }
        if s.ui_size != before.ui_size {
            win::update_ui_size(self);
        }
        if s.live_photos != before.live_photos {
            crate::decode::LIVE_PHOTOS.store(s.live_photos, std::sync::atomic::Ordering::Relaxed);
            if s.live_photos {
                // the pictures read so far were not looked at: read them again
                self.read_pictures_again();
            } else if !self.live_playing() {
                self.live = None;
            }
        }
        // a running slideshow takes the new pace at once
        if s.slide_secs != before.slide_secs && self.slideshow.is_some() {
            unsafe {
                let _ = SetTimer(Some(self.hwnd), crate::app::TIMER_SLIDE, (s.slide_secs * 1000.0) as u32, None);
            }
        }
        // documents in or out of the list: the folder is read again and filtered anew
        if s.browse_docs != before.browse_docs {
            self.list_anew();
        }
        if s.vol_max != before.vol_max {
            if self.play.volume > s.vol_max as f64 {
                // (turning the volume ends the silence, this does not)
                let muted = std::mem::take(&mut self.play.muted);
                self.set_volume(s.vol_max as f64);
                self.play.muted = muted;
            }
        }
        if s.on_top != before.on_top {
            win::set_on_top(self.hwnd, s.on_top);
        }
        if s.watch_folder != before.watch_folder {
            if s.watch_folder {
                if let Some(d) = self.list_dir.clone() {
                    self.watch(&d);
                    // what changed while nobody looked
                    self.list_anew();
                }
            } else {
                self.stop_watching();
            }
        }
        if s.taskbar != before.taskbar {
            self.sync_taskbar();
        }
        if s.subfolders != before.subfolders {
            self.subfolders_switched();
        }
        if s.lyrics != before.lyrics {
            self.lyrics_switched();
        }
        if s.media_keys != before.media_keys {
            self.sync_media();
        }
        if s.sub_scale != before.sub_scale {
            self.apply_sub_look();
        }
        if s.normalize != before.normalize {
            if let Some(m) = &self.mpv {
                m.set_str("af", &self.af_now());
            }
        }
        if s.hwdec != before.hwdec {
            if let Some(m) = &self.mpv {
                m.set_str("hwdec", if s.hwdec { "auto-safe" } else { "no" });
            }
        }
        if s.info_panel != before.info_panel || s.upscale_small != before.upscale_small || s.info_all != before.info_all {
            self.after_layout_change();
        }
        // (files dropped together keep the order they came in)
        if s.sort != before.sort && !self.list.is_empty() && !self.own_list() {
            let cur = self.cur.as_ref().map(|c| c.path.clone());
            let chosen = self.grid_chosen();
            crate::media::sort_entries(&mut self.list, s.sort);
            if let Some(c) = cur {
                if let Some(i) = self.list.iter().position(|e| e.path == c) {
                    self.idx = i;
                }
            }
            self.grid_choose(chosen);
            self.prefetch();
        }
        if s.hdr_photos != before.hdr_photos {
            self.load_hdr();
        }
        if s.color_manage != before.color_manage {
            if let Some(c) = &mut self.compare {
                (c.bmp, c.asked_again) = (None, false);
            }
            self.read_pictures_again();
        }
        // what was turned off (or on) for the kind of file shown counts for this one as well
        let c = self.cur.as_ref().filter(|c| c.url.is_none());
        let again = c.is_some_and(|c| match c.kind {
            Kind::Model => s.models != before.models,
            Kind::Archive => s.archives != before.archives,
            Kind::Doc if util::ext_lower(&c.path) == "pdf" => s.pdf_own != before.pdf_own || (!s.pdf_own && s.preview_handlers != before.preview_handlers),
            Kind::Doc | Kind::Other => s.preview_handlers != before.preview_handlers,
            _ => false,
        });
        if again && self.mode != Mode::Player {
            self.reload_current();
        }
        self.s.save();
        self.redraw();
    }

    // ============================================================ menus

    pub fn open_context_menu(&mut self, x: f32, y: f32) {
        // in the overview the menu is about the tile under the mouse, not the file behind it
        let grid = self.grid.is_some();
        let on_tile = if let Hit::Grid(i) = self.hit_at(x, y) {
            if let Some(gr) = &mut self.grid {
                gr.sel = i;
            }
            true
        } else {
            false
        };
        let pic = !grid && matches!(self.mode, Mode::Picture | Mode::Svg);
        let player = !grid && self.mode == Mode::Player;
        // between the tiles: no file (the marked one may be scrolled out of sight)
        let has_file = if grid { on_tile && self.grid_target().is_some() } else { self.cur.as_ref().is_some_and(|c| c.url.is_none()) };
        let mut items: Vec<MenuItem> = Vec::new();
        let mut seps = Vec::new();
        let add = |items: &mut Vec<MenuItem>, icon: char, de: &'static str, en: &'static str, key: &'static str, action: Action, enabled: bool, checked: Option<bool>| {
            items.push(MenuItem { enabled, checked, ..MenuItem::new(icon, tx(de, en), key, action) });
        };
        if self.mode != Mode::Start {
            // what is done most, as a row of icons: the menu stays short
            let copy = if grid || (player && !self.play.has_video) || self.mode == Mode::Svg || self.mode == Mode::Failed || (self.mode == Mode::Doc && !matches!(self.doc, Some(Doc::Text(_)) | Some(Doc::Pdf(_)))) {
                (tx("Pfad kopieren", "Copy path"), "Strg+Umschalt+C", Action::CopyPath, !grid || has_file)
            } else if self.mode == Mode::Doc {
                (tx("Text kopieren", "Copy text"), "Strg+C", Action::CopyText, true)
            } else if player && !self.play.still {
                (tx("Standbild kopieren", "Copy frame"), "Strg+C", Action::CopyImage, true)
            } else {
                (tx("Bild kopieren", "Copy picture"), "Strg+C", Action::CopyImage, true)
            };
            let ic = |icon: char, label: &'static str, key: &'static str, action: Action, enabled: bool| IconItem { icon, label, key, action, enabled };
            let row = vec![
                ic('\u{E8C8}', copy.0, copy.1, copy.2, copy.3),
                ic('\u{E8AC}', tx("Umbenennen", "Rename"), "F2", Action::Rename, has_file),
                ic('\u{E8DE}', tx("In Ordner ablegen", "Put into a folder"), "Strg+M", Action::FileTo, has_file),
                ic('\u{E749}', tx("Drucken", "Print"), "Strg+P", Action::Print, !grid && has_file && (self.mode == Mode::Picture || matches!(self.doc, Some(Doc::Pdf(_))))),
                ic('\u{E74D}', if self.target().is_some_and(|p| win::no_bin(&p)) { tx("Endgültig löschen", "Delete for good") } else { tx("In den Papierkorb", "Move to recycle bin") }, "Entf", Action::Delete, has_file),
            ];
            items.push(MenuItem { row: Row::Icons(row), ..MenuItem::new(' ', "", "", Action::Nothing) });
            seps.push(items.len());
        }
        if !self.undo.is_empty() {
            add(&mut items, '\u{E7A7}', "Rückgängig", "Undo", "Strg+Z", Action::Undo, true, None);
        }
        add(&mut items, '\u{E8E5}', "Öffnen …", "Open …", "Strg+O", Action::Open, true, None);
        add(&mut items, '\u{E838}', "Ordner öffnen …", "Open folder …", "Strg+Umschalt+O", Action::OpenFolder, true, None);
        add(&mut items, '\u{E71B}', "Link oder Datei einfügen", "Paste link or file", "Strg+V", Action::Paste, true, None);
        if self.mode != Mode::Start {
            seps.push(items.len());
            add(&mut items, '\u{ED25}', "Im Ordner zeigen", "Show in folder", "Strg+E", Action::ShowInFolder, has_file, None);
            add(&mut items, '\u{E8A7}', "Mit Standard-App öffnen", "Open with the default app", "", Action::OpenExternal, has_file, None);
            add(&mut items, '\u{E8C8}', "Pfad kopieren", "Copy path", "Strg+Umschalt+C", Action::CopyPath, !grid || has_file, None);
            // (an SVG is drawn, not a picture file Windows can copy or turn: only its path)
            if pic && self.mode == Mode::Picture {
                add(&mut items, '\u{E8E9}', "Text im Bild kopieren", "Copy the text in the picture", "", Action::PictureText, has_file, None);
            } else if !grid && self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Text(_)) | Some(Doc::Pdf(_))) {
                if self.sel_range().is_some() {
                    add(&mut items, '\u{E8C8}', "Markierung kopieren", "Copy the marked text", "Strg+C", Action::CopyText, true, None);
                } else {
                    add(&mut items, '\u{E8C8}', "Ganzen Text kopieren", "Copy all text", "Strg+C", Action::CopyText, true, None);
                }
                add(&mut items, '\u{E8B3}', "Alles markieren", "Select all", "Strg+A", Action::SelectAll, true, None);
            }
            if pic || (player && self.play.has_video) {
                seps.push(items.len());
                add(&mut items, '\u{E7AD}', "Nach rechts drehen", "Rotate right", "R", Action::RotateCw, true, None);
                add(&mut items, '\u{E7AD}', "Nach links drehen", "Rotate left", "Umschalt+R", Action::RotateCcw, true, None);
                if pic {
                    add(&mut items, '\u{E8AB}', "Spiegeln", "Mirror", "H", Action::Flip, true, None);
                }
                if self.mode == Mode::Picture && has_file {
                    add(&mut items, '\u{E74E}', "Drehung speichern", "Save turn", "Strg+S", Action::SaveRotation, self.rot != 0 || self.flip, None);
                }
                if self.mode == Mode::Picture && has_file {
                    add(&mut items, '\u{E7A8}', "Zuschneiden …", "Crop …", "C", Action::Crop, true, Some(self.crop_mode));
                    add(&mut items, '\u{E792}', "Speichern unter …", "Save as …", "Strg+Umschalt+S", Action::SaveAs, true, None);
                    add(&mut items, '\u{E740}', "Größe ändern …", "Resize …", "Strg+R", Action::Resize, true, None);
                }
            }
            if player && !self.play.still {
                add(&mut items, '\u{E8ED}', "Wiederholen", "Repeat", "L", Action::LoopFile, true, Some(self.play.loop_file));
                add(&mut items, '\u{E81C}', "A–B-Schleife", "A–B loop", "B", Action::AbLoop, true, Some(self.play.ab.0.is_some()));
                if !self.play.has_video && (self.lyrics.is_some() || !self.s.lyrics) {
                    add(&mut items, '\u{E8D6}', "Liedtext", "Lyrics", "Y", Action::Lyrics, true, Some(self.lyrics_shown()));
                }
                add(&mut items, '\u{E708}', "Schlaf-Timer", "Sleep timer", "Z", Action::Sleep, true, Some(self.sleep.is_some()));
                if self.play.has_video {
                    add(&mut items, '\u{E74E}', "Videobild speichern", "Save frame", "Strg+S", Action::SaveFrame, true, None);
                    add(&mut items, '\u{E944}', "Bild in Bild", "Picture in picture", "Strg+P", Action::Pip, true, Some(self.pip.is_some()));
                }
            }
        }
        // (gone on to a picture or a song in the small window: the way out of it)
        if self.pip.is_some() && !grid && !(player && !self.play.still && self.play.has_video) {
            add(&mut items, '\u{E944}', "Bild in Bild", "Picture in picture", "Strg+P", Action::Pip, true, Some(true));
        }
        seps.push(items.len());
        if (self.list.len() > 1 || self.culling()) && has_file {
            add(&mut items, '\u{E762}', "Aussortieren", "Sort out", "V X", Action::Cull, true, Some(self.culling()));
        }
        if self.mode != Mode::Start && pic {
            add(&mut items, '\u{E786}', "Diashow", "Slideshow", "F5", Action::Slideshow, true, Some(self.slideshow.is_some()));
            if has_file && self.mode == Mode::Picture {
                add(&mut items, '\u{E7F9}', "Als Hintergrundbild", "Set as background", "", Action::Wallpaper, true, None);
                add(&mut items, '\u{E89F}', "Vergleichen", "Compare", "K", Action::Compare, true, Some(self.compare.is_some()));
            }
        }
        if self.mode != Mode::Start {
            add(&mut items, '\u{E946}', "Info-Leiste", "Info panel", "I", Action::Info, true, Some(self.s.info_panel));
            add(&mut items, '\u{E786}', "Filmstreifen", "Film strip", "T", Action::Filmstrip, true, Some(self.s.filmstrip));
            add(&mut items, '\u{E80A}', "Übersicht", "Overview", "G", Action::Grid, self.list.len() > 1, Some(self.grid.is_some()));
        }
        add(&mut items, '\u{E718}', "Immer im Vordergrund", "Always on top", "", Action::OnTop, true, Some(self.s.on_top));
        add(&mut items, '\u{E740}', "Vollbild", "Full screen", "F11", Action::Fullscreen, true, Some(self.fullscreen));
        seps.push(items.len());
        add(&mut items, '\u{E713}', "Einstellungen", "Settings", "Strg+,", Action::Settings, true, None);
        add(&mut items, '\u{E7E8}', "Beenden", "Quit", "Esc", Action::Quit, true, None);
        if !util::german() {
            let icons = items.iter_mut().filter_map(|it| if let Row::Icons(v) = &mut it.row { Some(v.iter_mut().map(|ic| &mut ic.key).collect::<Vec<_>>()) } else { None }).flatten().collect::<Vec<_>>();
            for key in icons {
                *key = english(key);
            }
            for it in items.iter_mut() {
                it.key = english(it.key);
            }
        }
        self.ui.menu = Some(Menu { kind: MenuKind::Context, x, y, items, seps, title: None });
        self.ui.menu_scroll = 0.0;
        self.redraw();
    }

    /// The items of the player's menus, and before which ones a line is drawn.
    fn menu_items(&self, kind: MenuKind) -> (Vec<MenuItem>, Vec<usize>) {
        let mut items = Vec::new();
        let mut seps = Vec::new();
        let label = |t: &crate::app::Track| {
            let mut l = track_label(t);
            if t.external {
                l.push_str(tx(" (Datei)", " (file)"));
            }
            l
        };
        let of = |kind: &'static str| self.play.tracks.iter().filter(move |t| t.kind == kind).take(16);
        match kind {
            MenuKind::Subs => {
                let first = of("sub").find(|t| t.selected).map(|t| t.id);
                items.push(MenuItem::new(' ', tx("Aus", "Off"), "", Action::SubTrack(-1)).checked(first.is_none()));
                for t in of("sub") {
                    items.push(MenuItem::new(' ', label(t), "", Action::SubTrack(t.id)).checked(t.selected));
                }
                // a second one only beside a first
                if first.is_some() && of("sub").count() > 1 {
                    seps.push(items.len());
                    items.push(MenuItem::head(tx("ZWEITER UNTERTITEL", "SECOND SUBTITLE")));
                    items.push(MenuItem::new(' ', tx("Aus", "Off"), "", Action::SecondSub(-1)).checked(!of("sub").any(|t| t.second)));
                    for t in of("sub").filter(|t| Some(t.id) != first) {
                        items.push(MenuItem::new(' ', label(t), "", Action::SecondSub(t.id)).checked(t.second));
                    }
                }
                seps.push(items.len());
                items.push(MenuItem::step(tx("Versatz", "Delay"), crate::sound::delay_text(self.play.sub_delay), Action::SubDelay(-0.1), Action::SubDelay(0.1), Action::SubDelay(0.0)));
                items.push(MenuItem::step(tx("Größe", "Size"), format!("{} %", self.s.sub_scale), Action::SubSize(-1), Action::SubSize(1), Action::SubSize(0)));
                items.push(MenuItem::step(tx("Position", "Position"), crate::sound::place_text(self.s.sub_pos), Action::SubPlace(-1), Action::SubPlace(1), Action::SubPlace(0)));
            }
            MenuKind::Audio => {
                for t in of("audio") {
                    items.push(MenuItem::new(' ', label(t), "", Action::AudioTrack(t.id)).checked(t.selected));
                }
                seps.push(items.len());
                items.push(MenuItem::step(tx("Versatz", "Delay"), crate::sound::delay_text(self.play.audio_delay), Action::AudioDelay(-0.1), Action::AudioDelay(0.1), Action::AudioDelay(0.0)));
                seps.push(items.len());
                items.push(MenuItem::new('\u{E9E9}', tx("Klang …", "Sound …"), "E", Action::Sound));
            }
            _ => {
                let cur = self.play.speed;
                for s in [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                    items.push(MenuItem::new(' ', format!("{}×", trim_num(s)), "", Action::Speed(s)).checked((cur - s).abs() < 1e-3));
                }
            }
        }
        (items, seps)
    }

    /// The menu stays where it was, its values as they are now.
    fn renew_menu(&mut self, open: Option<Menu>) {
        if let Some(mut m) = open {
            if m.kind != MenuKind::Context {
                (m.items, m.seps) = self.menu_items(m.kind);
            }
            self.ui.menu = Some(m);
        }
        self.redraw();
    }

    fn track_menu(&mut self, kind: &str) {
        if kind == "sub" {
            self.popup_above(MenuKind::Subs, tx("UNTERTITEL", "SUBTITLES"), "S");
        } else {
            self.popup_above(MenuKind::Audio, tx("TONSPUR", "AUDIO"), "A");
        }
    }

    fn speed_menu(&mut self) {
        self.popup_above(MenuKind::Speed, tx("TEMPO", "SPEED"), "speed");
    }

    /// A small menu above the island, at the mouse; its title names the key that does the same.
    fn popup_above(&mut self, kind: MenuKind, title: &str, key: &str) {
        let key = if key == "speed" {
            // these two are named by what is printed on the keyboard ("ß ´" on a German one)
            let of = |id: &str| crate::keys::index(id).map(|i| crate::keys::first(&self.s, i)).unwrap_or_default();
            format!("{} {}", of("slower"), of("faster")).trim().to_string()
        } else {
            crate::keys::shown(&self.s, key)
        };
        let title = match key {
            k if k.is_empty() => title.to_string(),
            k => format!("{title}  ({k})"),
        };
        let (_, h) = self.size();
        let (items, seps) = self.menu_items(kind);
        let mh = 16.0 + 30.0 + items.iter().map(|it| it.height()).sum::<f32>() + seps.len() as f32 * 9.0;
        let y = (h - 18.0 - ISLAND_H - 8.0 - mh).max(8.0);
        self.ui.menu = Some(Menu { kind, x: self.ui.mx - 134.0, y, items, seps, title: Some(title) });
        self.ui.menu_scroll = 0.0;
        self.redraw();
    }
}

/// The keys of the menus as an English keyboard names them.
fn english(key: &'static str) -> &'static str {
    match key {
        "Strg+O" => "Ctrl+O",
        "Strg+Umschalt+O" => "Ctrl+Shift+O",
        "Strg+V" => "Ctrl+V",
        "Strg+E" => "Ctrl+E",
        "Strg+Umschalt+C" => "Ctrl+Shift+C",
        "Strg+C" => "Ctrl+C",
        "Umschalt+R" => "Shift+R",
        "Entf" => "Del",
        "Strg+," => "Ctrl+,",
        "Strg+S" => "Ctrl+S",
        "Strg+Umschalt+S" => "Ctrl+Shift+S",
        "Strg+P" => "Ctrl+P",
        "Strg+A" => "Ctrl+A",
        "Strg+M" => "Ctrl+M",
        "Strg+R" => "Ctrl+R",
        "Strg+Z" => "Ctrl+Z",
        k => k,
    }
}

fn trim_num(v: f64) -> String {
    let s = util::dec(v, 2);
    let s = s.trim_end_matches('0');
    s.trim_end_matches([',', '.']).to_string()
}

fn alt_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, VK_MENU};
    // (let go in another window, the key is still down for this one)
    unsafe { !GetFocus().is_invalid() && GetKeyState(VK_MENU.0 as i32) < 0 }
}

fn weight_label(w: u32) -> &'static str {
    crate::docs::weight_name(w)
}

/// Page size in millimetres, with the paper name when it is a common one.
fn paper(w_pt: f32, h_pt: f32) -> String {
    let (w, h) = ((w_pt / 72.0 * 25.4).round(), (h_pt / 72.0 * 25.4).round());
    let (a, b) = (w.min(h), w.max(h));
    let name = [(210.0, 297.0, "A4"), (148.0, 210.0, "A5"), (297.0, 420.0, "A3"), (216.0, 279.0, "Letter"), (216.0, 356.0, "Legal"), (105.0, 148.0, "A6")]
        .iter()
        .find(|(x, y, _)| (a - x).abs() <= 2.0 && (b - y).abs() <= 2.0)
        .map(|(_, _, n)| format!(" ({n})"))
        .unwrap_or_default();
    format!("{w:.0} × {h:.0} mm{name}")
}

/// A length with three significant digits (the file's own unit is not known).
fn num3(v: f32) -> String {
    let a = v.abs();
    let d = if a >= 100.0 { 0 } else if a >= 10.0 { 1 } else { 2 };
    format!("{v:.d$}").replace('.', if crate::util::german() { "," } else { "." })
}

fn kind_glyph(k: Kind) -> char {
    match k {
        Kind::Video => '\u{E714}',
        Kind::Audio => '\u{E8D6}',
        Kind::Text | Kind::Doc => '\u{E8A5}',
        Kind::Font => '\u{E8D2}',
        Kind::Archive => '\u{F012}',
        Kind::Disc => '\u{E958}',
        Kind::Model => '\u{F158}',
        _ => '\u{E91B}',
    }
}

fn gr_max(g: &Option<crate::app::Grid>) -> f32 {
    g.as_ref().map(|g| g.max).unwrap_or(0.0)
}

/// Widths of a group's heading and of the small text at its right: side by side, never over each
/// other. In a narrow window the small text is cut, and left out when hardly any of it would show.
fn head_widths(width: f32, title: f32, sub: f32) -> (f32, f32) {
    const APART: f32 = 14.0;
    let left = width - title - APART;
    if left >= sub {
        (title, sub)
    } else if left >= 70.0 {
        (title, left)
    } else {
        (title.min(width), 0.0)
    }
}

fn thumb_shown(cache: &std::collections::HashMap<(std::path::PathBuf, u32), Option<(windows::Win32::Graphics::Direct2D::ID2D1Bitmap1, u32, u32)>>, path: &std::path::Path, px: u32) -> bool {
    cache.get(&(path.to_path_buf(), px)).is_some_and(|t| t.is_some())
}

/// Year and month (local time) of a file time.
/// Fingerprint of the files' times in list order: the month groups depend on nothing else.
fn month_key(times: impl Iterator<Item = u64>) -> u64 {
    times.fold(0xcbf2_9ce4_8422_2325u64, |h, t| (h ^ t).wrapping_mul(0x100_0000_01b3)).wrapping_add(1)
}

/// The files by month, newest first: (month, how many, list indices).
fn month_groups(times: &[u64]) -> Vec<(String, String, Vec<usize>)> {
    let mut groups: Vec<(String, String, Vec<usize>)> = Vec::new();
    let mut idx: Vec<usize> = (0..times.len()).collect();
    idx.sort_by_key(|&i| std::cmp::Reverse(times[i]));
    let mut last: Option<(u16, u16)> = None;
    for i in idx {
        let ym = year_month(times[i]);
        if last != Some(ym) {
            last = Some(ym);
            groups.push((month_name(ym), String::new(), Vec::new()));
        }
        groups.last_mut().unwrap().2.push(i);
    }
    for gp in &mut groups {
        gp.1 = group_size(gp.2.len());
    }
    groups
}

fn group_size(n: usize) -> String {
    format!("{n} {}", if n == 1 { tx("Datei", "file") } else { tx("Dateien", "files") })
}

fn year_month(ft: u64) -> (u16, u16) {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() {
            return (0, 0);
        }
    }
    (l.wYear, l.wMonth)
}

fn month_name((y, m): (u16, u16)) -> String {
    if y == 0 {
        return tx("Ohne Datum", "No date").into();
    }
    const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let names = if util::german() { DE } else { EN };
    format!("{} {y}", names[(m.clamp(1, 12) - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interface_size_steps() {
        use super::next_ui_size;
        assert_eq!(next_ui_size(130, 1), Some(150));
        assert_eq!(next_ui_size(130, -1), Some(115));
        // the ends stay, and part of a notch does nothing
        assert_eq!(next_ui_size(175, 1), None);
        assert_eq!(next_ui_size(100, -1), None);
        assert_eq!(next_ui_size(130, 0), None);
    }

    #[test]
    fn a_groups_heading_and_its_size_never_overlap() {
        // plenty of room, less than both need, hardly any
        for width in [900.0f32, 300.0, 200.0, 120.0] {
            let (t, s) = super::head_widths(width, 150.0, 230.0);
            assert!(t + s <= width && t > 0.0, "{width}: {t} + {s}");
        }
        assert_eq!(super::head_widths(900.0, 150.0, 230.0), (150.0, 230.0));
        assert_eq!(super::head_widths(200.0, 150.0, 230.0), (150.0, 0.0));
    }

    #[test]
    fn tall_pdf_pages_render_narrower() {
        assert_eq!(page_width(1024, 612.0, 792.0), 1024);
        // a page 20 times as tall as wide: 1024 wide would be 20480 tall
        let w = page_width(1024, 600.0, 12_000.0);
        assert!(w < 1024 && (w as f32 * 20.0) <= 16384.0, "{w}");
        assert!(page_width(1024, 1.0, 1e9) >= 16);
    }

    #[test]
    fn month_groups_follow_their_files() {
        // two months, newest first; the fingerprint changes when a file moves or gets a new time
        let jan = 133_800_000_000_000_000u64;
        let feb = jan + 31 * 24 * 3600 * 10_000_000;
        let g = month_groups(&[jan, feb, jan]);
        assert_eq!(g.iter().map(|x| x.2.clone()).collect::<Vec<_>>(), vec![vec![1], vec![0, 2]]);
        let k = month_key([jan, feb, jan].into_iter());
        assert_eq!(k, month_key([jan, feb, jan].into_iter()));
        assert_ne!(k, month_key([feb, jan, jan].into_iter()));
        assert_ne!(k, month_key([jan, feb].into_iter()));
    }
}
