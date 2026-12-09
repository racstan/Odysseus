//! The small screenshot shown under a computer-use step. Hermes writes the capture it took into
//! its own cache and says where in the tool's text; the shell reads that file (only from inside
//! Odysseus' Hermes home) and sends a downscaled copy. Nothing is kept or sent anywhere else.

use std::path::{Path, PathBuf};

use base64::Engine as _;

use crate::capture::{downscale, encode_png, fit};
use crate::platform::RawImage;

/// The longest edge of the thumbnail.
const THUMB_EDGE: u32 = 320;
/// Larger files are not read.
const MAX_FILE: u64 = 40 * 1024 * 1024;
const MARKER: &str = "screenshot saved to ";

/// The file path in a computer-use result's text ("... shareable screenshot saved to <path>"),
/// when it names a `.png` / `.jpg`.
pub fn screenshot_path(text: &str) -> Option<String> {
    let start = text.find(MARKER)? + MARKER.len();
    let rest = text[start..]
        .lines()
        .next()?
        .trim()
        .trim_matches(['"', '\'', '`']);
    let lower = rest.to_ascii_lowercase();
    let end = [".png", ".jpeg", ".jpg"]
        .iter()
        .filter_map(|ext| lower.find(ext).map(|at| at + ext.len()))
        .min()?;
    Some(rest[..end].to_string())
}

/// The path when it really is a file inside `<home>/cache/images` (links and `..` resolved).
pub fn inside_images(path: &str, home: &Path) -> Option<PathBuf> {
    let allowed = home.join("cache").join("images").canonicalize().ok()?;
    let real = Path::new(path).canonicalize().ok()?;
    (real.starts_with(&allowed) && real.is_file()).then_some(real)
}

fn decode_png(bytes: &[u8]) -> Option<RawImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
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

/// A `data:image/png;base64,` thumbnail of the PNG bytes.
pub fn thumbnail(bytes: &[u8]) -> Option<String> {
    let image = decode_png(bytes)?;
    let (w, h) = fit(image.width, image.height, THUMB_EDGE);
    let png = encode_png(&downscale(image, w, h)).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

/// The thumbnail for a screenshot path from Hermes: none for a path outside the home, a file
/// that isn't a PNG (JPEGs are skipped) or one that can't be read.
pub fn load(path: &str, home: &Path) -> Option<String> {
    let real = inside_images(path, home)?;
    if !real
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        || std::fs::metadata(&real).ok()?.len() > MAX_FILE
    {
        return None;
    }
    thumbnail(&std::fs::read(real).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_read_from_the_tool_text() {
        let text = "captured 1920x1080\nshareable screenshot saved to C:\\Users\\a b\\cache\\images\\computer_use_ab12.png\nmore";
        assert_eq!(
            screenshot_path(text).as_deref(),
            Some("C:\\Users\\a b\\cache\\images\\computer_use_ab12.png")
        );
        assert_eq!(
            screenshot_path("x screenshot saved to /h/cache/images/computer_use_1.JPG.").as_deref(),
            Some("/h/cache/images/computer_use_1.JPG")
        );
        assert_eq!(screenshot_path("no picture here"), None);
        assert_eq!(screenshot_path("screenshot saved to /h/a.txt"), None);
    }

    #[test]
    fn only_files_inside_the_images_cache_are_read() {
        let dir = std::env::temp_dir().join(format!("odysseus-shot-{}", std::process::id()));
        let images = dir.join("cache").join("images");
        std::fs::create_dir_all(&images).unwrap();
        let inside = images.join("computer_use_1.png");
        let outside = dir.join("secret.png");
        std::fs::write(&inside, b"x").unwrap();
        std::fs::write(&outside, b"x").unwrap();
        assert!(inside_images(inside.to_str().unwrap(), &dir).is_some());
        assert!(inside_images(outside.to_str().unwrap(), &dir).is_none());
        let sneaky = images.join("..").join("..").join("secret.png");
        assert!(inside_images(sneaky.to_str().unwrap(), &dir).is_none());
        assert!(inside_images("nope.png", &dir).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_big_png_becomes_a_small_data_url() {
        let big = RawImage {
            width: 800,
            height: 400,
            rgba: vec![200; 800 * 400 * 4],
        };
        let bytes = encode_png(&big).unwrap();
        let url = thumbnail(&bytes).unwrap();
        let data = url.strip_prefix("data:image/png;base64,").unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap();
        let small = decode_png(&png).unwrap();
        assert_eq!((small.width, small.height), (320, 160));
        assert!(thumbnail(b"not a png").is_none());
    }
}
