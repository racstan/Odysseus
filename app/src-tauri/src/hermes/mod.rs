//! The shell's side of the Hermes bridge (docs/adr/0001-hermes-is-the-whole-backend.md). The UI
//! sends `protocol::Command`s with `hermes_send` / `hermes_call` and answers permission prompts
//! with `hermes_answer`; the shell tells every window what happens with the "hermes" webview
//! event (`protocol::Event`). `app/ui/src/lib/protocol.ts` is the contract.
//!
//! The shell runs `hermes-acp` (found by `install`) with Odysseus' own Hermes home (`home`) and
//! talks ACP to it (`rpc`, `acp`, `translate`). This file holds the managed state, the Tauri
//! commands and the supervisor that starts Hermes and starts it again when it exits.
//!
//! Settings (model, memory, approvals, tasks, add-ons) go through the admin bridge (`admin`,
//! `manage`, `rows`): Hermes's own `hermes` command and gateway, never `hermes-acp`. After a
//! change, `reload_loop` waits for a quiet moment, then restarts the agent so the change is read.

mod acp;
mod admin;
mod home;
mod install;
mod manage;
mod mood;
pub mod protocol;
mod rows;
mod rpc;
mod shot;
mod translate;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Notify;

use crate::settings::Store;
use acp::Link;
use protocol::{Answer, Command, ErrorKind, Event, HermesState};
use rpc::Rpc;

/// The webview event that carries `protocol::Event`s.
pub const HERMES_EVENT: &str = "hermes";
const NOT_CONNECTED: &str = "Hermes is not connected yet";
/// What the user is told when Hermes keeps refusing to restart its gateway after a change.
const GATEWAY_REFUSED: &str =
    "Hermes couldn't restart its gateway, so some changed settings apply after its next restart.";
const FIRST_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
/// A run this long counts as healthy: the next failure starts the backoff over.
const HEALTHY: Duration = Duration::from_secs(5 * 60);
/// Several changes within this long make one reload.
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(1500);
const RELOAD_POLL: Duration = Duration::from_millis(500);
/// How long Stop gives ACP's cancel before it stops the reply through Hermes's gateway too.
const STOP_FALLBACK: Duration = Duration::from_secs(3);

/// Managed state: the one Hermes bridge. It remembers the last status so a window that opens
/// later (Settings, or the main window loading after the shell started) can ask for it.
#[derive(Default)]
pub struct Hermes {
    status: Mutex<Option<HermesState>>,
    /// The connection, once Hermes is ready.
    link: Mutex<Option<Arc<Link>>>,
    /// The process, from its start (for shutdown).
    process: Mutex<Option<Arc<Rpc>>>,
    restart: Notify,
    /// The admin bridge's gateway connection (Settings).
    gateway: admin::Gateway,
    /// A Settings change was made: `reload_loop` reloads Hermes when it is quiet.
    changed: Notify,
    /// The next start of `hermes-acp` restarts Hermes's gateway first.
    reload_gateway: AtomicBool,
    /// The computer-use driver is being installed (one install at a time).
    installing: AtomicBool,
    /// Odysseus' windows are hidden from screen capture while Hermes uses the computer.
    capture_hidden: AtomicBool,
    /// The current thread's session id, none while Hermes is not up: what the thread watcher
    /// (`admin::watch_thread`) follows.
    thread: tokio::sync::watch::Sender<Option<String>>,
    /// When Stop last asked the thread watcher to stop the current thread's turn through the
    /// gateway (`session.interrupt`).
    stop: tokio::sync::watch::Sender<Option<Instant>>,
    /// A reply `hermes-acp` closed under while the gateway runs it on, until the next link takes
    /// it back (`run_once`). The watcher notes meanwhile whether it still runs or ended.
    orphan: Mutex<Option<acp::Orphan>>,
    /// A thread has been opened since Odysseus launched: later starts (reloads) resume it, even
    /// with "New chat each launch" on.
    opened: AtomicBool,
}

impl Hermes {
    /// A setting or add-on changed: Hermes is reloaded once nothing is running.
    fn mark_changed(&self) {
        self.changed.notify_one();
    }

