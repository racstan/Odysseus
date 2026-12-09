//! Screen context sent with a prompt:
//!
//! - the **now line**: foreground app, window title, selection and a clipboard note, noted when the bar is
//!   summoned, and that window remembered as "the window before the bar";
//! - **window capture**: a window's image, downscaled to a 1568 px long edge, as a PNG
//!   `ImageAttachment` (screenshot command and hotkey).
//!
//! The OS work is in `platform`; this module holds the state and the pure parts.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::platform::{self, RawImage, WindowHandle};

/// Longest edge of an image sent to the model.
pub const MAX_EDGE: u32 = 1568;
/// Selection kept in the now line.
pub const SELECTION_CAP: usize = 2000;
/// How long `now_line` waits for a selection still being read (a hotkey's capture can wait up
/// to 600 ms for the keys, then up to 250 ms for a copy).
const SELECTION_WAIT: Duration = Duration::from_millis(1000);
/// How long a summon's simulated copy waits for the app to answer. Most answer within 50 ms;
/// with nothing selected there is no answer, and the bar waits this long.
const SUMMON_COPY_WAIT: Duration = Duration::from_millis(250);
/// A second summon of the same window within this reuses the snapshot (the hotkey notes it,
/// then the UI's `window_mode bar` would note it again).
const DEDUPE: Duration = Duration::from_millis(1500);
const MODIFIER_TIMEOUT: Duration = Duration::from_millis(600);

/// `NowLine` in app/ui/src/lib/protocol.ts. Empty fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowLine {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection: Option<String>,
    /// Kind and size of what is on the clipboard (clipboard.rs `note`), never its contents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clipboard: Option<String>,
}

impl NowLine {
    pub fn new(app: Option<String>, title: Option<String>, selection: Option<String>) -> Self {
        Self {
            app: non_empty(app, usize::MAX),
            window_title: non_empty(title, 300),
            selection: non_empty(selection, SELECTION_CAP),
            clipboard: None,
        }
    }
}

/// `ImageAttachment` in app/ui/src/lib/protocol.ts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageAttachment {
    /// base64, no `data:` prefix.
    pub data: String,
    pub mime_type: String,
}

/// Trims, drops empty strings, and caps at `cap` characters.
fn non_empty(value: Option<String>, cap: usize) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_chars(trimmed, cap))
}

pub fn truncate_chars(text: &str, cap: usize) -> String {
    match text.char_indices().nth(cap) {
        Some((end, _)) => text[..end].to_string(),
        None => text.to_string(),
    }
}

// ───────────────────────────── image ─────────────────────────────

/// Size after scaling so the long edge is at most `max_edge` (never upscaled, never 0).
pub fn fit(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= max_edge || long == 0 {
        return (width, height);
    }
    let scale = |v: u32| {
        ((u64::from(v) * u64::from(max_edge) + u64::from(long) / 2) / u64::from(long)).max(1) as u32
    };
    (scale(width), scale(height))
}

