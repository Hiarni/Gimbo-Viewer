//! Files that are neither pictures nor media: text and code, fonts, and everything
//! Windows has a preview for (PDF, Office, XPS, mail …).

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CoCreateInstance, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithStream};
use windows::Win32::UI::Shell::{
    ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION, AssocQueryStringW, IInitializeWithItem, IPreviewHandler, IPreviewHandlerVisuals, IShellItem,
    SHCreateItemFromParsingName, SHCreateStreamOnFileEx,
};
use windows::core::{GUID, Interface, PCWSTR, w};

use crate::util::{self, tx};

// ============================================================ text

pub const TEXT: &[&str] = &[
    "txt", "text", "md", "markdown", "json", "jsonc", "json5", "geojson", "xml", "csv", "tsv", "log", "ini", "cfg", "conf", "toml", "yaml", "yml",
    "rs", "c", "h", "cpp", "hpp", "cc", "cxx", "cs", "java", "kt", "kts", "py", "pyw", "js", "mjs", "cjs", "ts", "jsx", "tsx", "css", "scss",
    "less", "htm", "html", "xhtml", "sh", "bash", "zsh", "ps1", "psm1", "psd1", "bat", "cmd", "lua", "go", "rb", "php", "sql", "gradle",
    "properties", "reg", "srt", "vtt", "ass", "ssa", "nfo", "diff", "patch", "csproj", "vbproj", "vcxproj", "props", "targets", "sln", "xaml",
    "plist", "gitignore", "gitattributes", "editorconfig", "env", "dockerfile", "makefile", "cmake", "swift", "dart", "r", "pl", "pm", "vb",
    "vbs", "fs", "fsx", "ex", "exs", "erl", "hs", "clj", "scala", "groovy", "tex", "bib", "rst", "adoc", "org", "asm", "s", "m", "mm", "zig",
    "nim", "v", "sv", "vhd", "vhdl", "glsl", "hlsl", "frag", "vert", "wgsl", "proto", "graphql", "gql", "lock", "sum", "mod", "nix", "tf",
    "hcl", "ahk", "au3", "inf", "manifest", "url", "desktop", "service", "m3u8",
];

pub const FONT: &[&str] = &["ttf", "otf", "ttc", "otc"];

/// What Windows shows through preview handlers (when the apps for them are installed).
pub const PREVIEW: &[&str] = &[
    "pdf", "xps", "oxps", "doc", "docx", "docm", "dot", "dotx", "rtf", "odt", "xls", "xlsx", "xlsm", "xlsb", "ods", "ppt", "pptx", "pptm", "pps",
    "ppsx", "odp", "vsd", "vsdx", "msg", "eml", "one", "pub", "mpp",
];

pub struct TextDoc {
    /// the rows shown: the file's lines, a very long one in pieces
    pub lines: Vec<String>,
    /// the file's line number of each row; 0 for a row that goes on from the one before
    pub num: Vec<u32>,
    /// how the bytes were read (UTF-8, UTF-16, Windows-1252)
    pub encoding: &'static str,
    pub cut: bool,
    pub kind: &'static str,
    /// the widest row, in widths of one narrow character (wide ones count as an em)
    pub widest: f32,
}

