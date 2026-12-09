//! `#[tauri::command]` functions: the shell side of the Shell ↔ UI contract in
//! docs/ARCHITECTURE.md (`app/ui/src/lib/shell.ts` is the TypeScript side).

use tauri::{AppHandle, Emitter, Manager, State};

use crate::capture::{self, ImageAttachment, NowLine, NowState};

use crate::hotkeys::{self, AltGrReport, HotkeyState, Status};
use crate::settings::{self, Settings, Store};
use crate::window::{self, Mode, Page};

pub const SETTINGS_CHANGED: &str = "settings_changed";

/// Side effects of a settings change, wherever it came from (Settings window, menu, tray, drag).
pub fn apply_settings(app: &AppHandle, old: &Settings, new: &Settings) {
    if settings::hotkeys_changed(old, new) {
        hotkeys::register_all(app, new);
    }
    if old.launch_at_login != new.launch_at_login {
        apply_launch_at_login(app, new.launch_at_login);
    }
    if old.updates != new.updates {
        crate::update::on_policy_changed(app);
    }
    crate::eyes_fx::apply(new);
    if old.eyes.hidden != new.eyes.hidden {
        window::apply_eyes_visibility(app);
    }
    if old.eyes.size != new.eyes.size {
        window::on_size_changed(app);
    }
    let _ = app.emit(SETTINGS_CHANGED, new);
}

/// Registers or removes Achilles from launch at login. Release builds only: dev runs never
/// register themselves.
pub fn apply_launch_at_login(app: &AppHandle, enabled: bool) {
    #[cfg(not(debug_assertions))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let autolaunch = app.autolaunch();
        let result = match (enabled, autolaunch.is_enabled().unwrap_or(false)) {
            (true, false) => autolaunch.enable(),
            (false, true) => autolaunch.disable(),
            _ => Ok(()),
        };
        if let Err(e) = result {
            eprintln!("achilles: launch at login: {e}");
        }
    }
    #[cfg(debug_assertions)]
    let _ = (app, enabled);
}

#[tauri::command]
pub fn update_status(updates: State<'_, crate::update::Updates>) -> crate::update::UpdateStatus {
    updates.status()
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> crate::update::UpdateStatus {
    crate::update::check(&app).await
}

#[tauri::command]
pub async fn update_restart(app: AppHandle) -> Result<(), String> {
    crate::update::restart(&app).await
}

#[tauri::command]
pub fn settings_get(store: State<'_, Store>) -> Settings {
    store.get()
}

/// The UI reports whether the eyes are awake (not asleep, motion allowed); the pointer and caret
/// are read only then.
#[tauri::command]
pub fn eyes_awake(awake: bool) {
    crate::eyes_fx::set_awake(awake);
}

#[tauri::command]
pub fn settings_set(
    app: AppHandle,
    store: State<'_, Store>,
    settings: Settings,
) -> Result<Settings, String> {
    let (old, new) = store.replace(settings)?;
    apply_settings(&app, &old, &new);
    Ok(new)
}

/// Puts one Settings page (or everything, scope `all`) back at its defaults; see `settings::reset`.
#[tauri::command]
pub fn settings_reset(
    app: AppHandle,
    store: State<'_, Store>,
    scope: String,
) -> Result<Settings, String> {
    let next = settings::reset(&store.get(), &scope)?;
    let (old, new) = store.replace(next)?;
    apply_settings(&app, &old, &new);
    Ok(new)
}

/// Forgets every saved pill position and moves the pill to where a fresh install puts it.
#[tauri::command]
pub fn pill_reset_position(app: AppHandle, store: State<'_, Store>) -> Result<Settings, String> {
    let (old, new) = store.update(|s| s.eyes.positions.clear())?;
    apply_settings(&app, &old, &new);
    window::place_pill(&app)?;
    Ok(new)
}

/// The now line noted when the bar was summoned (waits briefly for its selection).
#[tauri::command]
pub async fn now_line(app: AppHandle) -> NowLine {
    tauri::async_runtime::spawn_blocking(move || app.state::<NowState>().now_line())
        .await
        .unwrap_or_default()
}

/// A screenshot of the window that was in front before the bar.
#[tauri::command]
pub async fn screenshot(app: AppHandle) -> Result<ImageAttachment, String> {
    tauri::async_runtime::spawn_blocking(move || capture::screenshot(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn window_mode(app: AppHandle, mode: Mode) -> Result<(), String> {
    window::set_mode(&app, mode)
}

/// The UI's stage size, the strip on the far side of the pill (`inset`), the room past the
/// pill's outer side for long hair (`side`) and the shapes it draws, logical px; returns which
/// way things grow.
#[tauri::command]
pub fn window_shape(
    app: AppHandle,
    width: f64,
    height: f64,
    inset: Option<f64>,
    side: Option<f64>,
    shapes: Vec<window::Shape>,
) -> Result<window::Layout, String> {
    let inset = window::Inset {
        far: inset.unwrap_or(0.0),
        side: side.unwrap_or(0.0),
    };
    window::set_shape(&app, (width, height), inset, &shapes)
}

/// Drag the main window by the eyes until the mouse button comes up.
#[tauri::command]
pub fn window_drag(app: AppHandle) -> Result<(), String> {
    window::start_drag(&app)
}

#[tauri::command]
pub fn window_layout(app: AppHandle) -> Option<window::Layout> {
    window::layout(&app)
}

/// Async: creating a window from a synchronous command deadlocks on Windows. `section`
/// opens Settings on that section.
#[tauri::command]
pub async fn open_window(
    app: AppHandle,
    name: Page,
    section: Option<String>,
) -> Result<(), String> {
    window::open_page(&app, name, section.as_deref())
}

/// The eyes may follow the pointer: report it (`ui` `gaze`) while true.
#[tauri::command]
pub fn gaze_follow(app: AppHandle, on: bool) {
    crate::gaze::follow(&app, on);
}

#[tauri::command]
pub fn context_menu(app: AppHandle) -> Result<(), String> {
    crate::menu::show_context_menu(&app)
}

/// Bindings that failed to register (taken by another app, unreadable, duplicated).
#[tauri::command]
pub fn hotkeys_status(state: State<'_, HotkeyState>) -> Status {
    state.status()
}

/// Whether the keyboard layout treats Ctrl+Alt as AltGr, and which bindings that breaks.
#[tauri::command]
pub fn hotkeys_altgr(store: State<'_, Store>) -> AltGrReport {
    hotkeys::altgr_report(&store.get())
}

/// Opens a link from a reply in the default browser. Only http(s): a model-written link must not
/// launch a local file or another URL scheme handler.
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    if !is_web_url(&url) {
        return Err("only http and https links can be opened".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

fn is_web_url(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !url.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::is_web_url;

    #[test]
    fn only_web_urls_open() {
        assert!(is_web_url("https://example.com/a?b=c"));
        assert!(is_web_url("HTTP://example.com"));
        assert!(!is_web_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_web_url("ms-settings:privacy"));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(!is_web_url("https://example.com/\nfoo"));
        assert!(!is_web_url("https://example.com/\u{0}"));
    }
}
