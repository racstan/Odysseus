//! The shell's side of the Hermes bridge (docs/adr/0001-hermes-is-the-whole-backend.md). The UI
//! sends `protocol::Command`s with `hermes_send` / `hermes_call` and answers permission prompts
//! with `hermes_answer`; the shell tells every window what happens with the "hermes" webview
//! event (`protocol::Event`). `app/ui/src/lib/protocol.ts` is the contract.
//!
//! This is the stub: nothing talks to `hermes-acp` yet. It reports `failed`, answers the
//! transcript and history lists with nothing, and refuses everything else.

pub mod protocol;

use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::settings::Store;
use protocol::{Answer, Command, Event, HermesState};

/// The webview event that carries `protocol::Event`s.
pub const HERMES_EVENT: &str = "hermes";
const NOT_CONNECTED: &str = "Hermes is not connected yet";
const STUB_STATUS: &str = "Hermes bridge not built yet";

/// Managed state: the one Hermes bridge. It remembers the last status so a window that opens
/// later (Settings, or the main window loading after the shell started) can ask for it.
#[derive(Default)]
pub struct Hermes {
    status: Mutex<Option<HermesState>>,
}

impl Hermes {
    fn remember(&self, state: &HermesState) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = Some(state.clone());
    }

    fn status(&self) -> Option<HermesState> {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

fn stub_status() -> Event {
    Event::Status(HermesState::Failed {
        message: STUB_STATUS.into(),
        retry_in_ms: None,
    })
}

/// Tells every window, the log (ODYSSEUS_DEBUG) and the action paste-back about `event`.
pub fn emit(app: &AppHandle, event: &Event) {
    if let Event::Status(state) = event {
        app.state::<Hermes>().remember(state);
    }
    if let Ok(value) = serde_json::to_value(event) {
        crate::eventlog::record("in", &value);
    }
    crate::actions::on_event(app, event);
    let _ = app.emit(HERMES_EVENT, event);
}

/// Reports the bridge's state at startup.
pub fn start(app: &AppHandle) {
    emit(app, &stub_status());
}

/// Handles one command. `Ok(data)` is what `hermes_call` resolves with.
pub fn handle(app: &AppHandle, command: &Command) -> Result<Value, String> {
    if let Ok(value) = serde_json::to_value(command) {
        crate::eventlog::record("out", &value);
    }
    match command {
        Command::Transcript | Command::HistoryList { .. } => Ok(json!([])),
        Command::Restart => {
            emit(app, &stub_status());
            Ok(Value::Null)
        }
        _ => Err(NOT_CONNECTED.into()),
    }
}

/// Sends a command from Rust (the action hotkeys).
pub fn send(app: &AppHandle, command: &Command) -> Result<(), String> {
    handle(app, command).map(|_| ())
}

fn parse(message: Value) -> Result<Command, String> {
    serde_json::from_value(message).map_err(|e| format!("unreadable command: {e}"))
}

#[tauri::command]
pub fn hermes_send(app: AppHandle, message: Value) -> Result<(), String> {
    send(&app, &parse(message)?)
}

#[tauri::command]
pub async fn hermes_call(app: AppHandle, message: Value) -> Result<Value, String> {
    handle(&app, &parse(message)?)
}

/// The last status the bridge reported, for a window that missed the event.
#[tauri::command]
pub fn hermes_status(hermes: State<'_, Hermes>) -> Option<HermesState> {
    hermes.status()
}

#[tauri::command]
pub fn hermes_answer(answer: Answer) -> Result<(), String> {
    if let Ok(value) = serde_json::to_value(&answer) {
        crate::eventlog::record("out", &value);
    }
    Err(NOT_CONNECTED.into())
}

/// Odysseus' own Hermes home (ADR 0001): beside the settings, never the user's own Hermes.
pub fn home_dir(store: &Store) -> std::path::PathBuf {
    store.data_dir.join("hermes")
}

/// Where Hermes keeps its config, keys and sessions for Odysseus (Settings > Hermes).
#[tauri::command]
pub fn hermes_home(store: State<'_, Store>) -> String {
    home_dir(&store).display().to_string()
}

/// Opens the Hermes home in the file manager, creating it first.
#[tauri::command]
pub fn hermes_open_home(app: AppHandle) -> Result<(), String> {
    let dir = home_dir(&app.state::<Store>());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stub_reports_failed_and_nothing_else() {
        assert_eq!(
            serde_json::to_value(stub_status()).unwrap(),
            json!({ "type": "status", "state": "failed", "message": STUB_STATUS, "retryInMs": null })
        );
    }

    #[test]
    fn the_last_status_is_remembered() {
        let hermes = Hermes::default();
        assert_eq!(hermes.status(), None);
        let state = HermesState::Starting { first_run: true };
        hermes.remember(&state);
        assert_eq!(hermes.status(), Some(state));
    }

    #[test]
    fn home_is_beside_the_settings() {
        let store = Store::open(std::path::PathBuf::from("data").join("odysseus"));
        assert_eq!(
            home_dir(&store),
            std::path::Path::new("data").join("odysseus").join("hermes")
        );
    }
}