/// Which text (or 3D model) is wanted now: raised for every file shown, a read for an older one stops early
/// (holding → through a folder of big logs on a NAS would read every one of them whole).
pub static TEXT_WANTED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Up to 16 MB of a text file, in whatever encoding it has.
pub fn load_text(path: &Path, wanted: u64) -> Option<TextDoc> {
    use std::io::Read;
    let still = || TEXT_WANTED.load(std::sync::atomic::Ordering::Relaxed) == wanted;
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let max = 16 * 1024 * 1024;
    let mut data = Vec::with_capacity(len.min(max) as usize);
    // in pieces of 1 MB, asked between them whether it is still wanted
    let mut part = f.by_ref().take(max);
    loop {
        if !still() {
            return None;
        }
        let n = part.by_ref().take(1 << 20).read_to_end(&mut data).ok()?;
        if n == 0 {
            break;
        }
    }
    if !still() {
        return None;
    }
    let cut = len > max;
    let (text, encoding) = decode_text(&data, cut);
    let ext = util::ext_lower(path);
    let text = if matches!(ext.as_str(), "json" | "geojson") { pretty_json(&text).unwrap_or(text) } else { text };
    // tabs stay tabs (copied into a table or a Makefile they must be there), drawn four
    // characters wide
    let (lines, num) = rows(split_lines(&text).map(str::to_string));
    let widest = lines.iter().map(|l| row_width(l)).fold(0.0, f32::max);
    Some(TextDoc { lines, num, encoding, cut, kind: kind_name(&ext), widest })
}

/// Lines ended by CR LF (Windows), LF (Unix) or a lone CR (old Mac, CSV from Excel for Mac).
fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let t = rest?;
        match t.find(['\r', '\n']) {
            Some(i) => {
                let skip = if t[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = Some(&t[i + skip..]);
                Some(&t[..i])
            }
            None => {
                rest = None;
                Some(t)
            }
        }
    })
}

/// A row's width in narrow characters of the monospaced font: CJK, full-width forms and emoji
/// take a whole em, about 1.6 of them.
pub fn row_width(s: &str) -> f32 {
    s.chars()
        .map(|c| {
            let wide = matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD);
            if c == '\t' {
                4.0
            } else if wide {
                1.0 / 0.62
            } else {
                1.0
            }
        })
        .sum()
}

impl TextDoc {
    /// Lines of the file (not rows).
    pub fn line_count(&self) -> usize {
        self.num.iter().filter(|&&n| n > 0).count()
    }
}

/// Above this a line is minified code or data: shown in pieces of about a screen's width, as one
/// line of megabytes could not be scrolled through and would be laid out again every frame.
const LONG_LINE: usize = 4000;
const PIECE: usize = 200;

fn rows(lines: impl Iterator<Item = String>) -> (Vec<String>, Vec<u32>) {
    let (mut out, mut num) = (Vec::new(), Vec::new());
    for (i, l) in lines.enumerate() {
        let n = (i + 1).min(u32::MAX as usize) as u32;
        if l.len() <= LONG_LINE {
            out.push(l);
            num.push(n);
            continue;
        }
        let chars: Vec<char> = l.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let mut end = (at + PIECE).min(chars.len());
            // after a space or a separator, when there is one near the end
            if end < chars.len() {
                if let Some(k) = (at + PIECE * 3 / 4..end).rev().find(|&k| matches!(chars[k], ' ' | ',' | ';' | '{' | '}' | '>')) {
                    end = k + 1;
                }
            }
            out.push(chars[at..end].iter().collect());
            num.push(if at == 0 { n } else { 0 });
            at = end;
        }
    }
    (out, num)
}

fn kind_name(ext: &str) -> &'static str {
    match ext {
        "md" | "markdown" => "Markdown",
        "json" | "jsonc" | "json5" | "geojson" => "JSON",
        "xml" | "xaml" | "plist" | "csproj" | "vbproj" | "vcxproj" | "props" | "targets" | "manifest" => "XML",
        "csv" | "tsv" => tx("Tabelle (CSV)", "Table (CSV)"),
        "log" => "Log",
        "ini" | "cfg" | "conf" | "toml" | "yaml" | "yml" | "env" | "properties" | "inf" | "reg" => tx("Einstellungen", "Settings"),
        "htm" | "html" | "xhtml" => "HTML",
        "srt" | "vtt" | "ass" | "ssa" => tx("Untertitel", "Subtitles"),
        "txt" | "text" | "nfo" => "Text",
        _ => tx("Quelltext", "Source code"),
    }
}