    fn remember(&self, state: &HermesState) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = Some(state.clone());
    }

    fn status(&self) -> Option<HermesState> {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn link(&self) -> Option<Arc<Link>> {
        self.link.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_link(&self, link: Option<Arc<Link>>) {
        *self.link.lock().unwrap_or_else(|e| e.into_inner()) = link;
    }

    fn set_process(&self, rpc: Option<Arc<Rpc>>) {
        *self.process.lock().unwrap_or_else(|e| e.into_inner()) = rpc;
    }

    fn process(&self) -> Option<Arc<Rpc>> {
        self.process
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn orphan(&self) -> std::sync::MutexGuard<'_, Option<acp::Orphan>> {
        self.orphan.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Restarts `hermes-acp` on purpose: what runs is cancelled first, so nothing is left running
    /// in Hermes's gateway with no one watching it.
    fn restart_now(&self) {
        if let Some(link) = self.link() {
            link.stop_for_restart();
        }
        self.restart.notify_one();
    }
}

/// Tells every window, the log (ODYSSEUS_DEBUG) and the action paste-back about `event`.
pub fn emit(app: &AppHandle, event: &Event) {
    if let Event::Status(state) = event {
        app.state::<Hermes>().remember(state);
        if !matches!(state, HermesState::Ready { .. }) {
            app.state::<Hermes>().thread.send_replace(None);
        }
    }
    if let Event::ThreadChanged { session_id, .. } = event {
        app.state::<Hermes>()
            .thread
            .send_replace(Some(session_id.clone()));
    }
    if let Ok(value) = serde_json::to_value(event) {
        crate::eventlog::record("in", &value);
    }
    crate::actions::on_event(app, event);
    if let Some(hide) = capture_change(event) {
        hide_from_capture(app, hide);
    }
    let _ = app.emit(HERMES_EVENT, event);
}

/// Whether `event` starts or ends the time Hermes uses the computer: it starts with a
/// `computer_use` tool call and ends with the reply or action (done, stopped or failed) or when
/// Hermes stops running. An error that is no turn's own (a Settings change that failed) ends
/// nothing.
fn capture_change(event: &Event) -> Option<bool> {
    match event {
        Event::ToolStart { name, .. } if name == "computer_use" => Some(true),
        Event::ReplyEnd { .. } | Event::ActionEnd { .. } | Event::Error { id: Some(_), .. } => {
            Some(false)
        }
        Event::Status(state) if !matches!(state, HermesState::Ready { .. }) => Some(false),
        _ => None,
    }
}

/// Hides every Odysseus window from screen capture (Hermes's screenshots) or shows them again.
fn hide_from_capture(app: &AppHandle, hide: bool) {
    if app
        .state::<Hermes>()
        .capture_hidden
        .swap(hide, Ordering::SeqCst)
        == hide
    {
        return;
    }
    for window in app.webview_windows().values() {
        if let Some(handle) = crate::window::handle(window) {
            crate::platform::exclude_from_capture(handle, hide);
        }
    }
}

fn emit_status(app: &AppHandle, state: HermesState) {
    emit(app, &Event::Status(state));
}

/// Starts the supervisor: Hermes comes up in the background and the bar follows its status.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(reload_loop(app.clone()));
    tauri::async_runtime::spawn(watch_loop(app.clone()));
    tauri::async_runtime::spawn(supervise(app));
}

/// Applies Settings changes: after the last change (debounced) and once no reply or action is
/// running, the agent is stopped and started again, and `run_once` restarts Hermes's gateway
/// in between. The saved thread is resumed by `open_first_thread`.
async fn reload_loop(app: AppHandle) {
    let hermes = app.state::<Hermes>();
    loop {
        hermes.changed.notified().await;
        loop {
            tokio::select! {
                _ = hermes.changed.notified() => {}
                _ = tokio::time::sleep(RELOAD_DEBOUNCE) => break,
            }
        }
        while !hermes.link().is_some_and(|link| link.is_idle()) {
            tokio::time::sleep(RELOAD_POLL).await;
        }
        hermes.reload_gateway.store(true, Ordering::SeqCst);
        hermes.restart_now();
    }
}

/// Follows the current thread through Hermes's gateway (`admin::watch_thread`): what its
/// background review saved, the model it really runs, and whether a reply that outlived
/// `hermes-acp` still runs.
async fn watch_loop(app: AppHandle) {
    let thread = app.state::<Hermes>().thread.subscribe();
    let stop = app.state::<Hermes>().stop.subscribe();
    let ctx_app = app.clone();
    admin::watch_thread(
        move || admin_ctx(&ctx_app),
        thread,
        stop,
        |watch| on_watch(&app, watch),
    )
    .await;
}

fn on_watch(app: &AppHandle, watch: admin::Watch) {
    let hermes = app.state::<Hermes>();
    match watch {
        admin::Watch::Learned(text) => emit(app, &Event::Learned { text }),
        admin::Watch::Model { thread, model } => {
            if let Some(link) = hermes.link() {
                link.on_gateway_model(&thread, &model);
                if model.is_empty() {
                    tauri::async_runtime::spawn(adopt_default_model(app.clone(), link, thread));
                }
            }
        }
        admin::Watch::Running { thread, running } => {
            on_gateway_turn(&hermes, &thread, running, None)
        }
        admin::Watch::TurnDone { thread, text } => {
            on_gateway_turn(&hermes, &thread, false, text.as_deref())
        }
    }
}

/// The gateway runs `thread` with no model of its own: a thread opened before any model was set.
/// Hermes would fall back to the provider's first catalog model, not the one Settings shows, so
/// the thread is switched to Hermes's default model (ACP's model switch, which Hermes keeps).
async fn adopt_default_model(app: AppHandle, link: Arc<Link>, thread: String) {
    let Ok(ctx) = admin_ctx(&app) else { return };
    let hermes = app.state::<Hermes>();
    let admin = manage::Admin {
        gateway: &hermes.gateway,
        ctx: &ctx,
    };
    let Some(choice) = admin.configured_model().await else {
        return;
    };
    if link.is_current(&thread) {
        link.set_model(&choice.provider, &choice.model).await;
    }
}

/// The gateway says whether a turn runs in `thread`: a reply set aside after `hermes-acp`
/// closed notes it until a link takes it back; a reply a link took back is confirmed or ended.
/// The orphan's lock is held throughout, so a link taking it back at the same time sees it.
fn on_gateway_turn(hermes: &Hermes, thread: &str, running: bool, text: Option<&str>) {
    let mut slot = hermes.orphan();
    if let Some(orphan) = slot.as_mut().filter(|o| o.session == thread) {
        if running {
            orphan.running = true;
        } else {
            orphan.done = Some(text.unwrap_or("").to_string());
        }
        return;
    }
    if let Some(link) = hermes.link() {
        link.on_gateway_turn(thread, running, text);
    }
}

fn find_cli(app: &AppHandle) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH");
    install::find_hermes(path.as_deref(), app.path().local_data_dir().ok().as_deref())
}

