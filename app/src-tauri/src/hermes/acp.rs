//! The ACP client: one `Link` is one running `hermes-acp` process. It routes `session/update`s
//! to the current thread, running actions or a history load, turns permission requests into
//! events, and runs the UI's commands. The pure translation is in `translate.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::home;
use super::mood::{self, MoodFilter};
use super::protocol::{
    ActionOutput, ActionSpec, Answer, Command, ErrorKind, Event, HistoryEntry, HistoryKind,
    ThreadReason, TranscriptItem,
};
use super::rpc::{Handler, Incoming, Rpc, RpcError};
use super::translate::{self, SessionView, Sink};
use crate::capture::{ImageAttachment, NowLine};

/// Where the link sends its events (the shell's `emit`, or a test's collector).
pub type EmitFn = Box<dyn Fn(&Event) + Send + Sync>;

/// The most sessions History lists.
const HISTORY_MAX: usize = 200;
/// Pages of the session list read when looking for one thread's stored title.
const HISTORY_PAGES_MAX: usize = 20;
/// How long a reply taken back after a `hermes-acp` restart waits for the gateway to say it
/// still runs before it ends as failed.
const ADOPT_WAIT: Duration = Duration::from_secs(30);

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The reply (or thread action) running in the current thread.
struct Turn {
    id: String,
    session: String,
    /// Some: an action run in the thread, whose text is action_delta.
    output: Option<ActionOutput>,
    /// Some: a turn this link didn't start (a reply that outlived the last `hermes-acp`); the
    /// gateway's word ends it, not a prompt answer.
    adopted: Option<Adopted>,
}

/// What a link knows of a turn it took back from an earlier `hermes-acp`.
struct Adopted {
    /// What had streamed before the restart.
    seed: String,
    /// The gateway said the turn still runs.
    confirmed: bool,
}

/// A reply that was running when `hermes-acp` closed unexpectedly. Turns run in Hermes's gateway
/// daemon, which outlives `hermes-acp`, so the next link takes it back (`Link::adopt`).
#[derive(Clone, Debug, PartialEq)]
pub struct Orphan {
    pub id: String,
    pub session: String,
    output: Option<ActionOutput>,
    /// What had streamed before the close.
    text: String,
    /// The gateway said the turn ended before a link took it back: its final text, empty when
    /// it gave none.
    pub done: Option<String>,
    /// The gateway said the turn still runs.
    pub running: bool,
    /// The mood tag of what had streamed.
    mood: Option<String>,
}

impl Orphan {
    fn from_turn(turn: Turn, streamed: &str, mood: Option<String>) -> Orphan {
        let seed = turn.adopted.map(|a| a.seed).unwrap_or_default();
        Orphan {
            id: turn.id,
            session: turn.session,
            output: turn.output,
            text: seed + streamed,
            done: None,
            running: false,
            mood,
        }
    }

    /// The events that end it as stopped by the user: what had streamed, aborted, no error.
    fn stopped_events(&self) -> Vec<Event> {
        let mut events = self.end_events(Some(""));
        for event in &mut events {
            match event {
                Event::ReplyEnd { aborted, .. } | Event::ActionEnd { aborted, .. } => *aborted = true,
                _ => {}
            }
        }
        events
    }

    /// The events that end it: done with `text` (what had streamed when that is empty), or
    /// failed when `text` is None.
    fn end_events(&self, text: Option<&str>) -> Vec<Event> {
        let (text, aborted, mood) = match text {
            Some(t) if !t.trim().is_empty() => {
                let (mood, t) = mood::strip(t);
                (t, false, mood.or_else(|| self.mood.clone()))
            }
            Some(_) => (self.text.clone(), false, self.mood.clone()),
            None => (self.text.clone(), true, self.mood.clone()),
        };
        let mut events = Vec::new();
        if aborted {
            events.push(Event::Error {
                id: Some(self.id.clone()),
                error_kind: ErrorKind::Hermes,
                message: STOPPED.into(),
            });
        }
        events.push(match self.output {
            None => Event::ReplyEnd {
                id: self.id.clone(),
                text,
                aborted,
                mood,
            },
            Some(output) => Event::ActionEnd {
                id: self.id.clone(),
                text,
                output,
                aborted,
                mood,
            },
        });
        events
    }
}

/// What a reply that `hermes-acp` took down with it says.
const STOPPED: &str = "Hermes stopped while answering.";

/// A replace/show action running in a session of its own.
struct ActionRun {
    id: String,
    output: ActionOutput,
    text: String,
    /// Takes the mood tag off the start of the text (`mood`).
    filter: MoodFilter,
    mood: Option<String>,
}

struct PendingPerm {
    rpc_id: Value,
    session: String,
}

struct State {
    view: SessionView,
    turn: Option<Turn>,
    actions: HashMap<String, ActionRun>,
    loads: HashMap<String, SessionView>,
    perms: HashMap<String, PendingPerm>,
    next_perm: u64,
    thinking_level: Option<String>,
    thinking_levels: Vec<String>,
    /// The model the thread uses (`provider:model`), from its config options.
    thread_model: Option<String>,
    /// The thread's ACP config options, as Hermes last sent them (the model choices are in it).
    config_options: Value,
    /// The model Hermes's gateway says the thread runs, once it said (empty: it doesn't know).
    /// It wins over ACP's model option, which names the catalog's first model for a thread with
    /// no model of its own.
    gateway_model: Option<String>,
    /// The current turn, set aside when `hermes-acp` closed under it (`finish_turn`), until the
    /// shell takes it (`orphan_turn`).
    orphan: Option<Orphan>,
    /// The id of the turn the user asked to stop: however it then ends, it ends as stopped.
    stop_asked: Option<String>,
}

pub enum Open {
    Resume(String),
    New,
}

pub struct Link {
    emit: EmitFn,
    data_dir: PathBuf,
    cwd: PathBuf,
    rpc: OnceLock<Arc<Rpc>>,
    state: Mutex<State>,
    /// The link is being stopped on purpose (`stop_for_restart`): its close ends turns as stopped.
    deliberate: AtomicBool,
}

/// Whether `text` invokes a Hermes slash command (starts with `/name` with no second `/`).
/// Paths like `/etc/hosts` or prose containing `/skill` return `false`.
pub fn is_slash_command(text: &str) -> bool {
    let stripped = text.trim_start();
    let Some(rest) = stripped.strip_prefix('/') else {
        return false;
    };
    let token = rest.split(char::is_whitespace).next().unwrap_or("");
    !token.is_empty() && !token.contains('/')
}