/// `cut`: the data ends at the size limit, maybe inside a character.
pub fn decode_text(data: &[u8], cut: bool) -> (String, &'static str) {
    if let Some(rest) = data.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), "UTF-8");
    }
    if data.len() >= 2 && (data[..2] == [0xFF, 0xFE] || data[..2] == [0xFE, 0xFF]) {
        let le = data[0] == 0xFF;
        let units: Vec<u16> = data[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        return (String::from_utf16_lossy(&units), if le { "UTF-16 LE" } else { "UTF-16 BE" });
    }
    match std::str::from_utf8(data) {
        Ok(s) => (s.to_string(), "UTF-8"),
        // a cut in the middle of a character at the 16 MB border is still UTF-8
        Err(e) if cut && e.valid_up_to() + 4 >= data.len() => (String::from_utf8_lossy(data).into_owned(), "UTF-8"),
        // a UTF-8 text with a few stray bytes (one ANSI line in a log) stays UTF-8: one wrong
        // byte must not turn every ä of it into Ã¤
        Err(_) if mostly_utf8(data) => (String::from_utf8_lossy(data).into_owned(), "UTF-8"),
        Err(_) => (data.iter().map(|&b| cp1252(b)).collect(), "Windows-1252"),
    }
}

/// More real UTF-8 characters beyond ASCII than broken bytes (ANSI text has next to none of them).
fn mostly_utf8(data: &[u8]) -> bool {
    let (mut good, mut bad) = (0usize, 0usize);
    for c in data.utf8_chunks() {
        good += c.valid().chars().filter(|ch| !ch.is_ascii()).count();
        bad += c.invalid().len();
    }
    good > 0 && bad <= good / 4
}

fn cp1252(b: u8) -> char {
    const HI: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018,
        0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    if (0x80..0xA0).contains(&b) { char::from_u32(HI[(b - 0x80) as usize] as u32).unwrap_or('?') } else { b as char }
}

