//! The clipboard note on the now line, and decoding the formats the platform hands over (CF_HDROP
//! file lists and CF_DIB headers on Windows, PNG images and URI lists on X11 and macOS).
//!
//! The OS work is in `platform`; this module holds the pure parts.

use std::collections::VecDeque;
use std::sync::Mutex;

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

/// Odysseus' own clipboard changes. The selection capture and the paste-back leave content on the
/// clipboard with the "exclude from history" mark (the one a password manager uses), even when
/// it wasn't private before. These records let `private` tell that mark apart from a password
/// manager's: each change Odysseus makes opens and closes a span of clipboard sequence numbers,
/// and the last state Odysseus left is remembered with whether it was private before.
#[derive(Debug, Default)]
pub struct OwnMarks {
    own: VecDeque<Own>,
    next_id: u64,
    left: Option<Left>,
}

/// Own spans kept for lookups after they close.
const OWN_SPANS: usize = 8;

/// Changes Odysseus makes itself: those with a sequence number after `after` and up to `until`
/// (open while `until` is None).
#[derive(Clone, Copy, Debug)]
struct Own {
    id: u64,
    after: u32,
    until: Option<u32>,
    /// What Odysseus left on the clipboard was private before Odysseus touched it.
    private: bool,
}

/// What Odysseus last left on the clipboard: its sequence number, and whether that content was
/// private before Odysseus touched it.
#[derive(Clone, Copy, Debug)]
struct Left {
    seq: u32,
    private: bool,
}

impl OwnMarks {
    /// Odysseus is about to change the clipboard; `seq` is the sequence number now. Returns an id
    /// for `end_own`.
    pub fn begin_own(&mut self, seq: u32) -> u64 {
        self.next_id += 1;
        self.own.push_back(Own {
            id: self.next_id,
            after: seq,
            until: None,
            private: false,
        });
        while self.own.len() > OWN_SPANS {
            self.own.pop_front();
        }
        self.next_id
    }

    /// Odysseus is done; `seq` is the sequence number of what it left on the clipboard, and
    /// `private` says whether that content was private before Odysseus touched it.
    /// A span that changed nothing leaves the record of what Odysseus last left alone.
    pub fn end_own(&mut self, id: u64, seq: u32, private: bool) {
        let Some(span) = self.own.iter_mut().find(|s| s.id == id) else {
            return;
        };
        span.until = Some(seq);
        span.private = private;
        if seq != span.after && self.left.is_none_or(|l| seq >= l.seq) {
            self.left = Some(Left { seq, private });
        }
    }

    /// Whether the content at `seq` is private, given whether it carries the exclude-from-history
    /// mark (`marked`). A mark Odysseus put there itself counts only if the content was private
    /// before Odysseus touched it; any other mark is a password manager's.
    pub fn private(&self, seq: u32, marked: bool) -> bool {
        if !marked {
            return false;
        }
        match self.left {
            Some(left) if left.seq == seq => left.private,
            _ => self.own(seq) != Some(false),
        }
    }

    /// Some(private) when the change at `seq` was Odysseus' own.
    fn own(&self, seq: u32) -> Option<bool> {
        self.own
            .iter()
            .find(|s| seq > s.after && s.until.is_none_or(|until| seq <= until))
            .map(|s| s.private)
    }
}

static OWN_MARKS: Mutex<OwnMarks> = Mutex::new(OwnMarks {
    own: VecDeque::new(),
    next_id: 0,
    left: None,
});

/// Runs `f` on this run's record of Odysseus' own clipboard changes.
pub fn own_marks<T>(f: impl FnOnce(&mut OwnMarks) -> T) -> T {
    f(&mut OWN_MARKS.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn an_open_own_span_covers_every_later_change() {
        let mut h = OwnMarks::default();
        let span = h.begin_own(5);
        assert_eq!(h.own(5), None);
        assert_eq!(h.own(6), Some(false));
        assert_eq!(h.own(60), Some(false));
        h.end_own(span, 7, true);
        assert_eq!(h.own(7), Some(true));
        assert_eq!(h.own(8), None);
    }

    #[test]
    fn a_restored_ordinary_copy_stays_readable_after_many_own_spans() {
        let mut h = OwnMarks::default();
        // A selection capture: the app's copy (11), Odysseus' restore (12) carries the mark.
        let span = h.begin_own(10);
        h.end_own(span, 12, false);
        assert!(!h.private(12, true));
        // Many captures that changed nothing, each seeing the mark Odysseus left.
        for _ in 0..(OWN_SPANS + 2) {
            let span = h.begin_own(12);
            h.end_own(span, 12, true);
        }
        assert!(!h.private(12, true), "still the user's ordinary copy");
    }

    #[test]
    fn password_manager_content_stays_private() {
        let mut h = OwnMarks::default();
        // Marked by a password manager, Odysseus never touched it.
        assert!(h.private(20, true));
        // A capture over it restores it private.
        let span = h.begin_own(20);
        h.end_own(span, 22, true);
        assert!(h.private(22, true));
        // An ordinary copy restored earlier doesn't excuse a later marked copy.
        let span = h.begin_own(22);
        h.end_own(span, 24, false);
        assert!(h.private(25, true));
        // Unmarked content is never private.
        assert!(!h.private(25, false));
    }
}