/// What the admin bridge needs, or why Settings can't be changed.
fn admin_ctx(app: &AppHandle) -> Result<admin::Ctx, String> {
    let program = find_cli(app).ok_or("Hermes is not installed")?;
    Ok(admin::Ctx {
        program,
        home: home_dir(&app.state::<Store>()),
    })
}

/// Asks Hermes's model for a mood tag (`mood`) through Hermes's own platform hint (`mood::HINT_KEY`),
/// and turns on Hermes's guard against replies that announce an action and stop (`mood::ACT_GUARD`).
/// A marker in the Hermes home holds the key and hint last written, so `hermes config set` runs only
/// when either changed or the home is new. A refusal is logged and not retried until the hint changes. One at
/// a time; chats opened before it lands go without tags (the face's fallback rules).
async fn set_mood_hint(app: AppHandle, ctx: admin::Ctx) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    set_mood_hint_now(&ctx).await;
    if default_computer_use(&ctx).await {
        // A chat opened before the list landed keeps the old tools: reload once nothing runs.
        app.state::<Hermes>().mark_changed();
    }
    RUNNING.store(false, Ordering::SeqCst);
}

/// Computer use is on by default: once per Hermes home, `computer_use` joins Hermes's agent-link
/// toolsets unless the user already set that list (`rows::computer_use_default`). Hermes reads the
/// list when it builds a chat. A marker keeps it to one try; an unreadable answer tries again next
/// start. True when the list was written, so the chat already open can be reloaded with it.
async fn default_computer_use(ctx: &admin::Ctx) -> bool {
    let marker = ctx.home.join(".odysseus-computer-use-default");
    if marker.exists() {
        return false;
    }
    let args = ["config", "get", "platform_toolsets", "--json"];
    let Ok(out) = admin::cli_patient(ctx, &args).await else {
        return false;
    };
    if rows::parse_json(&out).is_none() {
        return false;
    }
    let mut wrote = false;
    if let Some(list) = rows::computer_use_default(&out) {
        let value = json!(list).to_string();
        let set = ["config", "set", "platform_toolsets.acp", &value, "--force"];
        match admin::cli_patient(ctx, &set).await {
            Ok(_) => wrote = true,
            Err(reason) => crate::eventlog::record("computer_use_default_refused", &json!(reason)),
        }
    }
    let _ = std::fs::write(&marker, "");
    wrote
}