/// JSON on one long line gets lines and indents (strings stay as they are).
pub fn pretty_json(s: &str) -> Option<String> {
    let t = s.trim();
    if !(t.starts_with('{') || t.starts_with('[')) || t.lines().count() > 3 || t.len() < 200 {
        return None;
    }
    let mut out = String::with_capacity(t.len() * 2);
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    // indents stop growing at 32 levels: 100,000 nested brackets would otherwise make gigabytes
    let nl = |out: &mut String, d: usize| {
        out.push('\n');
        for _ in 0..d.min(32) {
            out.push_str("  ");
        }
    };
    // every bracket or comma brings a line with its indent: crafted JSON of brackets only grows
    // about 66 times (16 MB to a gigabyte); past this it is shown as it is
    let most = t.len() * 8 + (8 << 20);
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if out.len() > most {
            return None;
        }
        let c = chars[i];
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '{' | '[' => {
                // empty {} and [] stay together
                let close = if c == '{' { '}' } else { ']' };
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == close {
                    out.push(c);
                    out.push(close);
                    i = j + 1;
                    continue;
                }
                out.push(c);
                depth += 1;
                nl(&mut out, depth);
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                nl(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                nl(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            _ => out.push(c),
        }
        i += 1;
    }
    Some(out)
}

// ============================================================ fonts

pub struct FontDoc {
    pub collection: IDWriteFontCollection,
    /// (family, face, weight, italic)
    pub faces: Vec<(String, String, u32, bool)>,
    pub version: String,
    pub designer: String,
    pub copyright: String,
}

pub fn load_font(dw: &IDWriteFactory, path: &Path) -> Option<FontDoc> {
    unsafe {
        let f5: IDWriteFactory5 = dw.cast().ok()?;
        let w = util::wide(path);
        let file = f5.CreateFontFileReference(PCWSTR(w.as_ptr()), None).ok()?;
        let b: IDWriteFontSetBuilder1 = f5.CreateFontSetBuilder().ok()?.cast().ok()?;
        b.AddFontFile(&file).ok()?;
        let set = b.CreateFontSet().ok()?;
        let coll1 = f5.CreateFontCollectionFromFontSet(&set).ok()?;
        let collection: IDWriteFontCollection = coll1.cast().ok()?;
        let mut faces = Vec::new();
        let (mut version, mut designer, mut copyright) = (String::new(), String::new(), String::new());
        for fi in 0..collection.GetFontFamilyCount() {
            let Ok(fam) = collection.GetFontFamily(fi) else { continue };
            let family = fam.GetFamilyNames().ok().map(|n| best_name(&n)).unwrap_or_default();
            for i in 0..fam.GetFontCount() {
                let Ok(font) = fam.GetFont(i) else { continue };
                let face = font.GetFaceNames().ok().map(|n| best_name(&n)).unwrap_or_default();
                let italic = font.GetStyle() != DWRITE_FONT_STYLE_NORMAL;
                faces.push((family.clone(), face, font.GetWeight().0 as u32, italic));
                if version.is_empty() {
                    version = info_string(&font, DWRITE_INFORMATIONAL_STRING_VERSION_STRINGS);
                    designer = info_string(&font, DWRITE_INFORMATIONAL_STRING_DESIGNER);
                    if designer.is_empty() {
                        designer = info_string(&font, DWRITE_INFORMATIONAL_STRING_MANUFACTURER);
                    }
                    copyright = info_string(&font, DWRITE_INFORMATIONAL_STRING_COPYRIGHT_NOTICE);
                }
            }
        }
        if faces.is_empty() {
            return None;
        }
        faces.truncate(64);
        Some(FontDoc { collection, faces, version, designer, copyright })
    }
}

fn info_string(font: &IDWriteFont, id: DWRITE_INFORMATIONAL_STRING_ID) -> String {
    unsafe {
        let mut s = None;
        let mut exists = windows::core::BOOL(0);
        if font.GetInformationalStrings(id, &mut s, &mut exists).is_ok() && exists.as_bool() {
            if let Some(s) = s {
                return best_name(&s);
            }
        }
    }
    String::new()
}

/// The name in the user's language, else English, else the first.
fn best_name(n: &IDWriteLocalizedStrings) -> String {
    unsafe {
        let mut idx = 0u32;
        let mut exists = windows::core::BOOL(0);
        let loc = if util::german() { w!("de-de") } else { w!("en-us") };
        if n.FindLocaleName(loc, &mut idx, &mut exists).is_err() || !exists.as_bool() {
            let _ = n.FindLocaleName(w!("en-us"), &mut idx, &mut exists);
            if !exists.as_bool() {
                idx = 0;
            }
        }
        let len = n.GetStringLength(idx).unwrap_or(0);
        let mut buf = vec![0u16; len as usize + 1];
        if n.GetString(idx, &mut buf).is_err() {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

pub fn weight_name(w: u32) -> &'static str {
    match w {
        0..=149 => "Thin",
        150..=249 => "ExtraLight",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "SemiBold",
        650..=749 => "Bold",
        750..=849 => "ExtraBold",
        _ => "Black",
    }
}

// ============================================================ Windows preview handlers

pub struct Preview {
    handler: IPreviewHandler,
}

/// The preview handler Windows has registered for this extension, if any.
pub fn preview_handler(ext: &str) -> Option<GUID> {
    if ext.is_empty() {
        return None;
    }
    let e = util::wide(format!(".{ext}"));
    let mut buf = [0u16; 64];
    let mut len = buf.len() as u32;
    unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_DEFAULTTOSTAR,
            ASSOCSTR_SHELLEXTENSION,
            PCWSTR(e.as_ptr()),
            w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}"),
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
        .ok()
        .ok()?;
    }
    let s = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
    GUID::try_from(s.trim_matches(|c| c == '{' || c == '}')).ok()
}

impl Preview {
    /// Shows `path` in `host` (a child window) through Windows' own preview.
    pub fn open(path: &Path, host: HWND, r: RECT, dark_bg: u32) -> Result<Preview, String> {
        let ext = util::ext_lower(path);
        let clsid = preview_handler(&ext).ok_or_else(|| tx("Windows hat für diesen Dateityp keine Vorschau", "Windows has no preview for this file type").to_string())?;
        unsafe {
            // in Windows' own preview process (prevhost) as Explorer does: a handler crashing on
            // a broken file takes only that process down; only one that cannot run there comes in
            let handler: IPreviewHandler = match CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) {
                Ok(h) => h,
                Err(e) => {
                    util::trace(&format!("Vorschau nicht im eigenen Prozess ({e}), im Programm"));
                    CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER).map_err(|e| format!("{} ({e})", tx("Die Vorschau startet nicht", "The preview does not start")))?
                }
            };
            let w = util::wide(path);
            let ok = if let Ok(i) = handler.cast::<IInitializeWithFile>() {
                i.Initialize(PCWSTR(w.as_ptr()), STGM_READ.0).is_ok()
            } else if let Ok(i) = handler.cast::<IInitializeWithItem>() {
                match SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(w.as_ptr()), None) {
                    Ok(item) => i.Initialize(&item, STGM_READ.0).is_ok(),
                    Err(_) => false,
                }
            } else if let Ok(i) = handler.cast::<IInitializeWithStream>() {
                match SHCreateStreamOnFileEx(PCWSTR(w.as_ptr()), STGM_READ.0, 0, false, None) {
                    Ok(stream) => i.Initialize(&stream, STGM_READ.0).is_ok(),
                    Err(_) => false,
                }
            } else {
                false
            };
            if !ok {
                return Err(tx("Die Vorschau kann die Datei nicht öffnen", "The preview cannot open the file").into());
            }
            if let Ok(v) = handler.cast::<IPreviewHandlerVisuals>() {
                let _ = v.SetBackgroundColor(windows::Win32::Foundation::COLORREF(dark_bg));
                let _ = v.SetTextColor(windows::Win32::Foundation::COLORREF(0x00E8E8E8));
            }
            handler.SetWindow(host, &r).map_err(|e| e.to_string())?;
            handler.DoPreview().map_err(|e| format!("{} ({e})", tx("Die Vorschau zeigt nichts", "The preview shows nothing")))?;
            Ok(Preview { handler })
        }
    }

    pub fn set_rect(&self, r: RECT) {
        unsafe {
            let _ = self.handler.SetRect(&r);
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        unsafe {
            let _ = self.handler.Unload();
        }
    }
}