/// Drops a leading `/steer` or `/s` command prefix when steering a running turn.
pub fn strip_steer_prefix(text: &str) -> &str {
    let stripped = text.trim_start();
    let Some(rest) = stripped.strip_prefix('/') else {
        return text;
    };
    let token_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let token = &rest[..token_end];
    if (token.eq_ignore_ascii_case("steer") || token.eq_ignore_ascii_case("s"))
        && token_end < rest.len()
    {
        return rest[token_end..].trim_start();
    }
    text
}

fn blocks(text: &str, images: &[ImageAttachment]) -> Value {
    let mut list = vec![json!({ "type": "text", "text": text })];
    for image in images {
        list.push(json!({ "type": "image", "data": image.data, "mimeType": image.mime_type }));
    }
    Value::Array(list)
}

fn text_result(value: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// ISO-8601 time (or a number of seconds or ms) as ms since epoch; 0 if unknown.
fn parse_time(value: Option<&Value>) -> u64 {
    match value {
        Some(Value::String(s)) => chrono::DateTime::parse_from_rfc3339(s)
            .map(|d| d.timestamp_millis().max(0) as u64)
            .unwrap_or(0),
        Some(Value::Number(n)) => {
            let v = n.as_f64().unwrap_or(0.0).max(0.0) as u64;
            if v < 100_000_000_000 {
                v * 1000
            } else {
                v
            }
        }
        _ => 0,
    }
}

impl Link {
    /// Starts `hermes-acp`. The returned link is not initialized yet.
    pub async fn start(
        emit: EmitFn,
        program: &Path,
        hermes_home: &Path,
        data_dir: &Path,
        cwd: &Path,
    ) -> Result<Arc<Link>, String> {
        let link = Arc::new(Link {
            emit,
            data_dir: data_dir.to_path_buf(),
            cwd: cwd.to_path_buf(),
            rpc: OnceLock::new(),
            state: Mutex::new(State {
                view: SessionView::new(""),
                turn: None,
                actions: HashMap::new(),
                loads: HashMap::new(),
                perms: HashMap::new(),
                next_perm: 0,
                thinking_level: None,
                thinking_levels: Vec::new(),
                thread_model: None,
                config_options: Value::Null,
                gateway_model: None,
                orphan: None,
                stop_asked: None,
            }),
            deliberate: AtomicBool::new(false),
        });
        let weak = Arc::downgrade(&link);
        let handler: Handler = Box::new(move |incoming| match weak.upgrade() {
            Some(link) => link.on_incoming(incoming),
            None => None,
        });
        let rpc = Rpc::spawn(program, hermes_home, cwd, handler)
            .await
            .map_err(|e| format!("Couldn't start Hermes ({}): {e}", program.display()))?;
        let _ = link.rpc.set(rpc);
        Ok(link)
    }

    pub fn rpc(&self) -> &Arc<Rpc> {
        self.rpc.get().expect("set in start")
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, event: &Event) {
        (self.emit)(event);
    }

    fn emit_all(&self, events: Vec<Event>) {
        for event in &events {
            self.emit(event);
        }
    }

    fn cwd_text(&self) -> String {
        self.cwd.display().to_string()
    }

    /// `initialize`; the agent's version.
    pub async fn initialize(&self) -> Result<String, String> {
        let result = self
            .rpc()
            .call(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {
                        "fs": { "readTextFile": false, "writeTextFile": false },
                        "terminal": false
                    }
                }),
            )
            .await
            .map_err(|e| e.message())?;
        Ok(result
            .pointer("/agentInfo/version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string())
    }

    /// Resumes the saved thread, or starts a new one (always, with `fresh`).
    pub async fn open_first_thread(&self, fresh: bool) -> Result<(), String> {
        if let Some(id) = home::read_thread_id(&self.data_dir).filter(|_| !fresh) {
            if self
                .open_thread(Open::Resume(id), ThreadReason::Resume)
                .await
                .is_ok()
            {
                return Ok(());
            }
        }
        self.open_thread(Open::New, ThreadReason::Resume).await
    }

    // ── incoming ──

    fn on_incoming(&self, incoming: Incoming) -> Option<Result<Value, (i64, String)>> {
        match incoming {
            Incoming::Notification { method, params } => {
                if method == "session/update" {
                    self.on_update(&params);
                }
                None
            }
            Incoming::Request { id, method, params } => {
                if method == "session/request_permission" {
                    self.on_permission(id, &params);
                    None
                } else {
                    Some(Err((-32601, format!("method not found: {method}"))))
                }
            }
        }
    }

    fn on_update(&self, params: &Value) {
        let Some((session, update)) = translate::parse_update(params) else {
            return;
        };
        let now = now_ms();
        let events = {
            let mut st = self.lock();
            if session == st.view.session_id() {
                let sink = match &st.turn {
                    Some(Turn {
                        id, output: None, ..
                    }) => Sink::Reply(id.clone()),
                    Some(Turn {
                        id,
                        output: Some(_),
                        ..
                    }) => Sink::Action(id.clone()),
                    None => Sink::Quiet,
                };
                let mut events = st.view.apply(update, &sink, now);
                // Hermes repeats the config options after most updates: say it once.
                events.retain(|e| match e {
                    Event::ThinkingChanged { level, levels } => {
                        let same = st.thinking_level.as_deref() == Some(level.as_str())
                            && st.thinking_levels == *levels;
                        st.thinking_level = Some(level.clone());
                        st.thinking_levels = levels.clone();
                        !same
                    }
                    // Once the gateway named the model, ACP's guess doesn't replace it.
                    Event::ModelChanged { .. } if st.gateway_model.is_some() => false,
                    Event::ModelChanged { model } => {
                        let model = (!model.is_empty()).then(|| model.clone());
                        let same = st.thread_model == model;
                        st.thread_model = model;
                        !same
                    }
                    _ => true,
                });
                events
            } else if let Some(run) = st.actions.get_mut(session) {
                let mut events = Vec::new();
                if update.get("sessionUpdate").and_then(Value::as_str)
                    == Some("agent_message_chunk")
                {
                    let delta = update
                        .pointer("/content/text")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let delta = run.filter.feed(delta);
                    if let Some(mood) = run.filter.take_mood() {
                        run.mood = Some(mood);
                    }
                    if !delta.is_empty() {
                        run.text.push_str(&delta);
                        events.push(Event::ActionDelta {
                            id: run.id.clone(),
                            delta,
                        });
                    }
                }
                events
            } else if let Some(view) = st.loads.get_mut(session) {
                view.apply(update, &Sink::Quiet, now);
                Vec::new()
            } else {
                Vec::new()
            }
        };
        self.emit_all(events);
    }

    fn on_permission(&self, rpc_id: Value, params: &Value) {
        let session = params
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let event = {
            let mut st = self.lock();
            let id = if session == st.view.session_id() {
                st.turn.as_ref().map(|t| t.id.clone())
            } else {
                st.actions.get(&session).map(|r| r.id.clone())
            };
            st.next_perm += 1;
            let request_id = format!("perm-{}", st.next_perm);
            st.perms
                .insert(request_id.clone(), PendingPerm { rpc_id, session });
            translate::permission_event(params, request_id, id)
        };
        self.emit(&event);
    }

    /// The user's answer to a permission prompt.
    pub fn answer(&self, answer: &Answer) -> Result<(), String> {
        let pending = self
            .lock()
            .perms
            .remove(&answer.request_id)
            .ok_or("That question was already answered")?;
        self.rpc().respond(
            pending.rpc_id,
            translate::permission_outcome(answer.option_id.as_deref()),
        );
        self.emit(&Event::PermissionClosed {
            request_id: answer.request_id.clone(),
        });
        Ok(())
    }

    /// Cancels the open prompts of one session (the turn ended or the thread changed).
    fn close_perms(&self, session: &str) {
        let closed: Vec<(String, PendingPerm)> = {
            let mut st = self.lock();
            let ids: Vec<String> = st
                .perms
                .iter()
                .filter(|(_, p)| p.session == session)
                .map(|(k, _)| k.clone())
                .collect();
            ids.into_iter()
                .filter_map(|k| st.perms.remove(&k).map(|p| (k, p)))
                .collect()
        };
        for (request_id, pending) in closed {
            self.rpc()
                .respond(pending.rpc_id, translate::permission_outcome(None));
            self.emit(&Event::PermissionClosed { request_id });
        }
    }

    /// The process ended: nothing can answer the open prompts any more.
    pub fn on_closed(&self) {
        let ids: Vec<String> = self.lock().perms.drain().map(|(k, _)| k).collect();
        for request_id in ids {
            self.emit(&Event::PermissionClosed { request_id });
        }
    }

    // ── threads ──

    /// Makes `how` the current thread. On failure the previous thread stays.
    pub async fn open_thread(&self, how: Open, reason: ThreadReason) -> Result<(), String> {
        let old_session = self.lock().view.session_id().to_string();
        let (previous, result) = match &how {
            Open::Resume(id) => {
                // The old turn goes with the old view: the resume's replayed history must not
                // stream into it.
                let previous = {
                    let mut st = self.lock();
                    st.turn = None;
                    st.gateway_model = None;
                    std::mem::replace(&mut st.view, SessionView::new(id))
                };
                let params = json!({ "sessionId": id, "cwd": self.cwd_text(), "mcpServers": [] });
                (
                    Some(previous),
                    self.rpc().call("session/resume", params).await,
                )
            }
            Open::New => {
                let params = json!({ "cwd": self.cwd_text(), "mcpServers": [] });
                (None, self.rpc().call("session/new", params).await)
            }
        };
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                if let Some(previous) = previous {
                    self.lock().view = previous;
                }
                return Err(e.message());
            }
        };
        let session_id = match &how {
            Open::Resume(id) => id.clone(),
            Open::New => result
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or("Hermes gave no session id")?
                .to_string(),
        };
        if !old_session.is_empty() && old_session != session_id {
            self.close_perms(&old_session);
        }
        let title = {
            let mut st = self.lock();
            if matches!(how, Open::New) {
                st.view = SessionView::new(&session_id);
            }
            st.turn = None;
            st.gateway_model = None;
            st.view.title.clone()
        };
        // session/resume doesn't repeat the title; Hermes's session list has it.
        let title = match (title, &how) {
            (Some(t), _) if !t.trim().is_empty() => Some(t),
            (_, Open::Resume(_)) => {
                let stored = self.stored_title(&session_id).await;
                if stored.is_some() {
                    self.lock().view.title = stored.clone();
                }
                stored
            }
            (other, Open::New) => other,
        };
        home::write_thread_id(&self.data_dir, &session_id);
        if let Some(options) = result.get("configOptions") {
            self.on_config_options(options);
        }
        self.emit(&Event::ThreadChanged {
            reason,
            session_id,
            title,
        });
        Ok(())
    }

    /// The model the current thread uses, as Hermes last said.
    pub fn thread_model(&self) -> Option<String> {
        self.lock().thread_model.clone()
    }

    /// Whether `thread` is the current thread.
    pub fn is_current(&self, thread: &str) -> bool {
        self.lock().view.session_id() == thread
    }

    /// The thinking levels Hermes offers for the current thread (empty until it said).
    pub fn thinking_levels(&self) -> Vec<String> {
        self.lock().thinking_levels.clone()
    }

    fn on_config_options(&self, options: &Value) {
        let gateway_knows = {
            let mut st = self.lock();
            st.config_options = options.clone();
            if st.gateway_model.is_none() {
                st.thread_model = translate::model_from_options(options);
            }
            st.gateway_model.is_some()
        };
        if !gateway_knows {
            self.emit(&translate::model_event(options));
        }
        if let Some((level, levels)) = translate::thinking_from_options(options) {
            {
                let mut st = self.lock();
                st.thinking_level = Some(level.clone());
                st.thinking_levels = levels.clone();
            }
            self.emit(&Event::ThinkingChanged { level, levels });
        }
    }

    /// The reply running in the thread: its id, and whether this link took it back from an
    /// earlier `hermes-acp` (then ACP's cancel can't stop it).
    pub fn running_turn(&self) -> Option<(String, bool)> {
        let st = self.lock();
        st.turn.as_ref().map(|t| (t.id.clone(), t.adopted.is_some()))
    }

    /// Nothing is running in the thread or in an action: Hermes can be reloaded now.
    pub fn is_idle(&self) -> bool {
        let st = self.lock();
        st.turn.is_none() && st.actions.is_empty() && st.perms.is_empty()
    }

    // ── what Hermes's gateway says (the shell's thread watcher, `admin::watch_thread`) ──

    /// The gateway named the model `thread` runs (`provider:model`; empty when it doesn't know
    /// yet). For the current thread it is what the bar and Settings show from now on.
    pub fn on_gateway_model(&self, thread: &str, model: &str) {
        let shown = (!model.is_empty()).then(|| model.to_string());
        {
            let mut st = self.lock();
            if st.view.session_id() != thread {
                return;
            }
            st.gateway_model = Some(model.to_string());
            if st.thread_model == shown {
                return;
            }
            st.thread_model = shown;
        }
        self.emit(&Event::ModelChanged {
            model: model.to_string(),
        });
    }

    /// About to be stopped on purpose (a restart): the running reply and actions are cancelled,
    /// and the close that follows ends them as stopped, not failed or set aside.
    pub fn stop_for_restart(&self) {
        self.deliberate.store(true, Ordering::SeqCst);
        self.cancel();
    }

    /// The reply that was running when `hermes-acp` closed unexpectedly, for the next link to
    /// take back; none after a deliberate stop.
    pub fn orphan_turn(&self) -> Option<Orphan> {
        if self.deliberate.load(Ordering::SeqCst) {
            return None;
        }
        let mut st = self.lock();
        if let Some(orphan) = st.orphan.take() {
            return Some(orphan);
        }
        let turn = st.turn.take()?;
        let mood = st.view.finish_turn();
        Some(Orphan::from_turn(turn, st.view.turn_text(), mood))
    }

    /// Takes back a reply that outlived the last `hermes-acp`. In the current thread, ACP's
    /// updates stream into the same reply again and the gateway's word ends it (`on_gateway_turn`);
    /// if the gateway doesn't say it still runs within `ADOPT_WAIT`, it ends as failed. A reply
    /// of another thread ends as failed at once.
    pub fn adopt(self: &Arc<Self>, orphan: Orphan) {
        if self.lock().view.session_id() != orphan.session {
            self.emit_all(orphan.end_events(None));
            return;
        }
        if let Some(text) = &orphan.done {
            self.emit_all(orphan.end_events(Some(text)));
            return;
        }
        {
            let mut st = self.lock();
            st.turn = Some(Turn {
                id: orphan.id.clone(),
                session: orphan.session.clone(),
                output: orphan.output,
                adopted: Some(Adopted {
                    seed: orphan.text.clone(),
                    confirmed: orphan.running,
                }),
            });
            st.view.begin_turn();
        }
        if orphan.output.is_none() {
            self.emit(&Event::ReplyResumed {
                id: orphan.id.clone(),
                text: orphan.text.clone(),
            });
        }
        if !orphan.running {
            let link = Arc::downgrade(self);
            let id = orphan.id;
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(ADOPT_WAIT).await;
                if let Some(link) = link.upgrade() {
                    link.end_adopted(
                        |t| t.id == id && t.adopted.as_ref().is_some_and(|a| !a.confirmed),
                        None,
                    );
                }
            });
        }
    }

    /// The gateway says whether a turn runs in `thread`: a taken-back reply there is confirmed,
    /// or ended. `text`: the turn's final text, when the gateway said it ended with one.
    /// False when no taken-back reply is running there.
    pub fn on_gateway_turn(&self, thread: &str, running: bool, text: Option<&str>) -> bool {
        let adopted_here = |t: &Turn| t.session == thread && t.adopted.is_some();
        if running {
            let mut st = self.lock();
            return match st.turn.as_mut().filter(|t| adopted_here(t)) {
                Some(turn) => {
                    if let Some(adopted) = turn.adopted.as_mut() {
                        adopted.confirmed = true;
                    }
                    true
                }
                None => false,
            };
        }
        self.end_adopted(adopted_here, Some(text.unwrap_or("")))
    }

    /// Ends the taken-back reply when `which` matches it: done with `text` (what streamed when
    /// empty), or failed when `text` is None. False when there was none.
    fn end_adopted(&self, which: impl Fn(&Turn) -> bool, text: Option<&str>) -> bool {
        let orphan = {
            let mut st = self.lock();
            if !st.turn.as_ref().is_some_and(&which) {
                return false;
            }
            let turn = st.turn.take().expect("checked");
            let stopped = st.stop_asked.as_deref() == Some(turn.id.as_str());
            let mood = st.view.finish_turn();
            let orphan = Orphan::from_turn(turn, st.view.turn_text(), mood);
            if text.is_none() || stopped {
                st.view.mark_aborted();
            }
            (orphan, stopped)
        };
        let (orphan, stopped) = orphan;
        if stopped {
            self.emit_all(orphan.stopped_events());
            return true;
        }
        self.emit_all(orphan.end_events(text));
        true
    }

    /// Switches the current thread to `provider`'s `model` when Hermes offers it among the
    /// thread's model choices (ids look like `provider:model`); quietly does nothing otherwise.
    pub async fn set_model(&self, provider: &str, model: &str) {
        let (session, value) = {
            let st = self.lock();
            (
                st.view.session_id().to_string(),
                translate::model_option_value(&st.config_options, provider, model),
            )
        };
        let Some(value) = value else { return };
        if !self.is_idle() {
            return;
        }
        // A model picked here: ACP's answer says it, until the gateway reports again.
        self.lock().gateway_model = None;
        let answer = self
            .rpc()
            .call(
                "session/set_config_option",
                json!({ "sessionId": session, "configId": "model", "value": value }),
            )
            .await;
        if let Some(options) = answer.ok().as_ref().and_then(|a| a.get("configOptions")) {
            self.on_config_options(options);
        }
    }

    /// Moves the current thread to `level` too, after the default changed, when nothing is
    /// running and Hermes offers that level for the thread; quietly does nothing otherwise.
    pub async fn set_thinking_default(&self, level: &str) {
        let offered = self.lock().thinking_levels.iter().any(|l| l == level);
        if offered && self.is_idle() {
            let _ = self.set_thinking(level).await;
        }
    }

    async fn set_thinking(&self, level: &str) -> Result<Value, String> {
        let session = self.lock().view.session_id().to_string();
        let result = self
            .rpc()
            .call(
                "session/set_config_option",
                json!({ "sessionId": session, "configId": "reasoning_effort", "value": level }),
            )
            .await
            .map_err(|e| e.message())?;
        // Only a level Hermes confirmed is shown; without options in the answer, the next
        // config update says it.
        if let Some(options) = result.get("configOptions") {
            self.on_config_options(options);
        }
        Ok(Value::Null)
    }

    /// The title Hermes stored for `session_id`, from its session list; None when it has none.
    async fn stored_title(&self, session_id: &str) -> Option<String> {
        let mut cursor: Option<String> = None;
        for _ in 0..HISTORY_PAGES_MAX {
            let mut params = json!({});
            if let Some(c) = &cursor {
                params["cursor"] = json!(c);
            }
            let result = self.rpc().call("session/list", params).await.ok()?;
            let found = result
                .get("sessions")
                .and_then(Value::as_array)
                .and_then(|list| {
                    list.iter()
                        .find(|s| s.get("sessionId").and_then(Value::as_str) == Some(session_id))
                });
            if let Some(session) = found {
                return session
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string);
            }
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .map(str::to_string);
            cursor.as_ref()?;
        }
        None
    }

    async fn history_list(&self, query: Option<&str>) -> Result<Value, String> {
        let mut sessions: Vec<Value> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut params = json!({});
            if let Some(c) = &cursor {
                params["cursor"] = json!(c);
            }
            let result = self
                .rpc()
                .call("session/list", params)
                .await
                .map_err(|e| e.message())?;
            if let Some(list) = result.get("sessions").and_then(Value::as_array) {
                sessions.extend(list.iter().cloned());
            }
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .map(str::to_string);
            if cursor.is_none() || sessions.len() >= HISTORY_MAX {
                break;
            }
        }
        let current = self.lock().view.session_id().to_string();
        let actions = home::read_action_sessions(&self.data_dir);
        let needle = query.map(str::to_lowercase).filter(|q| !q.is_empty());
        let mut entries: Vec<HistoryEntry> = sessions
            .iter()
            .filter_map(|s| {
                let id = s.get("sessionId")?.as_str()?.to_string();
                let title = s
                    .get("title")
                    .and_then(Value::as_str)
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or("Untitled")
                    .to_string();
                Some(HistoryEntry {
                    kind: if actions.contains(&id) {
                        HistoryKind::Action
                    } else {
                        HistoryKind::Thread
                    },
                    current: id == current,
                    updated_at: parse_time(s.get("updatedAt")),
                    id,
                    title,
                })
            })
            .filter(|e| {
                needle
                    .as_ref()
                    .is_none_or(|n| e.title.to_lowercase().contains(n))
            })
            .collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.updated_at));
        entries.truncate(HISTORY_MAX);
        text_result(&entries)
    }

    async fn history_read(&self, session_id: &str) -> Result<Value, String> {
        {
            let st = self.lock();
            if st.view.session_id() == session_id {
                return text_result(&st.view.items);
            }
        }
        self.lock()
            .loads
            .insert(session_id.to_string(), SessionView::new(session_id));
        let params = json!({ "sessionId": session_id, "cwd": self.cwd_text(), "mcpServers": [] });
        let result = self.rpc().call("session/load", params).await;
        let view = self.lock().loads.remove(session_id);
        result.map_err(|e| e.message())?;
        let items: Vec<TranscriptItem> = view.map(|v| v.items).unwrap_or_default();
        text_result(&items)
    }

    // ── commands ──

    pub async fn handle(self: &Arc<Self>, command: &Command) -> Result<Value, String> {
        match command {
            Command::Prompt {
                id,
                text,
                now,
                images,
            } => {
                self.prompt(id, text, now.as_ref(), images.as_deref().unwrap_or(&[]))
                    .await
            }
            Command::Cancel => {
                {
                    let mut st = self.lock();
                    st.stop_asked = st.turn.as_ref().map(|t| t.id.clone());
                }
                self.cancel();
                Ok(Value::Null)
            }
            Command::Clear => {
                self.cancel();
                self.open_thread(Open::New, ThreadReason::Clear).await?;
                Ok(Value::Null)
            }
            Command::SetThinking { level } => self.set_thinking(level).await,
            Command::Transcript => text_result(&self.lock().view.items),
            Command::HistoryList { query } => self.history_list(query.as_deref()).await,
            Command::HistoryRead { session_id } => self.history_read(session_id).await,
            Command::HistoryRestore { session_id } => {
                self.cancel();
                self.open_thread(Open::Resume(session_id.clone()), ThreadReason::Restore)
                    .await?;
                Ok(Value::Null)
            }
            Command::RunAction { id, action, text } => self.run_action(id, action, text).await,
            // Handled before a link is needed (mod.rs): credentials, restart, the admin bridge.
            _ => Ok(Value::Null),
        }
    }

    /// Stops the running reply and every running action.
    fn cancel(&self) {
        let sessions: Vec<String> = {
            let st = self.lock();
            let mut list: Vec<String> = st.actions.keys().cloned().collect();
            if let Some(turn) = &st.turn {
                list.push(turn.session.clone());
            }
            list
        };
        for session in sessions {
            self.rpc()
                .notify("session/cancel", json!({ "sessionId": session }));
        }
    }

    async fn prompt(
        self: &Arc<Self>,
        id: &str,
        text: &str,
        now: Option<&NowLine>,
        images: &[ImageAttachment],
    ) -> Result<Value, String> {
        let running = self.lock().turn.is_some();
        if running {
            return self.steer(strip_steer_prefix(text), images).await;
        }
        let mut full = text.to_string();
        if !is_slash_command(text) {
            if let Some(line) = now.and_then(translate::now_text) {
                full.push_str(&line);
            }
        }
        self.start_turn(id, text, blocks(&full, images), images.len() as u32, None);
        Ok(json!({ "steered": false }))
    }

    /// Feeds a message into the running turn (`/steer`). Hermes answers at once.
    async fn steer(&self, text: &str, images: &[ImageAttachment]) -> Result<Value, String> {
        let session = {
            let mut st = self.lock();
            st.view.push_user(text, images.len() as u32, true, now_ms());
            st.view.steer_acks += 1;
            st.view.session_id().to_string()
        };
        let result = self
            .rpc()
            .call(
                "session/prompt",
                json!({ "sessionId": session, "prompt": blocks(&format!("/steer {text}"), images) }),
            )
            .await;
        let ack = {
            let mut st = self.lock();
            st.view.steer_acks = st.view.steer_acks.saturating_sub(1);
            st.view.take_ack()
        };
        result.map_err(|e| e.message())?;
        if !ack.is_empty() {
            crate::eventlog::record("steer_ack", &json!(ack));
        }
        Ok(json!({ "steered": true }))
    }

    /// Starts a prompt turn in the current thread and answers its end in the background.
    fn start_turn(
        self: &Arc<Self>,
        id: &str,
        shown: &str,
        prompt: Value,
        images: u32,
        output: Option<ActionOutput>,
    ) {
        let session = {
            let mut st = self.lock();
            let session = st.view.session_id().to_string();
            st.turn = Some(Turn {
                id: id.to_string(),
                session: session.clone(),
                output,
                adopted: None,
            });
            st.view.begin_turn();
            st.view.push_user(shown, images, false, now_ms());
            session
        };
        if output.is_none() {
            self.emit(&Event::Thinking { id: id.to_string() });
        }
        let link = self.clone();
        let id = id.to_string();
        tauri::async_runtime::spawn(async move {
            let result = link
                .rpc()
                .call(
                    "session/prompt",
                    json!({ "sessionId": session, "prompt": prompt }),
                )
                .await;
            link.finish_turn(&id, &session, result);
        });
    }

    fn finish_turn(&self, id: &str, session: &str, result: Result<Value, RpcError>) {
        self.close_perms(session);
        let deliberate = self.deliberate.load(Ordering::SeqCst);
        if matches!(result, Err(RpcError::Closed)) && !deliberate {
            // `hermes-acp` went away but the gateway runs the turn on: set it aside for the
            // next link (`orphan_turn`), unless the shell already took it.
            let mut st = self.lock();
            if st.turn.as_ref().is_some_and(|t| t.id == id) {
                let turn = st.turn.take().expect("checked");
                let mood = st.view.finish_turn();
                let orphan = Orphan::from_turn(turn, st.view.turn_text(), mood);
                st.orphan = Some(orphan);
            }
            return;
        }
        let at = now_ms();
        let mut events = Vec::new();
        {
            let mut st = self.lock();
            let current = st.turn.as_ref().is_some_and(|t| t.id == id);
            let stop_asked = st.stop_asked.as_deref() == Some(id);
            let output = st.turn.as_ref().and_then(|t| t.output);
            let mood = if current { st.view.finish_turn() } else { None };
            let text = if current {
                st.view.turn_text().to_string()
            } else {
                String::new()
            };
            if current {
                st.turn = None;
            }
            let end = |text: String, aborted: bool| match output {
                None => Event::ReplyEnd {
                    id: id.to_string(),
                    text,
                    aborted,
                    mood: mood.clone(),
                },
                Some(output) => Event::ActionEnd {
                    id: id.to_string(),
                    text,
                    output,
                    aborted,
                    mood: mood.clone(),
                },
            };
            match result {
                Ok(value) => {
                    // Stopped through the gateway (`session.interrupt`), ACP may not say cancelled.
                    let aborted = stop_asked
                        || value.get("stopReason").and_then(Value::as_str) == Some("cancelled");
                    if aborted && current {
                        st.view.mark_aborted();
                    }
                    events.push(end(text, aborted));
                }
                // Stopped on purpose (a restart): ended as stopped, no error.
                Err(RpcError::Closed) => {
                    if current {
                        st.view.mark_aborted();
                    }
                    events.push(end(text, true));
                }
                Err(error) => {
                    let (kind, message) = failure(&error, &text);
                    if current {
                        st.view.push_error(kind, &message, at);
                    }
                    events.push(Event::Error {
                        id: Some(id.to_string()),
                        error_kind: kind,
                        message,
                    });
                    events.push(end(text, true));
                }
            }
        }
        self.emit_all(events);
    }

    async fn run_action(
        self: &Arc<Self>,
        id: &str,
        action: &ActionSpec,
        text: &str,
    ) -> Result<Value, String> {
        match action.output {
            ActionOutput::Agent => {
                let prompt = format!("{}\n\nSelected text: {text}", action.prompt);
                self.prompt(id, &prompt, None, &[]).await
            }
            output => {
                let prompt = format!("{}\n\n{text}", action.prompt);
                if action.use_thread_context {
                    self.start_turn(id, &prompt, blocks(&prompt, &[]), 0, Some(output));
                    return Ok(Value::Null);
                }
                let params = json!({ "cwd": self.cwd_text(), "mcpServers": [] });
                let created = self
                    .rpc()
                    .call("session/new", params)
                    .await
                    .map_err(|e| e.message())?;
                let session = created
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .ok_or("Hermes gave no session id")?
                    .to_string();
                home::add_action_session(&self.data_dir, &session);
                self.lock().actions.insert(
                    session.clone(),
                    ActionRun {
                        id: id.to_string(),
                        output,
                        text: String::new(),
                        filter: MoodFilter::new(),
                        mood: None,
                    },
                );
                let link = self.clone();
                let id = id.to_string();
                tauri::async_runtime::spawn(async move {
                    let result = link
                        .rpc()
                        .call(
                            "session/prompt",
                            json!({ "sessionId": session, "prompt": blocks(&prompt, &[]) }),
                        )
                        .await;
                    link.finish_action(&id, &session, result);
                });
                Ok(Value::Null)
            }
        }
    }

    fn finish_action(&self, id: &str, session: &str, result: Result<Value, RpcError>) {
        self.close_perms(session);
        let run = self.lock().actions.remove(session);
        let (text, output, mood) = run
            .map(|mut r| {
                let left = r.filter.finish();
                (r.text + &left, r.output, r.mood)
            })
            .unwrap_or((String::new(), ActionOutput::Show, None));
        let mut events = Vec::new();
        match result {
            Ok(value) => {
                let aborted = value.get("stopReason").and_then(Value::as_str) == Some("cancelled");
                events.push(Event::ActionEnd {
                    id: id.to_string(),
                    text,
                    output,
                    aborted,
                    mood,
                });
            }
            Err(error) => {
                let (kind, message) = failure(&error, &text);
                events.push(Event::Error {
                    id: Some(id.to_string()),
                    error_kind: kind,
                    message,
                });
                events.push(Event::ActionEnd {
                    id: id.to_string(),
                    text,
                    output,
                    aborted: true,
                    mood: None,
                });
            }
        }
        self.emit_all(events);
    }
}

