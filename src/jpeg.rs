//! Small EXIF helpers for JPEG: read the orientation and write it, so a turned photo is saved
//! without decoding and encoding it again (lossless).

/// True when the bytes start like a JPEG file.
pub fn is_jpeg(data: &[u8]) -> bool {
    data.len() > 4 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF
}

/// Width and height from the frame header.
pub fn size(data: &[u8]) -> Option<(u16, u16)> {
    let mut pos = 2;
    loop {
        let s = data.get(pos..pos + 9)?;
        if s[0] != 0xFF {
            return None;
        }
        if matches!(s[1], 0xC0..=0xCF) && !matches!(s[1], 0xC4 | 0xC8 | 0xCC) {
            return Some((u16::from_be_bytes([s[7], s[8]]), u16::from_be_bytes([s[5], s[6]])));
        }
        pos += 2 + u16::from_be_bytes([s[2], s[3]]) as usize;
    }
}

// ---------------------------------------------------------------- EXIF

/// The orientation a JPEG file's own EXIF block names (None when it names none).
pub fn orientation_tag(data: &[u8]) -> Option<u16> {
    let mut pos = 2;
    while pos + 4 <= data.len() && data[pos] == 0xFF {
        let marker = data[pos + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if let Some(seg) = data.get(pos + 4..pos + 2 + len) {
            if marker == 0xE1 && seg.starts_with(b"Exif\0\0") {
                return find_orientation(&seg[6..]).map(|_| exif_orientation(seg));
            }
        }
        pos += 2 + len;
    }
    None
}

/// Where the orientation value sits in a TIFF/EXIF block: (offset of the value, big endian).
fn find_orientation(tiff: &[u8]) -> Option<(usize, bool)> {
    let be = match tiff.get(0..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |o: usize| tiff.get(o..o + 2).map(|b| if be { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
    let u32_at = |o: usize| tiff.get(o..o + 4).map(|b| if be { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) });
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    for i in 0..n.min(512) {
        let e = ifd + 2 + i * 12;
        // (a few programs write it as a 32 bit number)
        let kind = u16_at(e + 2)?;
        if u16_at(e)? == 0x0112 && (kind == 3 || kind == 4) {
            // the value itself must be inside the block: a cut-off entry would be written past it
            let at = if kind == 4 && be { e + 10 } else { e + 8 };
            u16_at(at)?;
            return Some((at, be));
        }
    }
    None
}

/// Orientation from an EXIF block (with or without the "Exif\0\0" start).
pub fn exif_orientation(exif: &[u8]) -> u16 {
    let tiff = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    find_orientation(tiff)
        .and_then(|(o, be)| tiff.get(o..o + 2).map(|b| if be { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) }))
        .filter(|v| (1..=8).contains(v))
        .unwrap_or(1)
}

/// Display transform of an EXIF orientation as a 2 × 2 matrix (screen coordinates, y down).
fn matrix(o: u16) -> [i32; 4] {
    match o {
        2 => [-1, 0, 0, 1],
        3 => [-1, 0, 0, -1],
        4 => [1, 0, 0, -1],
        5 => [0, 1, 1, 0],
        6 => [0, -1, 1, 0],
        7 => [0, -1, -1, 0],
        8 => [0, 1, -1, 0],
        _ => [1, 0, 0, 1],
    }
}

fn mul(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]]
}

/// The orientation after the shown picture (orientation `o`) was turned clockwise by quarter
/// turns and then mirrored horizontally, as the viewer shows it.
pub fn turned(o: u16, quarter_turns_cw: u8, mirror: bool) -> u16 {
    let mut m = matrix(o);
    for _ in 0..quarter_turns_cw % 4 {
        m = mul(matrix(6), m);
    }
    if mirror {
        m = mul(matrix(2), m);
    }
    (1..=8).find(|&k| matrix(k) == m).unwrap_or(1)
}

