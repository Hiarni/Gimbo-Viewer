//! "All details" for the info panel: everything Windows knows about a file
//! (photo, picture, media and document properties with their own names),
//! plus file data. Read on a worker thread; nothing here runs while painting.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::core::Interface;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyDescription, IPropertyStore, PSFormatForDisplayAlloc, PSGetPropertyDescription, SHGetPropertyStoreFromParsingName, GPS_BESTEFFORT,
    GPS_OPENSLOWITEM, PDFF_DEFAULT, PDTF_ISVIEWABLE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::PWSTR;

use crate::util;

/// Groups, in the order the panel shows them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Description,
    Photo,
    Picture,
    Place,
    Media,
    Other,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Description => util::tx("BESCHREIBUNG", "DESCRIPTION"),
            Group::Photo => util::tx("FOTO", "PHOTO"),
            Group::Picture => util::tx("BILDDATEN", "PICTURE DATA"),
            Group::Place => util::tx("ORT (FOTODATEN)", "PLACE (PHOTO DATA)"),
            Group::Media => util::tx("MEDIEN", "MEDIA"),
            Group::Other => util::tx("WEITERE ANGABEN", "MORE"),
        }
    }

    fn of(canonical: &str) -> Group {
        let c = canonical;
        if c.starts_with("System.Photo.") {
            Group::Photo
        } else if c.starts_with("System.Image.") {
            Group::Picture
        } else if c.starts_with("System.GPS.") {
            Group::Place
        } else if ["System.Media.", "System.Video.", "System.Audio.", "System.Music.", "System.DRM."].iter().any(|p| c.starts_with(p)) {
            Group::Media
        } else if [
            "System.Title",
            "System.Subject",
            "System.Author",
            "System.Keywords",
            "System.Comment",
            "System.Rating",
            "System.Copyright",
            "System.ApplicationName",
            "System.Document.",
            "System.Company",
            "System.Category",
        ]
        .iter()
        .any(|p| c.starts_with(p))
        {
            Group::Description
        } else {
            Group::Other
        }
    }
}

pub struct Prop {
    pub group: Group,
    pub name: String,
    pub value: String,
}

/// Results of the worker, read by the painter: (file, properties).
/// The file asked for, and its properties once read.
pub type Shared = Arc<Mutex<Option<(PathBuf, Option<Vec<Prop>>)>>>;
/// Checksum of a file: `None` while it is being computed.
pub type SharedSum = Arc<Mutex<Option<(PathBuf, Option<String>)>>>;

/// File-system properties shown separately (or not at all) by the panel.
const SKIP: &[&str] = &[
    "System.ItemNameDisplay",
    "System.ItemNameDisplayWithoutExtension",
    "System.ItemFolderNameDisplay",
    "System.ItemFolderPathDisplay",
    "System.ItemFolderPathDisplayNarrow",
    "System.ItemPathDisplay",
    "System.ItemTypeText",
    "System.ItemType",
    "System.Size",
    "System.DateModified",
    "System.DateCreated",
    "System.DateAccessed",
    "System.FileAttributes",
    "System.FileName",
    "System.ParsingName",
    "System.ParsingPath",
    "System.SFGAOFlags",
    "System.Kind",
    "System.KindText",
    "System.PerceivedType",
    "System.ContentType",
    "System.FileExtension",
    "System.ThumbnailCacheId",
    "System.ZoneIdentifier",
    "System.OfflineAvailability",
    "System.OfflineStatus",
    "System.SharedWith",
    "System.ShareScope",
    "System.FileOwner",
    "System.ComputerName",
    "System.IsShared",
    "System.Link.TargetParsingPath",
    "System.NotUserContent",
    "System.Security.EncryptionOwnersDisplay",
    "System.StorageProviderUIStatus",
    "System.LastWriterPackageFamilyName",
    "System.AppZoneIdentifier",
];