/// What to tell the user about a failed turn: its kind and one line.
fn failure(error: &RpcError, streamed: &str) -> (ErrorKind, String) {
    match error {
        RpcError::Closed => (ErrorKind::Hermes, STOPPED.into()),
        RpcError::Timeout => (ErrorKind::Hermes, "Hermes took too long to answer.".into()),
        RpcError::Remote { .. } => {
            let detail = error.message();
            let kind = translate::classify_error(streamed, &detail);
            let message = if streamed.trim().is_empty() {
                detail
            } else {
                // Hermes already explained it in the reply text; this is the short form.
                match kind {
                    ErrorKind::Auth => "Hermes can't sign in to its model provider.".into(),
                    ErrorKind::Network => "Hermes couldn't reach its model provider.".into(),
                    _ => "The model failed to answer.".into(),
                }
            };
            (kind, message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_in_the_forms_hermes_uses() {
        assert_eq!(
            parse_time(Some(&json!("2026-01-02T03:04:05Z"))),
            1_767_323_045_000
        );
        assert_eq!(parse_time(Some(&json!(1_767_323_045))), 1_767_323_045_000);
        assert_eq!(
            parse_time(Some(&json!(1_767_323_045_000u64))),
            1_767_323_045_000
        );
        assert_eq!(parse_time(Some(&json!("nonsense"))), 0);
        assert_eq!(parse_time(None), 0);
    }

    fn turn(adopted: Option<&str>, output: Option<ActionOutput>) -> Turn {
        Turn {
            id: "r1".into(),
            session: "t1".into(),
            output,
            adopted: adopted.map(|seed| Adopted {
                seed: seed.into(),
                confirmed: false,
            }),
        }
    }

    #[test]
    fn an_orphan_keeps_what_streamed_across_restarts() {
        let orphan = Orphan::from_turn(turn(None, None), "Hello", None);
        assert_eq!((orphan.id.as_str(), orphan.session.as_str()), ("r1", "t1"));
        assert_eq!(orphan.text, "Hello");
        // Taken back once, closed under again: what streamed both times.
        let again = Orphan::from_turn(turn(Some("Hello"), None), ", world", None);
        assert_eq!(again.text, "Hello, world");
        assert_eq!((again.done.clone(), again.running), (None, false));
    }

    #[test]
    fn an_orphan_ends_with_the_gateways_text_or_fails() {
        let orphan = Orphan::from_turn(turn(None, None), "Partial", None);
        let end = |text: &str, aborted: bool| Event::ReplyEnd {
            id: "r1".into(),
            text: text.into(),
            aborted,
            mood: None,
        };
        assert_eq!(
            orphan.end_events(Some("Whole answer")),
            [end("Whole answer", false)]
        );
        // Ended with no text from the gateway: what streamed.
        assert_eq!(orphan.end_events(Some("")), [end("Partial", false)]);
        assert_eq!(
            orphan.end_events(None),
            [
                Event::Error {
                    id: Some("r1".into()),
                    error_kind: ErrorKind::Hermes,
                    message: STOPPED.into(),
                },
                end("Partial", true)
            ]
        );
        let action = Orphan::from_turn(turn(None, Some(ActionOutput::Show)), "x", None);
        assert_eq!(
            action.end_events(Some("y")),
            [Event::ActionEnd {
                id: "r1".into(),
                text: "y".into(),
                output: ActionOutput::Show,
                aborted: false,
                mood: None,
            }]
        );
    }

    #[test]
    fn an_orphan_ends_with_its_mood_and_without_the_tag() {
        let orphan = Orphan::from_turn(turn(None, None), "Partial", Some("thinking".into()));
        let end = |text: &str, mood: &str| Event::ReplyEnd {
            id: "r1".into(),
            text: text.into(),
            aborted: false,
            mood: Some(mood.into()),
        };
        assert_eq!(
            orphan.end_events(Some("[mood:proud] Whole answer")),
            [end("Whole answer", "proud")]
        );
        assert_eq!(orphan.end_events(Some("")), [end("Partial", "thinking")]);
    }

    #[test]
    fn failures_are_short_when_hermes_already_explained() {
        let remote = RpcError::Remote {
            code: -32603,
            message: "Internal error".into(),
            data: Some(json!({ "details": "admitted_turn_failed" })),
        };
        assert_eq!(
            failure(&remote, "No API key found for provider"),
            (
                ErrorKind::Auth,
                "Hermes can't sign in to its model provider.".into()
            )
        );
        let (kind, message) = failure(&remote, "");
        assert_eq!(kind, ErrorKind::Model);
        assert!(message.contains("admitted_turn_failed"));
        assert_eq!(failure(&RpcError::Closed, "").0, ErrorKind::Hermes);
    }

    #[test]
    fn prompts_carry_their_images() {
        let image = ImageAttachment {
            data: "AAAA".into(),
            mime_type: "image/png".into(),
        };
        assert_eq!(
            blocks("hi", &[image]),
            json!([
                { "type": "text", "text": "hi" },
                { "type": "image", "data": "AAAA", "mimeType": "image/png" }
            ])
        );
    }

    #[test]
    fn slash_detection_matches_commands_and_skips_paths() {
        assert!(is_slash_command("/status"));
        assert!(is_slash_command("  /model sonnet"));
        assert!(is_slash_command("/github-pr fix #12"));
        assert!(!is_slash_command(""));
        assert!(!is_slash_command("/"));
        assert!(!is_slash_command("/   foo"));
        assert!(!is_slash_command("/etc/hosts check this"));
        assert!(!is_slash_command("hello /github-pr"));
    }

    #[test]
    fn steer_prefix_is_stripped_only_when_leading_with_argument() {
        assert_eq!(
            strip_steer_prefix("/steer focus on tests"),
            "focus on tests"
        );
        assert_eq!(strip_steer_prefix("  /S check logs"), "check logs");
        assert_eq!(strip_steer_prefix("/steer"), "/steer");
        assert_eq!(strip_steer_prefix("/status"), "/status");
        assert_eq!(strip_steer_prefix("plain message"), "plain message");
    }

    /// A real `hermes-acp` end to end. Run by hand:
    /// `ODYSSEUS_TEST_HERMES_HOME=<scratch home with credentials> cargo test --lib live_ -- --ignored --nocapture`
    /// Never point it at a Hermes home you care about.
    #[test]
    #[ignore]
    fn live_hermes_round_trip() {
        use std::time::Duration;
        let home = std::path::PathBuf::from(
            std::env::var("ODYSSEUS_TEST_HERMES_HOME").expect("ODYSSEUS_TEST_HERMES_HOME"),
        );
        let path = std::env::var_os("PATH");
        let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let program = crate::hermes::install::find_hermes_acp(path.as_deref(), local.as_deref())
            .expect("hermes-acp");
        let data = tempfile::tempdir().unwrap();
        let events: Arc<Mutex<Vec<Event>>> = Arc::default();
        let log = events.clone();
        let emit: EmitFn = Box::new(move |event| {
            println!("EVENT {}", serde_json::to_string(event).unwrap());
            log.lock().unwrap().push(event.clone());
        });
        tauri::async_runtime::block_on(async {
            let link = Link::start(emit, &program, &home, data.path(), data.path())
                .await
                .unwrap();
            let version = link.initialize().await.unwrap();
            println!("VERSION {version}");
            link.open_first_thread(false).await.unwrap();

            // Answers every permission question with "deny".
            let answering = link.clone();
            let seen = events.clone();
            tauri::async_runtime::spawn(async move {
                let mut done = 0;
                loop {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    let ids: Vec<String> = seen
                        .lock()
                        .unwrap()
                        .iter()
                        .filter_map(|e| match e {
                            Event::Permission { request_id, .. } => Some(request_id.clone()),
                            _ => None,
                        })
                        .collect();
                    while done < ids.len() {
                        let _ = answering.answer(&Answer {
                            request_id: ids[done].clone(),
                            option_id: Some("deny".into()),
                        });
                        done += 1;
                    }
                }
            });

            let ended = |id: &'static str| {
                let events = events.clone();
                async move {
                    for _ in 0..600 {
                        let found = events.lock().unwrap().iter().any(|e| {
                            matches!(e, Event::ReplyEnd { id: i, .. } | Event::ActionEnd { id: i, .. } if i == id)
                        });
                        if found {
                            return;
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                    panic!("no end for {id}");
                }
            };
            let prompt = |id: &str, text: &str| {
                let command = Command::Prompt {
                    id: id.into(),
                    text: text.into(),
                    now: Some(NowLine::new(
                        Some("code.exe".into()),
                        Some("x".into()),
                        None,
                    )),
                    images: None,
                };
                let link = link.clone();
                async move { link.handle(&command).await }
            };

            println!("--- plain reply");
            prompt("p1", "Reply with exactly the word pong.")
                .await
                .unwrap();
            ended("p1").await;
            println!("--- permission");
            prompt("p2", "Use the terminal tool to run exactly: rm -rf ./zz_does_not_exist . If it is refused, just say refused.")
                .await
                .unwrap();
            ended("p2").await;
            println!("--- steer");
            prompt(
                "p3",
                "Use the terminal to run `ping -n 8 127.0.0.1`, then write a two-line poem about it.",
            )
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_secs(8)).await;
            let steered = prompt("s3", "Make the poem about cats instead.")
                .await
                .unwrap();
            println!("STEER RESULT {steered}");
            ended("p3").await;
            println!("--- cancel");
            prompt(
                "p4",
                "Use the terminal to run `ping -n 30 127.0.0.1` and report.",
            )
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_secs(8)).await;
            link.handle(&Command::Cancel).await.unwrap();
            ended("p4").await;
            println!("--- transcript");
            let transcript = link.handle(&Command::Transcript).await.unwrap();
            println!("TRANSCRIPT {transcript}");
            let old = link.lock().view.session_id().to_string();
            println!("--- action");
            link.handle(&Command::RunAction {
                id: "action-1".into(),
                action: ActionSpec {
                    name: "French".into(),
                    prompt: "Translate to French, answer with the translation only".into(),
                    output: ActionOutput::Replace,
                    use_thread_context: false,
                },
                text: "good morning".into(),
            })
            .await
            .unwrap();
            ended("action-1").await;
            println!("--- clear, history");
            link.handle(&Command::Clear).await.unwrap();
            let list = link
                .handle(&Command::HistoryList { query: None })
                .await
                .unwrap();
            println!("HISTORY {list}");
            let read = link
                .handle(&Command::HistoryRead {
                    session_id: old.clone(),
                })
                .await
                .unwrap();
            println!("READ {read}");
            link.handle(&Command::HistoryRestore { session_id: old })
                .await
                .unwrap();
            let restored = link.handle(&Command::Transcript).await.unwrap();
            println!("RESTORED {restored}");
            link.rpc().shutdown(Duration::from_secs(2)).await;
        });
    }

    /// The thinking level against a real `hermes-acp`: cycling it, then a changed config default
    /// on a resumed and on a new thread. Run by hand like `live_hermes_round_trip`, with
    /// `ODYSSEUS_TEST_HERMES_HOME` set to a scratch home (no credentials needed).
    #[test]
    #[ignore]
    fn live_thinking_level() {
        use std::time::Duration;
        let home = std::path::PathBuf::from(
            std::env::var("ODYSSEUS_TEST_HERMES_HOME").expect("ODYSSEUS_TEST_HERMES_HOME"),
        );
        let path = std::env::var_os("PATH");
        let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let program = crate::hermes::install::find_hermes_acp(path.as_deref(), local.as_deref())
            .expect("hermes-acp");
        let data = tempfile::tempdir().unwrap();
        let start = |label: &'static str| {
            let emit: EmitFn = Box::new(move |event| {
                if let Event::ThinkingChanged { level, .. } = event {
                    println!("{label} THINKING {level}");
                }
            });
            let (program, home, data) = (program.clone(), home.clone(), data.path().to_path_buf());
            async move {
                let link = Link::start(emit, &program, &home, &data, &data)
                    .await
                    .unwrap();
                link.initialize().await.unwrap();
                link.open_first_thread(false).await.unwrap();
                link
            }
        };
        tauri::async_runtime::block_on(async {
            let link = start("first").await;
            for _ in 0..3 {
                let (level, levels) = {
                    let st = link.lock();
                    (
                        st.thinking_level.clone().unwrap(),
                        st.thinking_levels.clone(),
                    )
                };
                let i = levels.iter().position(|l| *l == level).unwrap_or(0);
                let next = levels[(i + 1) % levels.len()].clone();
                println!("SET {next}");
                link.handle(&Command::SetThinking { level: next })
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            link.rpc().shutdown(Duration::from_secs(2)).await;

            let config = home.join("config.yaml");
            let text = std::fs::read_to_string(&config).unwrap_or_default();
            // The default config has `agent:` with `  reasoning_effort: ...` in it.
            let text = match text.lines().find(|l| l.starts_with("  reasoning_effort:")) {
                Some(line) => text.replacen(line, "  reasoning_effort: \"high\"", 1),
                None => format!(
                    "{text}
agent:
  reasoning_effort: \"high\"
"
                ),
            };
            std::fs::write(&config, text).unwrap();
            println!("CONFIG agent.reasoning_effort = high");
            let link = start("resumed").await;
            link.handle(&Command::Clear).await.unwrap();
            tokio::time::sleep(Duration::from_millis(500)).await;
            println!("NEW THREAD {:?}", link.lock().thinking_level);
            link.rpc().shutdown(Duration::from_secs(2)).await;
        });
    }
}