async fn set_mood_hint_now(ctx: &admin::Ctx) {
    let hint = mood::hint();
    let marker = ctx.home.join(".odysseus-mood-hint");
    let written = mood::marker_text(&hint);
    if std::fs::read_to_string(&marker).is_ok_and(|text| text == written) {
        return;
    }
    // Never cut short, and written to the marker whether or not Hermes accepted it: a refusal is
    // logged once per hint, not retried at every start.
    if let Err(reason) = admin::cli_patient(ctx, &["config", "set", mood::HINT_KEY, &hint]).await {
        crate::eventlog::record("mood_hint_refused", &json!(reason));
    }
    let (key, value) = mood::ACT_GUARD;
    if let Err(reason) = admin::cli_patient(ctx, &["config", "set", key, value]).await {
        crate::eventlog::record("act_guard_refused", &json!(reason));
    }
    let _ = std::fs::write(&marker, &written);
}

/// Backend settings an older Odysseus kept in `settings.json` move to Hermes once, then leave the
/// file. Only memory and approvals have a Hermes setting of the same meaning; the rest (model,
/// keys, voice, search) are Hermes's own already. A failed write keeps them for the next start.
async fn migrate_legacy(app: &AppHandle, ctx: &admin::Ctx) {
    let store = app.state::<Store>();
    let Some(legacy) = crate::settings::legacy_backend(&store.get().extra) else {
        return;
    };
    let hermes = app.state::<Hermes>();
    let admin = manage::Admin {
        gateway: &hermes.gateway,
        ctx,
    };
    let mut done = true;
    if legacy.memory_off {
        done &= admin.run(&Command::MemorySet { on: false }).await.is_ok();
    }
    if legacy.manual_approvals {
        let mode = protocol::ApprovalMode::Manual;
        done &= admin.run(&Command::ApprovalsSet { mode }).await.is_ok();
    }
    if done {
        let _ = store.update(|s| crate::settings::strip_legacy(&mut s.extra));
    }
}

/// Stops the Hermes process when the app exits (its gateway daemon is left alone).
pub fn shutdown(app: &AppHandle) {
    if let Some(rpc) = app.state::<Hermes>().process() {
        tauri::async_runtime::block_on(rpc.shutdown(Duration::from_millis(1500)));
    }
}

enum Outcome {
    Missing,
    Restart,
    Failed(String),
}

fn find_program(app: &AppHandle) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH");
    install::find_hermes_acp(path.as_deref(), app.path().local_data_dir().ok().as_deref())
}