/// Everything Windows can say about `path`, with the names Explorer uses.
pub fn read(path: &Path) -> Vec<Prop> {
    let mut out = Vec::new();
    unsafe {
        let w = util::wide(path);
        let Ok(store): windows::core::Result<IPropertyStore> = SHGetPropertyStoreFromParsingName(windows::core::PCWSTR(w.as_ptr()), None, GPS_BESTEFFORT | GPS_OPENSLOWITEM) else {
            return out;
        };
        let n = store.GetCount().unwrap_or(0).min(400);
        for i in 0..n {
            let mut key = PROPERTYKEY::default();
            if store.GetAt(i, &mut key).is_err() {
                continue;
            }
            let mut raw = std::ptr::null_mut();
            if PSGetPropertyDescription(&key, &IPropertyDescription::IID, &mut raw).is_err() || raw.is_null() {
                continue;
            }
            let desc = IPropertyDescription::from_raw(raw);
            let Some(canonical) = take(desc.GetCanonicalName().ok()) else { continue };
            if SKIP.contains(&canonical.as_str()) {
                continue;
            }
            // only what Windows itself would show a person
            if desc.GetTypeFlags(PDTF_ISVIEWABLE).map(|f| f.0 & PDTF_ISVIEWABLE.0 == 0).unwrap_or(true) {
                continue;
            }
            let Some(name) = take(desc.GetDisplayName().ok()) else { continue };
            let Ok(mut v) = store.GetValue(&key) else { continue };
            let shown = take(PSFormatForDisplayAlloc(&key, &v, PDFF_DEFAULT).ok());
            // (the value's strings and lists are the caller's to free)
            let _ = windows::Win32::System::Com::StructuredStorage::PropVariantClear(&mut v);
            let Some(mut value) = shown else { continue };
            // Windows puts direction marks into numbers and dates
            value.retain(|c| !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'));
            let value = value.trim().to_string();
            if value.is_empty() || name.trim().is_empty() {
                continue;
            }
            out.push(Prop { group: Group::of(&canonical), name, value: clip(value, 400) });
        }
    }
    out.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out.dedup_by(|a, b| a.group == b.group && a.name == b.name && a.value == b.value);
    out
}

fn take(p: Option<PWSTR>) -> Option<String> {
    let p = p?;
    if p.is_null() {
        return None;
    }
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn clip(mut s: String, max: usize) -> String {
    if s.chars().count() > max {
        s = s.chars().take(max).collect::<String>() + " …";
    }
    s
}

/// Reads the properties of `path` in the background; the panel repaints on `msg`.
pub fn fetch(path: PathBuf, out: Shared, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("details".into())
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let props = read(&path);
            if let Ok(mut g) = out.lock() {
                // only for the file still asked for: a slower earlier one must not take its place
                if g.as_ref().is_some_and(|(p, _)| *p == path) {
                    *g = Some((path, Some(props)));
                }
            }
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        })
        .ok();
}

/// Stands in place of a checksum that could not be made.
pub fn unreadable() -> &'static str {
    util::tx("nicht lesbar", "not readable")
}

/// SHA-256 of a file in the background.
pub fn checksum(path: PathBuf, out: SharedSum, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("checksum".into())
        .spawn(move || {
            // given up when the file is left (the window takes its request back) or another asked for
            let left = || out.lock().is_ok_and(|g| g.as_ref().is_none_or(|(p, _)| *p != path));
            let sum = crate::update::sha256_file(&path, &left).map(|s| s.to_ascii_uppercase()).unwrap_or_else(|| unreadable().to_string());
            if let Ok(mut g) = out.lock() {
                if g.as_ref().is_some_and(|(p, _)| *p == path) {
                    *g = Some((path, Some(sum)));
                }
            }
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        })
        .ok();
}

/// File data the panel shows under "File": exact size, dates, attributes.
pub fn file_rows(path: &Path) -> Vec<(String, String)> {
    use std::os::windows::fs::MetadataExt;
    let mut rows = vec![(util::tx("Pfad", "Path").to_string(), path.to_string_lossy().into_owned())];
    let Ok(m) = std::fs::metadata(path) else { return rows };
    rows.push((util::tx("Größe", "Size").to_string(), format!("{} ({} {})", util::fmt_bytes(m.len()), group_digits(m.len()), util::tx("Bytes", "bytes"))));
    for (k, t) in [
        (util::tx("Erstellt", "Created"), m.creation_time()),
        (util::tx("Geändert", "Modified"), m.last_write_time()),
        (util::tx("Letzter Zugriff", "Last access"), m.last_access_time()),
    ] {
        if t > 0 {
            rows.push((k.to_string(), crate::decode::fmt_filetime(t)));
        }
    }
    let a = m.file_attributes();
    let names: Vec<&str> = [
        (0x1, util::tx("schreibgeschützt", "read-only")),
        (0x2, util::tx("versteckt", "hidden")),
        (0x4, util::tx("System", "system")),
        (0x800, util::tx("komprimiert", "compressed")),
        (0x4000, util::tx("verschlüsselt", "encrypted")),
        (0x400000, util::tx("nur online", "online only")),
    ]
    .iter()
    .filter(|(bit, _)| a & bit != 0)
    .map(|(_, n)| *n)
    .collect();
    if !names.is_empty() {
        rows.push((util::tx("Attribute", "Attributes").to_string(), names.join(" · ")));
    }
    rows
}

pub fn group_digits(v: u64) -> String {
    let s = v.to_string();
    let sep = if util::german() { '.' } else { ',' };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digits_grouped() {
        let s = group_digits(1234567);
        assert!(s == "1.234.567" || s == "1,234,567");
        assert_eq!(group_digits(999), "999");
    }
    #[test]
    fn groups_by_name() {
        assert_eq!(Group::of("System.Photo.FNumber"), Group::Photo);
        assert_eq!(Group::of("System.GPS.Latitude"), Group::Place);
        assert_eq!(Group::of("System.Video.FrameRate"), Group::Media);
        assert_eq!(Group::of("System.Author"), Group::Description);
        assert_eq!(Group::of("System.Something"), Group::Other);
    }
}