/// Area-average downscale of RGBA pixels to `(w, h)` (each target pixel averages the source
/// pixels it covers). Returns the input unchanged when the size already matches.
pub fn downscale(image: RawImage, w: u32, h: u32) -> RawImage {
    if (image.width, image.height) == (w, h) || w == 0 || h == 0 {
        return image;
    }
    let (sw, sh) = (image.width as usize, image.height as usize);
    let (w, h) = (w as usize, h as usize);
    let mut out = vec![0u8; w * h * 4];
    for ty in 0..h {
        let y0 = ty * sh / h;
        let y1 = ((ty + 1) * sh / h).max(y0 + 1);
        for tx in 0..w {
            let x0 = tx * sw / w;
            let x1 = ((tx + 1) * sw / w).max(x0 + 1);
            let mut sum = [0u64; 4];
            for y in y0..y1 {
                let row = &image.rgba[(y * sw + x0) * 4..(y * sw + x1) * 4];
                for px in row.as_chunks::<4>().0 {
                    for c in 0..4 {
                        sum[c] += u64::from(px[c]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            let o = (ty * w + tx) * 4;
            for c in 0..4 {
                out[o + c] = ((sum[c] + n / 2) / n) as u8;
            }
        }
    }
    RawImage {
        width: w as u32,
        height: h as u32,
        rgba: out,
    }
}

pub fn encode_png(image: &RawImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&image.rgba)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Downscales and encodes a captured image as an attachment.
pub fn to_attachment(image: RawImage) -> Result<ImageAttachment, String> {
    let (w, h) = fit(image.width, image.height, MAX_EDGE);
    let png = encode_png(&downscale(image, w, h))?;
    Ok(ImageAttachment {
        data: base64::engine::general_purpose::STANDARD.encode(png),
        mime_type: "image/png".into(),
    })
}

pub fn capture_image(window: WindowHandle) -> Result<ImageAttachment, String> {
    to_attachment(platform::capture_window(window)?)
}

// ───────────────────────────── now line state ─────────────────────────────

#[derive(Default)]
struct Snapshot {
    window: Option<WindowHandle>,
    line: NowLine,
    /// The selection is still being read on a worker thread.
    reading: bool,
    generation: u64,
    at: Option<Instant>,
}

/// Managed state: the last now-line snapshot and the window before the bar.
#[derive(Default)]
pub struct NowState {
    snapshot: Mutex<Snapshot>,
    ready: Condvar,
}

impl NowState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Snapshot> {
        self.snapshot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window that was in front before the bar was summoned.
    pub fn window_before_bar(&self) -> Option<WindowHandle> {
        self.lock().window
    }

    /// The snapshot, once its selection is read (or after a short wait).
    pub fn now_line(&self) -> NowLine {
        let guard = self.lock();
        let (guard, _) = self
            .ready
            .wait_timeout_while(guard, SELECTION_WAIT, |s| s.reading)
            .unwrap_or_else(|e| e.into_inner());
        guard.line.clone()
    }
}

/// Notes the foreground window as the bar is about to be shown. Achilles' own windows are
/// ignored (the previous snapshot stays). App and title are read now; the selection (UI
/// Automation only, never a simulated copy) on a worker thread so the bar isn't delayed, and
/// not at all in Chromium windows (`platform::uia_is_safe`). The summon hotkey notes the window
/// with `begin_hotkey_note` instead, so this one finds it noted and leaves it.
pub fn note_summon(app: &AppHandle) {
    // The summon key noted its window a moment ago (it then opens the bar through here): keep it.
    if app
        .state::<NowState>()
        .lock()
        .at
        .is_some_and(|at| at.elapsed() < DEDUPE)
    {
        return;
    }
    let window = looked_at(platform::summon_window(), crate::window::main_handle(app));
    let skip_selection = !platform::uia_is_safe(window);
    let Some(generation) = begin_note(app, window, !skip_selection, true) else {
        return;
    };
    if skip_selection {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let selection = platform::selection_via_uia();
        end_note(&app, generation, selection);
    });
}

/// The window the user means by "this page" when they click Achilles: the foreground window, unless
/// that is on another monitor than Achilles (or is Achilles): keyboard focus stays where they last
/// typed, but they are looking at the screen Achilles is on, so its front window is the one.
fn looked_at(foreground: WindowHandle, own: Option<WindowHandle>) -> WindowHandle {
    let Some(own) = own else {
        return foreground;
    };
    let elsewhere = foreground == WindowHandle(0)
        || platform::is_own_window(foreground)
        || !platform::same_monitor(foreground, own);
    if !elsewhere {
        return foreground;
    }
    platform::front_window_on_monitor_of(own).unwrap_or(foreground)
}

/// Starts a new snapshot of `window`: app, title and clipboard note, the selection to follow
/// when `reading`. None (and the previous snapshot stays) for Achilles' own windows, and when
/// `dedupe` and the same window was noted a moment ago.
fn begin_note(app: &AppHandle, window: WindowHandle, reading: bool, dedupe: bool) -> Option<u64> {
    if platform::is_own_window(window) || window == WindowHandle(0) {
        return None;
    }
    let state = app.state::<NowState>();
    let mut snap = state.lock();
    if dedupe && snap.window == Some(window) && snap.at.is_some_and(|at| at.elapsed() < DEDUPE) {
        return None;
    }
    snap.generation += 1;
    snap.window = Some(window);
    snap.line = NowLine::new(
        platform::process_name(window),
        platform::window_title(window),
        None,
    );
    snap.line.clipboard = crate::clipboard::note(platform::clipboard_summary());
    snap.reading = reading;
    snap.at = Some(Instant::now());
    if !reading {
        state.ready.notify_all();
    }
    Some(snap.generation)
}

/// Finishes the snapshot `generation` with its selection (unless a newer one replaced it).
fn end_note(app: &AppHandle, generation: u64, selection: Option<String>) {
    let state = app.state::<NowState>();
    let mut snap = state.lock();
    if snap.generation == generation {
        snap.line.selection = non_empty(selection, SELECTION_CAP);
        snap.reading = false;
        state.ready.notify_all();
    }
}

/// A window noted by the summon key, its selection still to be read with `read_selection`.
pub struct HotkeyNote {
    window: WindowHandle,
    generation: u64,
}

/// The summon key opens the bar or ends a talk over `window`: note it now, in the key handler,
/// so a prompt sent meanwhile waits for the selection. None for Achilles' own windows.
pub fn begin_hotkey_note(app: &AppHandle, window: WindowHandle) -> Option<HotkeyNote> {
    begin_note(app, window, true, false).map(|generation| HotkeyNote { window, generation })
}

/// Reads the selection of a window noted by `begin_hotkey_note` the way the action hotkeys do
/// (SPEC section 6): once the keys are up, UI Automation where it is safe, then a simulated copy
/// (`platform::summon_copy_is_safe`, with a shorter wait). Blocks; call it before the bar takes
/// focus. With `in_now_line` the selection goes on the now line; otherwise (it becomes the
/// bar's selection pill) the now line has none. Whitespace-only counts as nothing.
pub fn read_selection(app: &AppHandle, note: HotkeyNote, in_now_line: bool) -> Option<String> {
    platform::clear_keys_for_input(MODIFIER_TIMEOUT);
    let window = note.window;
    let via_uia = platform::uia_is_safe(window)
        .then(platform::selection_via_uia)
        .flatten();
    // Where the platform reports "nothing selected" reliably (macOS), an empty answer is final:
    // copying anyway would beep in apps whose Copy is disabled.
    let answered = platform::EMPTY_SELECTION_IS_FINAL && via_uia.is_some();
    let selection = via_uia
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            (!answered && platform::summon_copy_is_safe(window))
                .then(|| platform::selection_via_copy_within(SUMMON_COPY_WAIT))
                .flatten()
        })
        .filter(|s| !s.trim().is_empty());
    end_note(
        app,
        note.generation,
        selection.clone().filter(|_| in_now_line),
    );
    selection
}

/// The window a capture is about: the window before the bar while the bar is showing (or when
/// Achilles itself is in front), else the foreground window.
fn target_window(app: &AppHandle, prefer_before_bar: bool) -> WindowHandle {
    let foreground = platform::foreground_window();
    let before = app.state::<NowState>().window_before_bar();
    match before {
        Some(before) if prefer_before_bar || platform::is_own_window(foreground) => before,
        _ => foreground,
    }
}

/// The `screenshot` command: the window before the bar, else the foreground window.
pub fn screenshot(app: &AppHandle) -> Result<ImageAttachment, String> {
    capture_image(target_window(app, true))
}

/// The screenshot hotkey: capture the foreground window once the hotkey's modifiers are up,
/// then `ui` `attach_screenshot` (or `action_error` on failure).
pub fn on_screenshot_hotkey(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        platform::wait_for_modifiers_released(MODIFIER_TIMEOUT);
        let payload = match capture_image(target_window(&app, false)) {
            Ok(image) => json!({ "kind": "attach_screenshot", "image": image }),
            Err(message) => json!({
                "kind": "action_error", "slot": 0, "name": "Screenshot", "message": message,
            }),
        };
        let _ = app.emit_to(crate::window::MAIN, "ui", &payload);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_line_omits_empty_fields() {
        let line = NowLine::new(Some("code.exe".into()), Some("  ".into()), None);
        assert_eq!(
            serde_json::to_value(&line).unwrap(),
            json!({ "app": "code.exe" })
        );
        let line = NowLine::new(None, Some(" main.rs ".into()), Some("x".repeat(3000)));
        let value = serde_json::to_value(&line).unwrap();
        assert_eq!(value["windowTitle"], "main.rs");
        assert_eq!(value["selection"].as_str().unwrap().len(), SELECTION_CAP);
        assert_eq!(serde_json::to_value(NowLine::default()).unwrap(), json!({}));
    }

    #[test]
    fn truncates_on_char_boundaries() {
        assert_eq!(truncate_chars("héllo", 2), "hé");
        assert_eq!(truncate_chars("hi", 5), "hi");
    }

    #[test]
    fn fit_caps_the_long_edge() {
        assert_eq!(fit(1000, 800, MAX_EDGE), (1000, 800));
        assert_eq!(fit(3136, 1000, MAX_EDGE), (1568, 500));
        assert_eq!(fit(1000, 3136, MAX_EDGE), (500, 1568));
        assert_eq!(fit(10000, 1, MAX_EDGE), (1568, 1));
        assert_eq!(fit(0, 0, MAX_EDGE), (0, 0));
    }

    #[test]
    fn downscale_averages() {
        // 2×2 → 1×1: average of black and white pixels.
        let image = RawImage {
            width: 2,
            height: 2,
            rgba: vec![
                0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
            ],
        };
        let small = downscale(image, 1, 1);
        assert_eq!(small.rgba, vec![128, 128, 128, 255]);
    }

    #[test]
    fn attachment_is_base64_png() {
        let image = RawImage {
            width: 2000,
            height: 10,
            rgba: vec![200; 2000 * 10 * 4],
        };
        let att = to_attachment(image).unwrap();
        assert_eq!(att.mime_type, "image/png");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&att.data)
            .unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let reader = decoder.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (1568, 8));
    }
}