async fn supervise(app: AppHandle) {
    let mut backoff = FIRST_BACKOFF;
    loop {
        let began = Instant::now();
        match run_once(&app).await {
            Outcome::Missing => {
                emit_status(
                    &app,
                    HermesState::Missing {
                        install_url: install::INSTALL_URL.into(),
                    },
                );
                let hermes = app.state::<Hermes>();
                hermes.restart.notified().await;
                backoff = FIRST_BACKOFF;
            }
            Outcome::Restart => backoff = FIRST_BACKOFF,
            Outcome::Failed(message) => {
                if began.elapsed() >= HEALTHY {
                    backoff = FIRST_BACKOFF;
                }
                emit_status(
                    &app,
                    HermesState::Failed {
                        message,
                        retry_in_ms: Some(backoff.as_millis() as u64),
                    },
                );
                let hermes = app.state::<Hermes>();
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => backoff = (backoff * 2).min(MAX_BACKOFF),
                    _ = hermes.restart.notified() => backoff = FIRST_BACKOFF,
                }
            }
        }
    }
}

/// A failure line: the last few lines Hermes wrote to stderr, or the plain reason.
fn failure_message(reason: &str, rpc: &Rpc) -> String {
    failure_text(reason, &rpc.stderr_tail())
}

/// `reason`, then the last few stderr lines that are not routine INFO/DEBUG chatter.
fn failure_text(reason: &str, stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.contains("[INFO]") && !l.contains("[DEBUG]"))
        .collect();
    let start = lines.len().saturating_sub(3);
    if lines.is_empty() {
        return reason.to_string();
    }
    let mut text = lines[start..].join(" | ");
    if text.chars().count() > 400 {
        text = text.chars().take(400).collect::<String>() + "…";
    }
    format!("{reason}: {text}")
}

async fn run_once(app: &AppHandle) -> Outcome {
    let hermes = app.state::<Hermes>();
    let Some(program) = find_program(app) else {
        return Outcome::Missing;
    };
    let data_dir = app.state::<Store>().data_dir.clone();
    let home = home::home_dir(&data_dir);
    if let Err(e) = std::fs::create_dir_all(&home) {
        return Outcome::Failed(format!("Couldn't create the Hermes home: {e}"));
    }
    emit_status(
        app,
        HermesState::Starting {
            first_run: home::is_first_run(&home),
        },
    );
    if let Ok(ctx) = admin_ctx(app) {
        migrate_legacy(app, &ctx).await;
        // Off the start path: Hermes's CLI may first spend minutes preparing its dependencies.
        tauri::async_runtime::spawn(set_mood_hint(app.clone(), ctx.clone()));
        if hermes.reload_gateway.swap(false, Ordering::SeqCst) {
            if let Err(reason) = admin::restart_gateway(&hermes.gateway, &ctx).await {
                // Tried again at the next start of hermes-acp.
                hermes.reload_gateway.store(true, Ordering::SeqCst);
                crate::eventlog::record("gateway_restart_refused", &json!(reason));
                emit(
                    app,
                    &Event::Error {
                        id: None,
                        error_kind: ErrorKind::Hermes,
                        message: GATEWAY_REFUSED.into(),
                    },
                );
            }
        }
    }
    let cwd = app.path().home_dir().unwrap_or_else(|_| home.clone());
    let emitter = app.clone();
    let images_home = home.clone();
    let emit_event: acp::EmitFn = Box::new(move |event| match event {
        // A computer-use step's screenshot goes along as a small picture.
        Event::ToolEnd {
            image_path: Some(path),
            ..
        } => {
            let mut event = event.clone();
            if let Event::ToolEnd { image, .. } = &mut event {
                *image = shot::load(path, &images_home);
            }
            emit(&emitter, &event);
        }
        _ => emit(&emitter, event),
    });
    let link = match Link::start(emit_event, &program, &home, &data_dir, &cwd).await {
        Ok(link) => link,
        Err(message) => return Outcome::Failed(message),
    };
    let rpc = link.rpc().clone();
    hermes.set_process(Some(rpc.clone()));

    // A new home's first initialize takes minutes; a restart request or the process ending
    // cuts the wait short.
    let setup = async {
        let version = link.initialize().await?;
        let fresh =
            !hermes.opened.load(Ordering::SeqCst) && app.state::<Store>().get().new_chat_on_launch;
        link.open_first_thread(fresh).await?;
        hermes.opened.store(true, Ordering::SeqCst);
        Ok::<String, String>(version)
    };
    let version = tokio::select! {
        result = setup => match result {
            Ok(version) => version,
            Err(reason) => {
                let message = failure_message(&reason, &rpc);
                rpc.shutdown(Duration::from_millis(500)).await;
                hermes.set_process(None);
                return Outcome::Failed(message);
            }
        },
        _ = hermes.restart.notified() => {
            rpc.shutdown(Duration::from_millis(500)).await;
            hermes.set_process(None);
            return Outcome::Restart;
        }
    };

    hermes.set_link(Some(link.clone()));
    emit_status(app, HermesState::Ready { version });
    // A reply the last `hermes-acp` closed under goes on, if Hermes still runs it.
    {
        let mut slot = hermes.orphan();
        if let Some(orphan) = slot.take() {
            link.adopt(orphan);
        }
    }
    let outcome = tokio::select! {
        _ = rpc.wait_closed() => Outcome::Failed(failure_message("Hermes stopped", &rpc)),
        _ = hermes.restart.notified() => Outcome::Restart,
    };
    if let Some(orphan) = link.orphan_turn() {
        *hermes.orphan() = Some(orphan);
    }
    hermes.set_link(None);
    link.on_closed();
    rpc.shutdown(Duration::from_millis(500)).await;
    hermes.set_process(None);
    outcome
}