/// JPEG bytes with the EXIF orientation set to `o`: the value is patched in place, or a small
/// EXIF block is added. The compressed picture stays untouched (lossless).
pub fn with_orientation(data: &[u8], o: u16) -> Option<Vec<u8>> {
    if !is_jpeg(data) {
        return None;
    }
    let mut pos = 2;
    while pos + 4 <= data.len() {
        if data[pos] != 0xFF {
            return None;
        }
        let marker = data[pos + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        let seg = data.get(pos + 4..pos + 2 + len)?;
        if marker == 0xE1 && seg.starts_with(b"Exif\0\0") {
            let tiff_start = pos + 4 + 6;
            if let Some((off, be)) = find_orientation(&data[tiff_start..pos + 2 + len]) {
                let mut out = data.to_vec();
                let v = if be { o.to_be_bytes() } else { o.to_le_bytes() };
                out[tiff_start + off] = v[0];
                out[tiff_start + off + 1] = v[1];
                return Some(out);
            }
            // EXIF without the tag: added to this block (a second block in front would hide
            // the camera's data from readers that take only the first)
            return add_orientation(data, pos, len, o);
        }
        pos += 2 + len;
    }
    // minimal EXIF: big endian TIFF header, one IFD entry (orientation)
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM\0\x2A\0\0\0\x08");
    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend_from_slice(&0x0112u16.to_be_bytes());
    tiff.extend_from_slice(&3u16.to_be_bytes());
    tiff.extend_from_slice(&1u32.to_be_bytes());
    tiff.extend_from_slice(&o.to_be_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&0u32.to_be_bytes());
    let mut seg = b"Exif\0\0".to_vec();
    seg.extend_from_slice(&tiff);
    let mut out = Vec::with_capacity(data.len() + seg.len() + 4);
    out.extend_from_slice(&data[..2]);
    // after a JFIF APP0, if there is one
    let mut insert = 2;
    if let (Some(0xE0), Some(l)) = (data.get(3), data.get(4..6)) {
        insert = (2 + 2 + u16::from_be_bytes([l[0], l[1]]) as usize).min(data.len());
        out.extend_from_slice(&data[2..insert]);
    }
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((seg.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&seg);
    out.extend_from_slice(&data[insert..]);
    Some(out)
}

/// The EXIF block at `pos` (segment length `len`) with an orientation entry added: the first
/// list of entries is copied to the block's end with the new one in tag order, and the header
/// points there. Nothing else moves, so every other offset stays right.
fn add_orientation(data: &[u8], pos: usize, len: usize, o: u16) -> Option<Vec<u8>> {
    let tiff = data.get(pos + 10..pos + 2 + len)?;
    let be = match tiff.get(0..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let r16 = |b: &[u8]| if be { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) };
    let w16 = |v: u16| if be { v.to_be_bytes() } else { v.to_le_bytes() };
    let w32 = |v: u32| if be { v.to_be_bytes() } else { v.to_le_bytes() };
    let ifd = tiff.get(4..8).map(|b| if be { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) })? as usize;
    let n = r16(tiff.get(ifd..ifd + 2)?) as usize;
    if n > 512 {
        return None;
    }
    let entries = tiff.get(ifd + 2..ifd + 2 + n * 12)?;
    let next = tiff.get(ifd + 2 + n * 12..ifd + 6 + n * 12)?;
    let mut entry = Vec::with_capacity(12);
    entry.extend_from_slice(&w16(0x0112));
    entry.extend_from_slice(&w16(3));
    entry.extend_from_slice(&w32(1));
    entry.extend_from_slice(&w16(o));
    entry.extend_from_slice(&[0, 0]);
    let mut t = tiff.to_vec();
    if t.len() % 2 == 1 {
        t.push(0);
    }
    let at = t.len();
    t.extend_from_slice(&w16(n as u16 + 1));
    let mut placed = false;
    for e in entries.chunks_exact(12) {
        if !placed && r16(e) > 0x0112 {
            t.extend_from_slice(&entry);
            placed = true;
        }
        t.extend_from_slice(e);
    }
    if !placed {
        t.extend_from_slice(&entry);
    }
    t.extend_from_slice(next);
    t[4..8].copy_from_slice(&w32(at as u32));
    let seg_len = 2 + 6 + t.len();
    if seg_len > 0xFFFF {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() + seg_len - len);
    out.extend_from_slice(&data[..pos]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&(seg_len as u16).to_be_bytes());
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(&t);
    out.extend_from_slice(&data[pos + 2 + len..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn orientation_as_a_32_bit_number() {
        for (start, entry) in [(&b"MM\0*\0\0\0\x08\0\x01"[..], &b"\x01\x12\0\x04\0\0\0\x01\0\0\0\x06"[..]), (&b"II*\0\x08\0\0\0\x01\0"[..], &b"\x12\x01\x04\0\x01\0\0\0\x06\0\0\0"[..])] {
            let exif = [&b"Exif\0\0"[..], start, entry, &[0; 4]].concat();
            let mut d = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, exif.len() as u8 + 2];
            d.extend_from_slice(&exif);
            d.extend_from_slice(&[0xFF, 0xDA, 0, 2]);
            assert_eq!(super::orientation_tag(&d), Some(6));
            // changed in place, not a second entry beside it
            let t = super::with_orientation(&d, 3).unwrap();
            assert_eq!((super::orientation_tag(&t), t.len()), (Some(3), d.len()));
        }
    }

    #[test]
    fn cut_off_orientation_entry_is_not_written() {
        // EXIF whose only entry ends right after its type: the value lies past the block
        let mut d = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x16];
        d.extend_from_slice(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03");
        assert_eq!(super::find_orientation(&d[12..]), None);
        // a picture follows: its bytes must stay as they were
        let mut with_more = d.clone();
        with_more.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x04, 0xAA, 0xBB, 0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9]);
        if let Some(out) = super::with_orientation(&with_more, 6) {
            assert!(out.windows(4).any(|w| w == [0xFF, 0xDB, 0x00, 0x04]) && out.windows(2).any(|w| w == [0xAA, 0xBB]));
        }
        let _ = super::with_orientation(&d, 6);
    }

    use super::*;

    #[test]
    fn orientation_roundtrip() {
        // a fake JPEG: SOI, APP0, SOS, EOI
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xDA, 0, 2, 0xFF, 0xD9];
        let a = with_orientation(&jpg, 6).unwrap();
        let exif_at = a.windows(6).position(|w| w == b"Exif\0\0").unwrap();
        assert_eq!(exif_orientation(&a[exif_at..]), 6);
        let b = with_orientation(&a, 3).unwrap();
        assert_eq!(a.len(), b.len());
        assert_eq!(exif_orientation(&b[exif_at..]), 3);
    }

    #[test]
    fn exif_without_orientation_keeps_its_data() {
        // little endian EXIF with one entry (a 4-byte text "abc") and no orientation
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x0132u16.to_le_bytes());
        tiff.extend_from_slice(&2u16.to_le_bytes());
        tiff.extend_from_slice(&4u32.to_le_bytes());
        tiff.extend_from_slice(b"abc\0");
        tiff.extend_from_slice(&0u32.to_le_bytes());
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
        jpg.extend_from_slice(b"Exif\0\0");
        jpg.extend_from_slice(&tiff);
        jpg.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        let a = with_orientation(&jpg, 6).unwrap();
        assert_eq!(a.windows(6).filter(|w| w == b"Exif\0\0").count(), 1);
        assert_eq!(exif_orientation(&a[6..]), 6);
        assert!(a.windows(4).any(|w| w == b"abc\0"));
        assert!(a.ends_with(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]));
        // and turned again in place
        let b = with_orientation(&a, 3).unwrap();
        assert_eq!(a.len(), b.len());
        assert_eq!(exif_orientation(&b[6..]), 3);
    }

    #[test]
    fn tiny_file_does_not_crash() {
        assert!(with_orientation(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00], 6).is_some());
    }

    #[test]
    fn turning() {
        assert_eq!(turned(1, 1, false), 6);
        assert_eq!(turned(6, 1, false), 3);
        assert_eq!(turned(1, 3, false), 8);
        assert_eq!(turned(1, 0, true), 2);
        assert_eq!(turned(8, 1, false), 1);
        assert_eq!(turned(2, 0, true), 1);
        assert_eq!(turned(1, 1, true), 5);
    }

}
