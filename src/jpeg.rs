//! Small EXIF helpers for JPEG: read the orientation and write it, so a turned photo is saved
//! without decoding and encoding it again (lossless).

/// True when the bytes start like a JPEG file.
pub fn is_jpeg(data: &[u8]) -> bool {
    data.len() > 4 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF
}

// ---------------------------------------------------------------- EXIF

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
        if u16_at(e)? == 0x0112 && u16_at(e + 2)? == 3 {
            return Some((e + 8, be));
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
            // EXIF without the tag: replace this segment by a new minimal one would lose data;
            // put a separate minimal block in front instead (readers take the first)
            break;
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
    if data.get(3) == Some(&0xE0) {
        insert = 2 + 2 + u16::from_be_bytes([data[4], data[5]]) as usize;
        out.extend_from_slice(&data[2..insert]);
    }
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((seg.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&seg);
    out.extend_from_slice(&data[insert..]);
    Some(out)
}

#[cfg(test)]
mod tests {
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