/// Handles one command. `Ok(data)` is what `hermes_call` resolves with.
pub async fn handle(app: &AppHandle, command: &Command) -> Result<Value, String> {
    if let Ok(value) = serde_json::to_value(command) {
        crate::eventlog::record("out", &value);
    }
    let hermes = app.state::<Hermes>();
    match command {
        Command::Restart => {
            hermes.restart_now();
            Ok(Value::Null)
        }
        Command::Cancel => {
            stop(app).await;
            Ok(Value::Null)
        }
        Command::CredentialsOffer => {
            let (home, user) = homes(app);
            Ok(json!({ "available": home::credentials_offer(&home, user.as_deref()) }))
        }
        Command::CredentialsCopy => {
            let (home, user) = homes(app);
            let user = user.ok_or("Couldn't find your own Hermes home")?;
            home::copy_credentials(&user, &home).map_err(|e| e.to_string())?;
            hermes.restart_now();
            Ok(Value::Null)
        }
        Command::HistoryDelete { session_id } => {
            if hermes
                .link()
                .is_some_and(|link| link.is_current(session_id))
            {
                return Err(DELETE_CURRENT.into());
            }
            let args = delete_args(session_id)?;
            admin::cli(&admin_ctx(app)?, &args).await?;
            Ok(Value::Null)
        }
        Command::Transcript | Command::HistoryList { .. } if hermes.link().is_none() => {
            Ok(json!([]))
        }
        command if command.is_admin() => admin_command(app, command).await,
        other => {
            let link = hermes.link().ok_or(NOT_CONNECTED)?;
            link.handle(other).await
        }
    }
}

/// Stop: ACP's `session/cancel` for what this `hermes-acp` started, and Hermes's gateway
/// `session.interrupt` (through the thread watcher) for a reply ACP can't cancel: one taken back
/// after a restart, or set aside while no link runs. A reply ACP's cancel hasn't ended within
/// `STOP_FALLBACK` is stopped through the gateway too.
async fn stop(app: &AppHandle) {
    let hermes = app.state::<Hermes>();
    let running = hermes.link().and_then(|link| link.running_turn());
    if let Some(link) = hermes.link() {
        let _ = link.handle(&Command::Cancel).await;
    }
    let set_aside = hermes.orphan().is_some();
    match running {
        Some((_, true)) => interrupt_turn(&hermes),
        None if set_aside => interrupt_turn(&hermes),
        Some((id, false)) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(STOP_FALLBACK).await;
                let hermes = app.state::<Hermes>();
                let still = hermes
                    .link()
                    .and_then(|link| link.running_turn())
                    .is_some_and(|(now, _)| now == id);
                if still {
                    interrupt_turn(&hermes);
                }
            });
        }
        None => {}
    }
}

fn interrupt_turn(hermes: &Hermes) {
    crate::eventlog::record("gateway_interrupt", &Value::Null);
    hermes.stop.send_replace(Some(Instant::now()));
}