/// A file opened from a shortcut (.lnk) goes to its target.
pub fn resolve_link(path: &Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::{IPersistFile, STGM};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        let w = util::wide(path);
        pf.Load(PCWSTR(w.as_ptr()), STGM(0)).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        (n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    }
}

/// svgz: the SVG inside the gzip wrapper.
pub fn gunzip(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 18 || data[0] != 0x1F || data[1] != 0x8B || data[2] != 8 {
        return None;
    }
    let flags = data[3];
    let mut p = 10usize;
    if flags & 4 != 0 {
        let x = u16::from_le_bytes([*data.get(p)?, *data.get(p + 1)?]) as usize;
        p += 2 + x;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            p += data.get(p..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        p += 2;
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(data.get(p..)?, 64 * 1024 * 1024).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn wide_characters_count_wider() {
        assert_eq!(row_width("abc"), 3.0);
        assert_eq!(row_width("\tx"), 5.0);
        // CJK and emoji take an em: a Japanese line reaches further than its letter count
        assert!(row_width("日本語") > 4.5);
        assert!(row_width("😀") > 1.5);
    }

    use super::*;
    #[test]
    fn long_lines_come_in_pieces() {
        let long = "a,".repeat(5000);
        let (rows, num) = rows(["kurz".to_string(), long.clone(), "ende".to_string()].into_iter());
        assert!(rows.len() > 40);
        assert!(rows.iter().all(|r| r.chars().count() <= PIECE));
        assert_eq!(rows[1..rows.len() - 1].concat(), long);
        assert_eq!((num[0], num[1], num[2], *num.last().unwrap()), (1, 2, 0, 3));
        // copied, the pieces are one line again
        let t = TextDoc { lines: rows, num, encoding: "UTF-8", cut: false, kind: "Text", widest: 0.0 };
        assert_eq!(t.line_count(), 3);
        let end = crate::textsel::TPos { line: t.lines.len() - 1, ch: 4 };
        let all = crate::textsel::cut_lines(&t.lines, crate::textsel::TPos { line: 0, ch: 0 }, end, |l| t.num[l] == 0);
        assert_eq!(all, format!("kurz\r\n{long}\r\nende"));
    }
    #[test]
    fn every_kind_of_line_end() {
        let lines: Vec<&str> = split_lines("a\r\nb\nc\rd\r\re").collect();
        assert_eq!(lines, ["a", "b", "c", "d", "", "e"]);
        assert_eq!(split_lines("").collect::<Vec<_>>(), [""]);
        assert_eq!(split_lines("x\n").collect::<Vec<_>>(), ["x", ""]);
    }

    #[test]
    fn deep_json_stays_small() {
        let deep = "[".repeat(100_000);
        let out = pretty_json(&deep).unwrap();
        assert!(out.len() < deep.len() * 70, "{} bytes", out.len());
        // 2 MB of brackets would become 130 MB: left as it is
        assert!(pretty_json(&"[".repeat(2 << 20)).is_none());
        let commas = format!("[{}1]", "1,".repeat(1 << 20));
        assert!(pretty_json(&commas).is_some());
    }
    #[test]
    fn encodings() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhi", false).1, "UTF-8");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'h', 0, b'i', 0], false).0, "hi");
        let (s, e) = decode_text(b"Gr\xFC\xDFe \x80", false);
        assert_eq!(e, "Windows-1252");
        assert_eq!(s, "Grüße €");
        // an ANSI umlaut near the end of a short file is not a cut character
        assert_eq!(decode_text(b"Viele Gr\xFC\xDFe", false), ("Viele Grüße".to_string(), "Windows-1252"));
        // cut at the limit inside a UTF-8 character: still UTF-8
        assert_eq!(decode_text(b"Gr\xC3\xBC\xC3", true).1, "UTF-8");
        // a UTF-8 log with one stray ANSI byte stays UTF-8
        let (s, e) = decode_text("Größe ä ö ü ß é Grüße Maß\n".repeat(3).as_bytes().iter().chain(b"M\xFCller\n").copied().collect::<Vec<_>>().as_slice(), false);
        assert_eq!(e, "UTF-8");
        assert!(s.starts_with("Größe ä") && s.ends_with("M\u{FFFD}ller\n"), "{s}");
    }
    #[test]
    fn json_pretty() {
        let long = format!("{{\"a\":[1,2,{{}}],\"b\":\"x,y{{\",\"c\":\"{}\"}}", "z".repeat(220));
        let p = pretty_json(&long).unwrap();
        assert!(p.starts_with("{\n  \"a\": [\n    1,"));
        assert!(p.contains("\"x,y{\""));
        assert!(p.contains("{}"));
    }
    #[test]
    fn gzip_roundtrip() {
        let raw = b"<svg xmlns='http://www.w3.org/2000/svg'/>".repeat(4);
        let deflated = miniz_oxide::deflate::compress_to_vec(&raw, 6);
        let mut gz = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
        gz.extend_from_slice(&deflated);
        gz.extend_from_slice(&[0; 8]);
        assert_eq!(gunzip(&gz).unwrap(), raw);
    }
}
