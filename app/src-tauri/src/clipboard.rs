//! The clipboard note on the now line, and decoding the formats the platform hands over (CF_HDROP
//! file lists and CF_DIB headers on Windows, PNG images and URI lists on X11 and macOS).
//!
//! The OS work is in `platform`; this module holds the pure parts.

/// What kind of thing is on the clipboard and how big, read without its contents.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Summary {
    Private,
    /// Characters of text (from the size of the clipboard's text, not the text).
    Text(usize),
    Image(u32, u32),
    Files(usize),
}

/// The now line's clipboard note: "text, 640 characters". None when the clipboard is empty.
pub fn note(summary: Option<Summary>) -> Option<String> {
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    Some(match summary? {
        Summary::Private => "private".into(),
        Summary::Text(chars) => format!("text, {}", plural(chars, "character", "characters")),
        Summary::Image(w, h) => format!("image, {w}×{h}"),
        Summary::Files(n) => format!("files, {}", plural(n, "file", "files")),
    })
}

/// The most clipboard text that goes into a tool result or the history, in characters.
pub const MAX_TEXT_CHARS: usize = 50_000;

/// `text` cut to `MAX_TEXT_CHARS` characters (on a character boundary) with a short note of the
/// full length; unchanged when it fits.
pub fn cap_text(text: String) -> String {
    let Some((end, _)) = text.char_indices().nth(MAX_TEXT_CHARS) else {
        return text;
    };
    let total = text.chars().count();
    let mut out = text;
    out.truncate(end);
    out.push_str(&format!(
        "
(truncated, {total} characters in all)"
    ));
    out
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Width and height from a CF_DIB's header.
pub fn dib_size(dib: &[u8]) -> Option<(u32, u32)> {
    let w = i32_at(dib, 4)?;
    let h = i32_at(dib, 8)?;
    (w > 0 && h != 0).then(|| (w as u32, h.unsigned_abs()))
}

/// Width and height from a PNG's header (IHDR), without decoding it.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" || png.get(12..16)? != b"IHDR" {
        return None;
    }
    let be = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    Some((be(16)?, be(20)?))
}

/// A PNG as RGBA pixels.
#[cfg(target_os = "macos")]
pub fn decode_png(png: &[u8]) -> Option<RawImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let pixels = &buf[..frame.buffer_size()];
    let rgba = match frame.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(RawImage {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

/// Local file paths from a `text/uri-list` (or GNOME's `x-special/gnome-copied-files`, which
/// starts with a `copy` or `cut` line): `file://` URIs, percent-decoded. Other URIs are skipped.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
pub fn decode_uri_list(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|uri| {
            let rest = uri.strip_prefix("file://")?;
            // `file:///path` or `file://localhost/path`; another host isn't a local file.
            let path = &rest[rest.find('/')?..];
            let host = &rest[..rest.len() - path.len()];
            if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
                return None;
            }
            percent_decode(path)
        })
        .collect()
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg_attr(not(windows), allow(dead_code))]
/// File paths from a CF_HDROP (a DROPFILES header and a double-NUL-terminated list).
pub fn decode_hdrop(data: &[u8]) -> Vec<String> {
    let (Some(offset), Some(wide)) = (u32_at(data, 0), u32_at(data, 16)) else {
        return Vec::new();
    };
    let Some(list) = data.get(offset as usize..) else {
        return Vec::new();
    };
    let text = if wide != 0 {
        let units: Vec<u16> = list
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(list).into_owned()
    };
    text.split('\0')
        .take_while(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_on_a_char_boundary_with_a_note() {
        let short = "héllo".to_string();
        assert_eq!(cap_text(short.clone()), short);
        let exact = "é".repeat(MAX_TEXT_CHARS);
        assert_eq!(cap_text(exact.clone()), exact);
        let long = "é".repeat(MAX_TEXT_CHARS + 5);
        let out = cap_text(long);
        assert!(out.starts_with(&"é".repeat(MAX_TEXT_CHARS)));
        assert!(out.ends_with("(truncated, 50005 characters in all)"));
        assert_eq!(out.chars().filter(|c| *c == 'é').count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn decodes_file_lists() {
        let mut d = vec![0u8; 20];
        d[0..4].copy_from_slice(&20u32.to_le_bytes());
        d[16..20].copy_from_slice(&1u32.to_le_bytes());
        for unit in "C:\\a.txt\0D:\\b c.pdf\0\0".encode_utf16() {
            d.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_hdrop(&d), vec!["C:\\a.txt", "D:\\b c.pdf"]);
        assert!(decode_hdrop(&[1, 2]).is_empty());
    }

    #[test]
    fn decodes_uri_lists() {
        let list =
            "# a comment\r\nfile:///home/me/a%20b.txt\r\nfile://localhost/tmp/%C3%A9.png\r\n\
                    https://example.com/x\r\nfile://server/share/c\r\n";
        assert_eq!(
            decode_uri_list(list),
            vec!["/home/me/a b.txt", "/tmp/é.png"]
        );
        let gnome = "copy\nfile:///home/me/doc.pdf";
        assert_eq!(decode_uri_list(gnome), vec!["/home/me/doc.pdf"]);
        assert!(decode_uri_list("file:///bad%zz").is_empty());
    }

    #[test]
    fn reads_png_images_and_their_size() {
        let image = crate::platform::RawImage {
            width: 3,
            height: 2,
            rgba: (0..6)
                .flat_map(|i| [i * 40, 0, 255 - i * 40, 255])
                .collect(),
        };
        let png = crate::capture::encode_png(&image).unwrap();
        assert_eq!(png_size(&png), Some((3, 2)));
        #[cfg(target_os = "macos")]
        assert_eq!(decode_png(&png), Some(image));
        assert_eq!(png_size(b"not a png at all, really"), None);
        #[cfg(target_os = "macos")]
        assert_eq!(decode_png(b"nope"), None);
    }

    #[test]
    fn notes_kind_and_size_only() {
        assert_eq!(note(None), None);
        assert_eq!(note(Some(Summary::Text(1))).unwrap(), "text, 1 character");
        assert_eq!(
            note(Some(Summary::Text(640))).unwrap(),
            "text, 640 characters"
        );
        assert_eq!(
            note(Some(Summary::Image(800, 600))).unwrap(),
            "image, 800×600"
        );
        assert_eq!(note(Some(Summary::Files(3))).unwrap(), "files, 3 files");
        assert_eq!(note(Some(Summary::Private)).unwrap(), "private");
    }
}