/// Why History won't delete the chat you are in (Hermes refuses an active session too).
const DELETE_CURRENT: &str =
    "This is the current chat. Start a new chat first, then delete this one.";

/// `hermes sessions delete <id> --yes` for a session id from History. An id that looks like a
/// flag is refused, so it can't be read as one.
fn delete_args(session_id: &str) -> Result<[&str; 4], String> {
    let id = session_id.trim();
    if id.is_empty() || id.starts_with('-') {
        return Err("That isn't a chat Hermes knows".into());
    }
    Ok(["sessions", "delete", id, "--yes"])
}

/// One Settings command through the admin bridge. A change tells open Settings windows and, for
/// anything the agent reads when it starts, asks for a reload.
async fn admin_command(app: &AppHandle, command: &Command) -> Result<Value, String> {
    let hermes = app.state::<Hermes>();
    let ctx = admin_ctx(app)?;
    let admin = manage::Admin {
        gateway: &hermes.gateway,
        ctx: &ctx,
    };
    let result = if matches!(command, Command::ComputerUseInstall) {
        if hermes.installing.swap(true, Ordering::SeqCst) {
            return Err("The driver is already being installed".into());
        }
        let emitter = app.clone();
        let mut on_line = move |line: &str| {
            emit(
                &emitter,
                &Event::InstallProgress {
                    line: line.to_string(),
                },
            )
        };
        let result = admin.computer_use_install(&mut on_line).await;
        hermes.installing.store(false, Ordering::SeqCst);
        result
    } else {
        admin.run(command).await
    };
    // Settings shows which model the current thread uses, which only the link knows.
    let result = match (command, result) {
        (Command::HermesSettings | Command::ModelsRefresh, Ok(settings)) => {
            let link = hermes.link();
            Ok(with_thread_state(
                settings,
                link.as_ref().and_then(|l| l.thread_model()),
                link.map(|l| l.thinking_levels()).unwrap_or_default(),
            ))
        }
        (_, result) => result,
    };
    if command.changes_settings() {
        // A half-done change (the first of two writes) still changed something.
        if result.is_ok() {
            if let (Command::ModelSet { provider, model }, Some(link)) = (command, hermes.link()) {
                link.set_model(provider, model).await;
            }
            if let (Command::ThinkingDefaultSet { level }, Some(link)) = (command, hermes.link()) {
                link.set_thinking_default(level).await;
            }
        }
        if command.needs_reload() {
            hermes.mark_changed();
        }
        emit(app, &Event::SettingsChanged);
    }
    result
}

/// The Settings answer with `threadModel` set when the thread's model is known.
fn with_thread_state(mut settings: Value, model: Option<String>, levels: Vec<String>) -> Value {
    let Some(object) = settings.as_object_mut() else {
        return settings;
    };
    if let Some(model) = model {
        object.insert("threadModel".into(), Value::String(model));
    }
    // Hermes's own list of levels (its thread offers them); "default" is the thread's, not one
    // a default can be set to.
    let levels: Vec<String> = levels.into_iter().filter(|l| l != "default").collect();
    if !levels.is_empty() {
        object.insert("thinkingLevels".into(), json!(levels));
    }
    settings
}

/// Odysseus' Hermes home and the user's own, if it can be found.
fn homes(app: &AppHandle) -> (std::path::PathBuf, Option<std::path::PathBuf>) {
    let mine = home_dir(&app.state::<Store>());
    let user = home::user_home_dir(
        std::env::var_os("HERMES_HOME").as_deref(),
        app.path().local_data_dir().ok().as_deref(),
        app.path().home_dir().ok().as_deref(),
    );
    (mine, user)
}

/// Sends a command from Rust (the action hotkeys). It runs in the background; a failure there
/// comes back as an `error` Event (and, for an action, an aborted `action_end`).
pub fn send(app: &AppHandle, command: &Command) -> Result<(), String> {
    if command.needs_link() && app.state::<Hermes>().link().is_none() {
        if let Ok(value) = serde_json::to_value(command) {
            crate::eventlog::record("out", &value);
        }
        return Err(NOT_CONNECTED.into());
    }
    let app = app.clone();
    let command = command.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(message) = handle(&app, &command).await {
            report_failure(&app, &command, message);
        }
    });
    Ok(())
}

fn report_failure(app: &AppHandle, command: &Command, message: String) {
    let id = match command {
        Command::Prompt { id, .. } | Command::RunAction { id, .. } => Some(id.clone()),
        _ => None,
    };
    emit(
        app,
        &Event::Error {
            id: id.clone(),
            error_kind: ErrorKind::Hermes,
            message,
        },
    );
    if let Command::RunAction { action, .. } = command {
        if let Some(id) = id {
            emit(
                app,
                &Event::ActionEnd {
                    id,
                    text: String::new(),
                    output: action.output,
                    aborted: true,
                    mood: None,
                },
            );
        }
    }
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
    handle(&app, &parse(message)?).await
}

/// The last status the bridge reported, for a window that missed the event.
#[tauri::command]
pub fn hermes_status(hermes: State<'_, Hermes>) -> Option<HermesState> {
    hermes.status()
}

#[tauri::command]
pub fn hermes_answer(app: AppHandle, answer: Answer) -> Result<(), String> {
    if let Ok(value) = serde_json::to_value(&answer) {
        crate::eventlog::record("out", &value);
    }
    let link = app.state::<Hermes>().link().ok_or(NOT_CONNECTED)?;
    link.answer(&answer)
}

/// Odysseus' own Hermes home (ADR 0001): beside the settings, never the user's own Hermes.
pub fn home_dir(store: &Store) -> std::path::PathBuf {
    home::home_dir(&store.data_dir)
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
    fn the_last_status_is_remembered() {
        let hermes = Hermes::default();
        assert_eq!(hermes.status(), None);
        let state = HermesState::Starting { first_run: true };
        hermes.remember(&state);
        assert_eq!(hermes.status(), Some(state));
    }

    #[test]
    fn windows_hide_from_capture_while_hermes_uses_the_computer() {
        let start = |name: &str| Event::ToolStart {
            id: "p".into(),
            tool_call_id: "c".into(),
            name: name.into(),
            summary: String::new(),
        };
        assert_eq!(capture_change(&start("computer_use")), Some(true));
        assert_eq!(capture_change(&start("terminal")), None);
        let end = Event::ReplyEnd {
            id: "p".into(),
            text: String::new(),
            aborted: true,
            mood: None,
        };
        assert_eq!(capture_change(&end), Some(false));
        let error = |id: Option<&str>| Event::Error {
            id: id.map(str::to_string),
            error_kind: ErrorKind::Hermes,
            message: "x".into(),
        };
        assert_eq!(capture_change(&error(Some("p"))), Some(false));
        // A Settings failure is not the turn's: Hermes may still be using the computer.
        assert_eq!(capture_change(&error(None)), None);
        let action = Event::ActionEnd {
            id: "a".into(),
            text: String::new(),
            output: protocol::ActionOutput::Show,
            aborted: false,
            mood: None,
        };
        assert_eq!(capture_change(&action), Some(false));
        let ready = Event::Status(HermesState::Ready {
            version: "1".into(),
        });
        assert_eq!(capture_change(&ready), None);
        let starting = Event::Status(HermesState::Starting { first_run: false });
        assert_eq!(capture_change(&starting), Some(false));
    }

    #[test]
    fn history_delete_runs_hermes_sessions_delete() {
        assert_eq!(
            delete_args(" s1 ").unwrap(),
            ["sessions", "delete", "s1", "--yes"]
        );
        assert!(delete_args("--all").is_err());
        assert!(delete_args("  ").is_err());
    }

    #[test]
    fn failures_skip_routine_log_lines() {
        let stderr = "2026 [INFO] started\n2026 [ERROR] no module named x\n\n2026 [INFO] bye";
        assert_eq!(
            failure_text("Hermes stopped", stderr),
            "Hermes stopped: 2026 [ERROR] no module named x"
        );
        assert_eq!(
            failure_text("Hermes stopped", "[INFO] only chatter"),
            "Hermes stopped"
        );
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
