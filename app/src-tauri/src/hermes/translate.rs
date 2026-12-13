//! Pure translation from ACP `session/update` params to protocol `Event`s and `TranscriptItem`s.
//! No process, no I/O: `SessionView` is the state machine for one Hermes session and is tested
//! with the JSON shapes Hermes sends.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::mood::MoodFilter;
use super::protocol::{ErrorKind, Event, OptionKind, PermissionOption, TranscriptItem};
use crate::capture::NowLine;

/// Tool calls with this id prefix belong to permission cards, not to the tool list.
pub const PERM_CHECK_PREFIX: &str = "perm-check-";
/// Every id prefix Hermes gives a prompt's tool call (a command check, an edit approval, a
/// clarifying question, a model confirmation). Their status updates are not tools.
const PROMPT_PREFIXES: [&str; 4] = [
    PERM_CHECK_PREFIX,
    "edit-approval-",
    "clarify-",
    "model-confirm-",
];

/// Whether a tool call id belongs to a prompt card rather than to a tool.
fn is_prompt_call(call_id: &str) -> bool {
    PROMPT_PREFIXES
        .iter()
        .any(|prefix| call_id.starts_with(prefix))
}
const STEER_OPEN: &str = "[OUT-OF-BAND USER MESSAGE";
const STEER_CLOSE: &str = "[/OUT-OF-BAND USER MESSAGE]";
const NOW_OPEN: &str = "\n\n[Now: ";
/// The longest tool output kept for the transcript's detail view.
const DETAIL_CAP: usize = 8000;

/// Where the events of a session's live text go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sink {
    /// A prompt reply with this id: text_delta, thinking_delta, tool events.
    Reply(String),
    /// An action run in the thread: its text is action_delta.
    Action(String),
    /// Nothing running (a replay, a load): only the transcript changes.
    Quiet,
}

/// The pieces of a `session/update` params object.
pub fn parse_update(params: &Value) -> Option<(&str, &Value)> {
    let session = params.get("sessionId")?.as_str()?;
    let update = params.get("update")?;
    update.get("sessionUpdate")?.as_str()?;
    Some((session, update))
}

fn cap(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

/// The text of a tool call's `content` (an array of `{type:"content", content:{type:"text"}}`,
/// or one such object), joined with newlines.
pub fn content_text(content: &Value) -> String {
    fn one(item: &Value) -> Option<String> {
        let inner = item.get("content").unwrap_or(item);
        inner.get("text")?.as_str().map(str::to_string)
    }
    match content {
        Value::Array(items) => items.iter().filter_map(one).collect::<Vec<_>>().join("\n"),
        Value::Object(_) => one(content).unwrap_or_default(),
        _ => String::new(),
    }
}

/// A steer Hermes replays as a user message comes wrapped in out-of-band markers: the text
/// inside and whether it was wrapped.
pub fn unwrap_steer(text: &str) -> (String, bool) {
    let trimmed = text.trim();
    if !trimmed.starts_with(STEER_OPEN) {
        return (text.to_string(), false);
    }
    let Some(head_end) = trimmed.find('\n') else {
        return (text.to_string(), false);
    };
    let body = &trimmed[head_end + 1..];
    let body = match body.rfind(STEER_CLOSE) {
        Some(end) => &body[..end],
        None => body,
    };
    (body.trim().to_string(), true)
}

/// Drops the "now" line this shell appends to a prompt (`\n\n[Now: …]`) from a replayed message.
pub fn strip_now(text: &str) -> String {
    match text.rfind(NOW_OPEN) {
        Some(at) if text.trim_end().ends_with(']') => text[..at].to_string(),
        _ => text.to_string(),
    }
}

/// The "now" line that goes at the end of a message (the app, window, selection and clipboard
/// note), or nothing when there is none. `strip_now` takes it off again when a thread is replayed.
pub fn now_text(now: &NowLine) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(app) = &now.app {
        parts.push(format!("app: {app}"));
    }
    if let Some(title) = &now.window_title {
        parts.push(format!("window: {title}"));
    }
    if let Some(selection) = &now.selection {
        parts.push(format!("selection: {selection}"));
    }
    if let Some(clipboard) = &now.clipboard {
        parts.push(format!("clipboard: {clipboard}"));
    }
    if parts.is_empty() {
        return None;
    }
    Some(format!("{NOW_OPEN}{}]", parts.join("; ")))
}

/// "Preview: …" of a completed memory tool call ("✅ Memory …").
pub fn memory_preview(text: &str) -> Option<String> {
    if !text.trim_start().starts_with("✅ Memory") {
        return None;
    }
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Preview:"))
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
}

/// `(level, choices)` from ACP config options: the "reasoning_effort" select.
pub fn thinking_from_options(options: &Value) -> Option<(String, Vec<String>)> {
    let option = options
        .as_array()?
        .iter()
        .find(|o| o.get("id").and_then(Value::as_str) == Some("reasoning_effort"))?;
    let level = option.get("currentValue")?.as_str()?.to_string();
    let mut levels = Vec::new();
    fn collect(list: &Value, out: &mut Vec<String>) {
        for entry in list.as_array().into_iter().flatten() {
            if let Some(value) = entry.get("value").and_then(Value::as_str) {
                out.push(value.to_string());
            } else if let Some(group) = entry.get("options") {
                collect(group, out);
            }
        }
    }
    collect(option.get("options").unwrap_or(&Value::Null), &mut levels);
    if levels.is_empty() {
        levels.push(level.clone());
    }
    Some((level, levels))
}

/// The model the thread uses, from ACP config options: the "model" select's current value
/// (an id like `provider:model`); none when Hermes offers no such option or it is empty.
pub fn model_from_options(options: &Value) -> Option<String> {
    options
        .as_array()?
        .iter()
        .find(|o| o.get("id").and_then(Value::as_str) == Some("model"))?
        .get("currentValue")?
        .as_str()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_string)
}

/// The value of the "model" config option that stands for `provider`'s `model`: the id
/// `provider:model` when Hermes lists it, else a value ending in `:model` from that provider.
pub fn model_option_value(options: &Value, provider: &str, model: &str) -> Option<String> {
    let option = options
        .as_array()?
        .iter()
        .find(|o| o.get("id").and_then(Value::as_str) == Some("model"))?;
    fn collect(list: &Value, out: &mut Vec<String>) {
        for entry in list.as_array().into_iter().flatten() {
            if let Some(value) = entry.get("value").and_then(Value::as_str) {
                out.push(value.to_string());
            } else if let Some(group) = entry.get("options") {
                collect(group, out);
            }
        }
    }
    let mut values = Vec::new();
    collect(option.get("options").unwrap_or(&Value::Null), &mut values);
    let exact = format!("{provider}:{model}");
    if values.contains(&exact) {
        return Some(exact);
    }
    let suffix = format!(":{model}");
    values
        .into_iter()
        .find(|v| v.starts_with(&format!("{provider}:")) && v.ends_with(&suffix))
}

/// The model event for a config-option list; the model is empty when Hermes names none.
pub fn model_event(options: &Value) -> Event {
    Event::ModelChanged {
        model: model_from_options(options).unwrap_or_default(),
    }
}

/// The thinking event for a config-option list, if Hermes offers a reasoning effort.
pub fn thinking_event(options: &Value) -> Option<Event> {
    thinking_from_options(options).map(|(level, levels)| Event::ThinkingChanged { level, levels })
}

/// `usage_update` `{size, used}` as a context event.
pub fn context_event(update: &Value) -> Option<Event> {
    let window = update.get("size")?.as_u64()?;
    let used = update.get("used")?.as_u64()?;
    let percent = if window == 0 {
        0.0
    } else {
        (used as f64 / window as f64 * 100.0).min(100.0)
    };
    Some(Event::Context {
        tokens: used,
        context_window: window,
        percent,
    })
}

/// Which kind of failure a failed turn was: from what Hermes streamed and the JSON-RPC message.
pub fn classify_error(streamed: &str, message: &str) -> ErrorKind {
    let text = format!("{streamed} {message}").to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&[
        "api key",
        "api_key",
        "credential",
        "401",
        "unauthorized",
        "unauthorised",
        "authentication",
        "no provider",
        "not logged in",
        "invalid key",
    ]) {
        ErrorKind::Auth
    } else if has(&[
        "connection",
        "network",
        "timed out",
        "timeout",
        "dns",
        "unreachable",
        "offline",
        "econn",
    ]) {
        ErrorKind::Network
    } else {
        ErrorKind::Model
    }
}

/// The `permission` Event for a `session/request_permission` request. `id` is the reply or
/// action the request belongs to, if known.
pub fn permission_event(params: &Value, request_id: String, id: Option<String>) -> Event {
    let call = params.get("toolCall").unwrap_or(&Value::Null);
    let title = call
        .get("title")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .unwrap_or("Hermes asks to run something")
        .to_string();
    let raw = call.get("rawInput").unwrap_or(&Value::Null);
    let detail = ["command", "description"]
        .iter()
        .find_map(|key| raw.get(key).and_then(Value::as_str))
        .filter(|d| !d.is_empty())
        .map(str::to_string);
    let options = params
        .get("options")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|o| {
                    let option_id = o.get("optionId")?.as_str()?.to_string();
                    let label = o
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&option_id)
                        .to_string();
                    let kind_text = o.get("kind").and_then(Value::as_str).unwrap_or(&option_id);
                    let kind = if kind_text.starts_with("allow") {
                        OptionKind::Allow
                    } else {
                        OptionKind::Deny
                    };
                    Some(PermissionOption {
                        id: option_id,
                        label,
                        kind,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Event::Permission {
        request_id,
        id,
        title,
        detail,
        options,
    }
}

/// The answer to `session/request_permission`: the option picked, or cancelled.
pub fn permission_outcome(option_id: Option<&str>) -> Value {
    match option_id {
        Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
        None => json!({ "outcome": { "outcome": "cancelled" } }),
    }
}

/// What a computer-use step does, from the arguments Hermes sends when its title has no
/// preview: the action and what it acts on ("capture screen", "type Hello").
fn computer_step(raw: &Value) -> Option<String> {
    let action = raw.get("action").and_then(Value::as_str)?;
    let target = ["text", "keys", "app", "element", "url"]
        .iter()
        .find_map(|key| match raw.get(*key) {
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Some(Value::Number(n)) => Some(format!("#{n}")),
            Some(Value::Array(a)) if !a.is_empty() => Some(
                a.iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
                    .collect::<Vec<_>>()
                    .join("+"),
            ),
            _ => None,
        });
    Some(match target {
        Some(target) => format!("{action} {}", cap(&target, 60)),
        None => action.to_string(),
    })
}

/// Name and summary of a tool call title like "terminal: echo hi".
fn split_title(title: &str) -> (String, String) {
    match title.split_once(':') {
        Some((name, rest)) if !name.trim().is_empty() => {
            (name.trim().to_string(), rest.trim().to_string())
        }
        _ => (title.trim().to_string(), String::new()),
    }
}

/// One Hermes session as the shell sees it: its transcript, and the state needed to turn the
/// live updates of a running turn into events.
pub struct SessionView {
    session_id: String,
    pub items: Vec<TranscriptItem>,
    pub title: Option<String>,
    /// Everything the agent said since the turn began.
    turn_text: String,
    /// A tool call came after the last text: the next text starts a new paragraph.
    after_tool: bool,
    last_msg: Option<String>,
    last_user_msg: Option<String>,
    tools: HashMap<String, usize>,
    next: u64,
    /// Steer prompts in flight: Hermes may stream an acknowledgement, which is not the reply.
    pub steer_acks: u32,
    ack_text: String,
    /// Takes the mood tag off the start of each message (`mood`).
    filter: MoodFilter,
    /// The message the filter is in.
    filter_msg: Option<String>,
    /// The last mood tag of the turn.
    mood: Option<String>,
}

impl SessionView {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            items: Vec::new(),
            title: None,
            turn_text: String::new(),
            after_tool: false,
            last_msg: None,
            last_user_msg: None,
            tools: HashMap::new(),
            next: 0,
            steer_acks: 0,
            ack_text: String::new(),
            filter: MoodFilter::new(),
            filter_msg: None,
            mood: None,
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    fn id(&mut self) -> String {
        self.next += 1;
        format!("t{}", self.next)
    }

    /// A new prompt starts: the reply text begins empty.
    pub fn begin_turn(&mut self) {
        self.turn_text.clear();
        self.after_tool = false;
        self.filter = MoodFilter::new();
        self.filter_msg = None;
        self.mood = None;
    }

    /// The turn ends: text the mood filter still held goes into the reply, and the turn's mood
    /// (its last tag) comes out.
    pub fn finish_turn(&mut self) -> Option<String> {
        let left = self.filter.finish();
        if !left.is_empty() {
            let message_id = self.filter_msg.clone();
            self.push_assistant(&left, message_id.as_deref(), 0);
            self.turn_text.push_str(&left);
        }
        self.mood.take()
    }

    /// Everything the agent said in this turn, without trailing blank lines.
    pub fn turn_text(&self) -> &str {
        self.turn_text.trim_end()
    }

    /// The acknowledgement text Hermes streamed for steers, once.
    pub fn take_ack(&mut self) -> String {
        std::mem::take(&mut self.ack_text).trim().to_string()
    }

    pub fn push_user(&mut self, text: &str, images: u32, steered: bool, at: u64) {
        let id = self.id();
        self.last_user_msg = None;
        self.items.push(TranscriptItem::User {
            id,
            text: text.to_string(),
            images,
            steered,
            at,
        });
    }

    pub fn push_error(&mut self, kind: ErrorKind, message: &str, at: u64) {
        let id = self.id();
        self.items.push(TranscriptItem::Error {
            id,
            error_kind: kind,
            message: message.to_string(),
            at,
        });
    }

    pub fn push_notice(&mut self, text: &str, at: u64) {
        let id = self.id();
        self.items.push(TranscriptItem::Notice {
            id,
            text: text.to_string(),
            at,
        });
    }

    /// The turn was cancelled: its last answer row says so.
    pub fn mark_aborted(&mut self) {
        if let Some(TranscriptItem::Assistant { aborted, .. }) = self.items.last_mut() {
            *aborted = true;
        }
    }

    fn push_assistant(&mut self, text: &str, message_id: Option<&str>, at: u64) {
        let same = message_id.is_none() || self.last_msg.as_deref() == message_id;
        if same {
            if let Some(TranscriptItem::Assistant { text: row, .. }) = self.items.last_mut() {
                row.push_str(text);
                return;
            }
        }
        let id = self.id();
        self.last_msg = message_id.map(str::to_string);
        self.items.push(TranscriptItem::Assistant {
            id,
            text: text.trim_start().to_string(),
            aborted: false,
            at,
        });
    }

    fn push_user_chunk(&mut self, content: &Value, message_id: Option<&str>, at: u64) {
        let same = message_id.is_some() && self.last_user_msg.as_deref() == message_id;
        if content.get("type").and_then(Value::as_str) == Some("image") {
            if let Some(TranscriptItem::User { images, .. }) = self.items.last_mut() {
                *images += 1;
                return;
            }
            self.push_user("", 1, false, at);
            return;
        }
        let Some(raw) = content.get("text").and_then(Value::as_str) else {
            return;
        };
        let (text, steered) = unwrap_steer(raw);
        let text = strip_now(&text);
        if same {
            if let Some(TranscriptItem::User { text: row, .. }) = self.items.last_mut() {
                row.push_str(&text);
                return;
            }
        }
        self.push_user(&text, 0, steered, at);
        self.last_user_msg = message_id.map(str::to_string);
    }

    /// Applies one update. Returns the events it caused: those tied to a reply only for a
    /// `Reply` or `Action` sink; context, title and thinking changes always.
    pub fn apply(&mut self, update: &Value, sink: &Sink, now: u64) -> Vec<Event> {
        let mut events = Vec::new();
        match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("agent_message_chunk") => self.on_text(update, sink, now, &mut events),
            Some("agent_thought_chunk") => {
                if let (Sink::Reply(id), Some(delta)) = (sink, text_of(update)) {
                    events.push(Event::ThinkingDelta {
                        id: id.clone(),
                        delta,
                    });
                }
            }
            Some("user_message_chunk") => {
                if *sink == Sink::Quiet {
                    if let Some(content) = update.get("content") {
                        let message_id = update.get("messageId").and_then(Value::as_str);
                        self.push_user_chunk(content, message_id, now);
                    }
                }
            }
            Some("tool_call") => self.on_tool_call(update, sink, now, &mut events),
            Some("tool_call_update") => self.on_tool_update(update, sink, now, &mut events),
            Some("usage_update") => events.extend(context_event(update)),
            Some("session_info_update") => {
                if let Some(title) = update.get("title").and_then(Value::as_str) {
                    self.title = Some(title.to_string());
                    events.push(Event::Title {
                        session_id: self.session_id.clone(),
                        title: title.to_string(),
                    });
                }
            }
            Some("config_option_update") => {
                if let Some(options) = update.get("configOptions") {
                    events.extend(thinking_event(options));
                    events.push(model_event(options));
                }
            }
            // available_commands_update, current_mode_update, plan: nothing to show.
            _ => {}
        }
        events
    }

    fn on_text(&mut self, update: &Value, sink: &Sink, now: u64, events: &mut Vec<Event>) {
        let Some(raw) = text_of(update) else { return };
        let message_id = update.get("messageId").and_then(Value::as_str);
        // Hermes streams "⏩ Steer queued …" as a chunk with no messageId while a steer is sent.
        if self.steer_acks > 0 && message_id.is_none() {
            self.ack_text.push_str(&raw);
            return;
        }
        // Each message may begin with a mood tag: it comes off before anything shows.
        // A replayed thread sends each message whole and with no messageId: one that follows a
        // user or tool row is a new message too.
        let new_message = match message_id {
            Some(_) => self.filter_msg.as_deref() != message_id,
            None => !matches!(
                self.items.last(),
                None | Some(TranscriptItem::Assistant { .. })
            ),
        };
        if new_message {
            let left = self.filter.finish();
            if !left.is_empty() {
                let previous = self.filter_msg.clone();
                self.show_text(left, previous.as_deref(), sink, now, events);
            }
            self.filter.restart();
            self.filter_msg = message_id.map(str::to_string);
        }
        let text = self.filter.feed(&raw);
        if let Some(mood) = self.filter.take_mood() {
            self.mood = Some(mood);
        }
        if text.is_empty() {
            return;
        }
        self.show_text(text, message_id, sink, now, events);
    }

    fn show_text(
        &mut self,
        text: String,
        message_id: Option<&str>,
        sink: &Sink,
        now: u64,
        events: &mut Vec<Event>,
    ) {
        self.push_assistant(&text, message_id, now);
        if *sink == Sink::Quiet {
            return;
        }
        // Hermes often begins a reply with blank lines: the first text starts clean.
        let text = if self.turn_text.is_empty() {
            text.trim_start().to_string()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        let paragraph = self.after_tool
            && !self.turn_text.is_empty()
            && !self.turn_text.ends_with('\n')
            && !text.starts_with('\n');
        self.after_tool = false;
        let delta = if paragraph {
            format!("\n\n{text}")
        } else {
            text
        };
        self.turn_text.push_str(&delta);
        match sink {
            Sink::Reply(id) => events.push(Event::TextDelta {
                id: id.clone(),
                delta,
            }),
            Sink::Action(id) => events.push(Event::ActionDelta {
                id: id.clone(),
                delta,
            }),
            Sink::Quiet => {}
        }
    }

    fn on_tool_call(&mut self, update: &Value, sink: &Sink, now: u64, events: &mut Vec<Event>) {
        let Some(call_id) = update.get("toolCallId").and_then(Value::as_str) else {
            return;
        };
        if is_prompt_call(call_id) || self.tools.contains_key(call_id) {
            if self.tools.contains_key(call_id) {
                self.on_tool_update(update, sink, now, events);
            }
            return;
        }
        let title = update
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("tool");
        let (name, summary) = split_title(title);
        let summary = match (summary.is_empty(), name.as_str()) {
            (true, "computer_use") => update
                .get("rawInput")
                .and_then(computer_step)
                .unwrap_or_else(|| title.to_string()),
            (true, _) => title.to_string(),
            (false, _) => summary,
        };
        let detail = update.get("content").map(content_text).unwrap_or_default();
        let id = self.id();
        self.tools.insert(call_id.to_string(), self.items.len());
        self.items.push(TranscriptItem::Tool {
            id,
            name: name.clone(),
            summary: summary.clone(),
            ok: None,
            detail: (!detail.is_empty()).then(|| cap(&detail, DETAIL_CAP)),
            at: now,
        });
        self.after_tool = true;
        if let Sink::Reply(reply) = sink {
            events.push(Event::ToolStart {
                id: reply.clone(),
                tool_call_id: call_id.to_string(),
                name,
                summary,
            });
        }
        // A call that already carries its end status.
        if matches!(
            update.get("status").and_then(Value::as_str),
            Some("completed" | "failed")
        ) {
            self.on_tool_update(update, sink, now, events);
        }
    }

    fn on_tool_update(&mut self, update: &Value, sink: &Sink, now: u64, events: &mut Vec<Event>) {
        let Some(call_id) = update.get("toolCallId").and_then(Value::as_str) else {
            return;
        };
        if is_prompt_call(call_id) {
            return;
        }
        let Some(&index) = self.tools.get(call_id) else {
            // An update for a call never announced: show it as a tool row of its own.
            let title = update
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("tool");
            let mut start = update.clone();
            start["sessionUpdate"] = json!("tool_call");
            start["title"] = json!(title);
            self.on_tool_call(&start, sink, now, events);
            return;
        };
        let status = update.get("status").and_then(Value::as_str);
        let text = update.get("content").map(content_text).unwrap_or_default();
        let finished = matches!(status, Some("completed" | "failed"));
        let ok = status == Some("completed");
        let mut newly_done = false;
        let mut computer = false;
        if let Some(TranscriptItem::Tool {
            name,
            ok: row_ok,
            detail,
            ..
        }) = self.items.get_mut(index)
        {
            computer = name == "computer_use";
            if !text.is_empty() {
                *detail = Some(cap(&text, DETAIL_CAP));
            }
            if finished && row_ok.is_none() {
                *row_ok = Some(ok);
                newly_done = true;
            }
        }
        if !newly_done {
            return;
        }
        if let Some(preview) = memory_preview(&text) {
            let note = format!("Remembered: {preview}");
            self.push_notice(&note, now);
            if *sink != Sink::Quiet {
                events.push(Event::Notice {
                    text: note,
                    at: now,
                });
            }
        }
        if let Sink::Reply(reply) = sink {
            events.push(Event::ToolEnd {
                id: reply.clone(),
                tool_call_id: call_id.to_string(),
                ok,
                summary: String::new(),
                image: None,
                image_path: if ok && computer {
                    super::shot::screenshot_path(&text)
                } else {
                    None
                },
            });
            events.push(Event::Thinking { id: reply.clone() });
        }
    }
}

fn text_of(update: &Value) -> Option<String> {
    let content = update.get("content")?;
    if content
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("text")
        != "text"
    {
        return None;
    }
    content
        .get("text")
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &str, text: &str, message_id: &str) -> Value {
        json!({ "sessionUpdate": kind, "content": { "type": "text", "text": text }, "messageId": message_id })
    }

    fn reply() -> Sink {
        Sink::Reply("p1".into())
    }

    #[test]
    fn the_model_option_value_is_found_by_provider_and_model() {
        let options = json!([
            { "id": "reasoning_effort", "options": [{ "value": "low" }] },
            { "id": "model", "currentValue": "a:m1", "options": [
                { "value": "a:m1", "name": "m1" },
                { "group": "b", "options": [{ "value": "b:org/m2", "name": "m2" }] }
            ]}
        ]);
        assert_eq!(
            model_option_value(&options, "a", "m1").as_deref(),
            Some("a:m1")
        );
        assert_eq!(
            model_option_value(&options, "b", "org/m2").as_deref(),
            Some("b:org/m2")
        );
        assert_eq!(model_option_value(&options, "b", "m1"), None);
        assert_eq!(model_option_value(&json!([]), "a", "m1"), None);
    }

    #[test]
    fn parses_update_params() {
        let params = json!({ "sessionId": "s1", "update": { "sessionUpdate": "plan" } });
        let (session, update) = parse_update(&params).unwrap();
        assert_eq!(session, "s1");
        assert_eq!(update["sessionUpdate"], "plan");
        assert!(parse_update(&json!({ "sessionId": "s1" })).is_none());
    }

    fn deltas(events: &[Event]) -> String {
        events
            .iter()
            .map(|e| match e {
                Event::TextDelta { delta, .. } => delta.as_str(),
                _ => "",
            })
            .collect()
    }

    #[test]
    fn the_mood_tag_never_streams_and_ends_the_turn() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        let mut shown = String::new();
        for piece in [
            "
[mo",
            "od:pro",
            "ud]",
            " Done",
            " - all green.",
        ] {
            shown += &deltas(&view.apply(&chunk("agent_message_chunk", piece, "m1"), &reply(), 1));
            assert!(!shown.contains('['), "tag showed: {shown:?}");
        }
        assert_eq!(shown, "Done - all green.");
        assert_eq!(view.finish_turn().as_deref(), Some("proud"));
        assert_eq!(view.turn_text(), "Done - all green.");
        assert!(
            matches!(&view.items[..], [TranscriptItem::Assistant { text, .. }] if text == "Done - all green.")
        );
    }

    #[test]
    fn each_message_may_carry_a_tag_and_the_last_one_wins() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        view.apply(
            &chunk("agent_message_chunk", "[mood:thinking] Looking.", "m1"),
            &reply(),
            1,
        );
        let events = view.apply(
            &chunk("agent_message_chunk", "[mood:happy]Found it.", "m2"),
            &reply(),
            2,
        );
        assert_eq!(deltas(&events), "Found it.");
        assert_eq!(view.finish_turn().as_deref(), Some("happy"));
        assert_eq!(view.turn_text(), "Looking.Found it.");
    }

    #[test]
    fn an_unfinished_tag_like_text_is_kept_at_the_end() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        assert_eq!(
            deltas(&view.apply(&chunk("agent_message_chunk", "[mood", "m1"), &reply(), 1)),
            ""
        );
        assert_eq!(view.finish_turn(), None);
        assert_eq!(view.turn_text(), "[mood");
    }

    #[test]
    fn history_rows_load_without_tags() {
        let mut view = SessionView::new("s1");
        view.apply(
            &chunk("agent_message_chunk", "[mood:wink] See you.", "m1"),
            &Sink::Quiet,
            1,
        );
        view.apply(
            &chunk("agent_message_chunk", "[mood:sad]Bye.", "m2"),
            &Sink::Quiet,
            2,
        );
        let texts: Vec<&str> = view
            .items
            .iter()
            .filter_map(|i| match i {
                TranscriptItem::Assistant { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["See you.", "Bye."]);
    }

    #[test]
    fn text_streams_and_builds_one_assistant_row() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        let a = view.apply(&chunk("agent_message_chunk", "Hel", "m1"), &reply(), 1);
        let b = view.apply(&chunk("agent_message_chunk", "lo", "m1"), &reply(), 2);
        assert_eq!(
            a,
            vec![Event::TextDelta {
                id: "p1".into(),
                delta: "Hel".into()
            }]
        );
        assert_eq!(
            b,
            vec![Event::TextDelta {
                id: "p1".into(),
                delta: "lo".into()
            }]
        );
        assert_eq!(view.turn_text(), "Hello");
        assert_eq!(view.items.len(), 1);
        let TranscriptItem::Assistant { text, .. } = &view.items[0] else {
            panic!()
        };
        assert_eq!(text, "Hello");
    }

    #[test]
    fn a_replayed_thread_hides_every_reply_s_mood_tag() {
        // Hermes replays each message whole and without a messageId.
        let bare = |kind: &str, text: &str| json!({ "sessionUpdate": kind, "content": { "type": "text", "text": text } });
        let mut view = SessionView::new("s1");
        for (kind, text) in [
            ("user_message_chunk", "hi"),
            ("agent_message_chunk", "[mood:happy] Hello!"),
            ("user_message_chunk", "and now?"),
            ("agent_message_chunk", "[mood:neutral] Still here."),
        ] {
            view.apply(&bare(kind, text), &Sink::Quiet, 1);
        }
        let replies: Vec<&str> = view
            .items
            .iter()
            .filter_map(|i| match i {
                TranscriptItem::Assistant { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(replies, ["Hello!", "Still here."]);
    }

    #[test]
    fn a_new_message_id_starts_a_new_row() {
        let mut view = SessionView::new("s1");
        view.apply(&chunk("agent_message_chunk", "one", "m1"), &Sink::Quiet, 1);
        view.apply(&chunk("agent_message_chunk", "two", "m2"), &Sink::Quiet, 2);
        assert_eq!(view.items.len(), 2);
    }

    #[test]
    fn text_after_a_tool_starts_a_paragraph() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        view.apply(&chunk("agent_message_chunk", "Running.", "m1"), &reply(), 1);
        view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "terminal: echo hi", "kind": "execute" }),
            &reply(),
            2,
        );
        let events = view.apply(&chunk("agent_message_chunk", "Done.", "m2"), &reply(), 3);
        assert_eq!(
            events,
            vec![Event::TextDelta {
                id: "p1".into(),
                delta: "\n\nDone.".into()
            }]
        );
        assert_eq!(view.turn_text(), "Running.\n\nDone.");
    }

    #[test]
    fn a_reply_starts_without_blank_lines() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        let blank = view.apply(&chunk("agent_message_chunk", "\n\n", "m1"), &reply(), 1);
        assert!(blank.is_empty());
        let first = view.apply(&chunk("agent_message_chunk", "\n\nHi", "m1"), &reply(), 2);
        assert_eq!(
            first,
            vec![Event::TextDelta {
                id: "p1".into(),
                delta: "Hi".into()
            }]
        );
        assert_eq!(view.turn_text(), "Hi");
    }

    #[test]
    fn thoughts_are_thinking_deltas_only() {
        let mut view = SessionView::new("s1");
        let events = view.apply(&chunk("agent_thought_chunk", "hmm", "m1"), &reply(), 1);
        assert_eq!(
            events,
            vec![Event::ThinkingDelta {
                id: "p1".into(),
                delta: "hmm".into()
            }]
        );
        assert!(view.items.is_empty());
    }

    #[test]
    fn tool_calls_start_and_end() {
        let mut view = SessionView::new("s1");
        let start = view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "terminal: echo hi",
                     "kind": "execute", "content": [{ "type": "content", "content": { "type": "text", "text": "$ echo hi" } }] }),
            &reply(),
            1,
        );
        assert_eq!(
            start,
            vec![Event::ToolStart {
                id: "p1".into(),
                tool_call_id: "t1".into(),
                name: "terminal".into(),
                summary: "echo hi".into()
            }]
        );
        let end = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                     "content": [{ "type": "content", "content": { "type": "text", "text": "hi" } }] }),
            &reply(),
            2,
        );
        assert_eq!(
            end,
            vec![
                Event::ToolEnd {
                    id: "p1".into(),
                    tool_call_id: "t1".into(),
                    ok: true,
                    summary: String::new(),
                    image: None,
                    image_path: None
                },
                Event::Thinking { id: "p1".into() }
            ]
        );
        let TranscriptItem::Tool {
            name,
            summary,
            ok,
            detail,
            ..
        } = &view.items[0]
        else {
            panic!()
        };
        assert_eq!((name.as_str(), summary.as_str()), ("terminal", "echo hi"));
        assert_eq!(*ok, Some(true));
        assert_eq!(detail.as_deref(), Some("hi"));
        // A second end changes nothing.
        let again = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" }),
            &reply(),
            3,
        );
        assert!(again.is_empty());
    }

    #[test]
    fn a_failed_tool_is_not_ok() {
        let mut view = SessionView::new("s1");
        view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "terminal: false" }),
            &reply(),
            1,
        );
        let end = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed" }),
            &reply(),
            2,
        );
        assert!(matches!(end[0], Event::ToolEnd { ok: false, .. }));
    }

    #[test]
    fn computer_use_steps_read_as_their_action() {
        assert_eq!(
            computer_step(&json!({ "action": "capture", "mode": "vision", "app": "screen" }))
                .as_deref(),
            Some("capture screen")
        );
        assert_eq!(
            computer_step(&json!({ "action": "key", "keys": ["ctrl", "s"] })).as_deref(),
            Some("key ctrl+s")
        );
        assert_eq!(
            computer_step(&json!({ "action": "click", "element": 7 })).as_deref(),
            Some("click #7")
        );
        assert_eq!(computer_step(&json!({ "mode": "x" })), None);
        // Real Hermes output: the title has no preview, the arguments carry the action.
        let mut view = SessionView::new("s");
        let sink = Sink::Reply("p1".into());
        let events = view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "computer_use", "kind": "other",
                     "rawInput": { "action": "capture", "mode": "vision", "app": "screen" } }),
            &sink,
            1,
        );
        assert!(matches!(&events[0], Event::ToolStart { name, summary, .. }
            if name == "computer_use" && summary == "capture screen"));
        let text = r"computer_use result
- **mode:** vision
0 interactable element(s):
  (shareable screenshot saved to C:\Users\a\AppData\Roaming\odysseus\hermes\cache\images\computer_use_22bb.png)
  (full-screen capture has no interactable elements)";
        let events = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed",
                     "content": [{ "type": "content", "content": { "type": "text", "text": text } }] }),
            &sink,
            2,
        );
        assert!(
            matches!(&events[0], Event::ToolEnd { image_path: Some(path), .. }
            if path == r"C:\Users\a\AppData\Roaming\odysseus\hermes\cache\images\computer_use_22bb.png")
        );
    }

    #[test]
    fn permission_check_calls_are_not_tools() {
        let mut view = SessionView::new("s1");
        let start = view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "perm-check-1", "title": "recursive delete: rm -rf x" }),
            &reply(),
            1,
        );
        let end = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "perm-check-1", "status": "completed" }),
            &reply(),
            2,
        );
        assert!(start.is_empty() && end.is_empty() && view.items.is_empty());
    }

    #[test]
    fn a_finished_prompt_of_any_kind_is_not_a_tool() {
        // Hermes ends an edit approval (and the other prompts) with a bare status update for an
        // id the transcript never saw; it once showed as a row named "tool".
        let mut view = SessionView::new("s1");
        for id in ["edit-approval-3", "clarify-p1", "model-confirm-ab12"] {
            let end = view.apply(
                &json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed" }),
                &reply(),
                1,
            );
            assert!(end.is_empty(), "{id}");
        }
        assert!(view.items.is_empty());
    }

    #[test]
    fn a_remembered_memory_is_a_notice() {
        let mut view = SessionView::new("s1");
        view.apply(
            &json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "memory: add" }),
            &reply(),
            1,
        );
        let end = view.apply(
            &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                     "content": [{ "type": "content", "content": { "type": "text", "text": "✅ Memory saved\nPreview: likes tea" } }] }),
            &reply(),
            2,
        );
        assert_eq!(
            end[0],
            Event::Notice {
                text: "Remembered: likes tea".into(),
                at: 2
            }
        );
        assert!(
            matches!(view.items.last(), Some(TranscriptItem::Notice { text, .. }) if text == "Remembered: likes tea")
        );
        assert_eq!(memory_preview("nothing"), None);
        assert_eq!(memory_preview("✅ Memory ok"), None);
    }

    #[test]
    fn replays_build_the_transcript_quietly() {
        let mut view = SessionView::new("s1");
        let wrapped =
            "[OUT-OF-BAND USER MESSAGE from the user]\nmake it cats\n[/OUT-OF-BAND USER MESSAGE]";
        let updates = [
            chunk(
                "user_message_chunk",
                "write a poem\n\n[Now: app: code.exe]",
                "u1",
            ),
            chunk("agent_message_chunk", "Roses", "a1"),
            chunk("user_message_chunk", wrapped, "u2"),
            chunk("agent_message_chunk", "Cats", "a2"),
        ];
        for u in &updates {
            assert!(view.apply(u, &Sink::Quiet, 1).is_empty());
        }
        let texts: Vec<_> = view
            .items
            .iter()
            .map(|i| match i {
                TranscriptItem::User { text, steered, .. } => format!("user:{text}:{steered}"),
                TranscriptItem::Assistant { text, .. } => format!("assistant:{text}"),
                _ => String::new(),
            })
            .collect();
        assert_eq!(
            texts,
            vec![
                "user:write a poem:false",
                "assistant:Roses",
                "user:make it cats:true",
                "assistant:Cats"
            ]
        );
    }

    #[test]
    fn usage_title_and_thinking_updates() {
        let mut view = SessionView::new("s1");
        let usage = view.apply(
            &json!({ "sessionUpdate": "usage_update", "size": 200000, "used": 50000 }),
            &Sink::Quiet,
            1,
        );
        assert_eq!(
            usage,
            vec![Event::Context {
                tokens: 50000,
                context_window: 200000,
                percent: 25.0
            }]
        );
        let title = view.apply(
            &json!({ "sessionUpdate": "session_info_update", "title": "Poems" }),
            &Sink::Quiet,
            1,
        );
        assert_eq!(
            title,
            vec![Event::Title {
                session_id: "s1".into(),
                title: "Poems".into()
            }]
        );
        assert_eq!(view.title.as_deref(), Some("Poems"));
        let options = json!([
            { "id": "model", "type": "select", "currentValue": "x", "options": [] },
            { "id": "reasoning_effort", "type": "select", "currentValue": "medium",
              "options": [{ "value": "default", "name": "Default" }, { "value": "medium", "name": "Medium" }] }
        ]);
        assert_eq!(
            thinking_from_options(&options),
            Some(("medium".into(), vec!["default".into(), "medium".into()]))
        );
        assert_eq!(thinking_from_options(&json!([{ "id": "model" }])), None);
        let with_model = json!([
            { "id": "model", "type": "select", "currentValue": "nous:kimi-k3", "options": [] }
        ]);
        assert_eq!(model_from_options(&with_model), Some("nous:kimi-k3".into()));
        assert_eq!(model_from_options(&options), Some("x".into()));
        assert_eq!(
            model_from_options(&json!([{ "id": "reasoning_effort" }])),
            None
        );
        assert_eq!(
            model_from_options(&json!([{ "id": "model", "currentValue": " " }])),
            None
        );
        let changed = view.apply(
            &json!({ "sessionUpdate": "config_option_update", "configOptions": options }),
            &Sink::Quiet,
            1,
        );
        assert!(matches!(changed[0], Event::ThinkingChanged { .. }));
        assert!(matches!(changed[1], Event::ModelChanged { .. }));
        assert!(view
            .apply(
                &json!({ "sessionUpdate": "available_commands_update" }),
                &Sink::Quiet,
                1
            )
            .is_empty());
    }

    #[test]
    fn action_text_is_action_delta() {
        let mut view = SessionView::new("s1");
        let events = view.apply(
            &chunk("agent_message_chunk", "x", "m"),
            &Sink::Action("a1".into()),
            1,
        );
        assert_eq!(
            events,
            vec![Event::ActionDelta {
                id: "a1".into(),
                delta: "x".into()
            }]
        );
    }

    #[test]
    fn a_steer_acknowledgement_is_held_back() {
        let mut view = SessionView::new("s1");
        view.begin_turn();
        view.steer_acks = 1;
        let ack = json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Steer queued" } });
        assert!(view.apply(&ack, &reply(), 1).is_empty());
        // The running reply's own text (it has a messageId) still goes through.
        let own = view.apply(&chunk("agent_message_chunk", "Roses", "m"), &reply(), 2);
        assert_eq!(own.len(), 1);
        view.steer_acks = 0;
        assert_eq!(view.take_ack(), "Steer queued");
        assert_eq!(view.turn_text(), "Roses");
        assert_eq!(view.items.len(), 1);
    }

    #[test]
    fn permission_events_map_options() {
        let params = json!({
            "sessionId": "s1",
            "toolCall": { "toolCallId": "perm-check-1", "title": "recursive delete: rm -rf x",
                          "rawInput": { "command": "rm -rf x", "description": "recursive delete" } },
            "options": [
                { "optionId": "allow_once", "name": "Allow once", "kind": "allow_once" },
                { "optionId": "allow_session", "name": "Allow for session", "kind": "allow_always" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" }
            ]
        });
        let Event::Permission {
            request_id,
            id,
            title,
            detail,
            options,
        } = permission_event(&params, "perm-1".into(), Some("p1".into()))
        else {
            panic!()
        };
        assert_eq!(request_id, "perm-1");
        assert_eq!(id.as_deref(), Some("p1"));
        assert_eq!(title, "recursive delete: rm -rf x");
        assert_eq!(detail.as_deref(), Some("rm -rf x"));
        let kinds: Vec<_> = options.iter().map(|o| o.kind).collect();
        assert_eq!(
            kinds,
            vec![OptionKind::Allow, OptionKind::Allow, OptionKind::Deny]
        );
        assert_eq!(
            permission_outcome(Some("allow_once")),
            json!({ "outcome": { "outcome": "selected", "optionId": "allow_once" } })
        );
        assert_eq!(
            permission_outcome(None),
            json!({ "outcome": { "outcome": "cancelled" } })
        );
    }

    #[test]
    fn errors_are_classified() {
        assert_eq!(classify_error("No API key found", ""), ErrorKind::Auth);
        assert_eq!(classify_error("", "HTTP 401"), ErrorKind::Auth);
        assert_eq!(classify_error("Connection error.", ""), ErrorKind::Network);
        assert_eq!(
            classify_error("rate limited", "admitted_turn_failed"),
            ErrorKind::Model
        );
    }

    #[test]
    fn steer_and_now_helpers() {
        assert_eq!(unwrap_steer("plain"), ("plain".into(), false));
        assert_eq!(strip_now("hi\n\n[Now: app: a]"), "hi");
        assert_eq!(strip_now("hi [Now: no]"), "hi [Now: no]");
        let now = NowLine::new(Some("code.exe".into()), Some("main.rs".into()), None);
        let line = now_text(&now).unwrap();
        assert_eq!(line, "\n\n[Now: app: code.exe; window: main.rs]");
        assert_eq!(strip_now(&format!("hi{line}")), "hi");
        assert_eq!(now_text(&NowLine::default()), None);
        assert_eq!(
            content_text(
                &json!([{ "type": "content", "content": { "type": "text", "text": "a" } }])
            ),
            "a"
        );
    }

    #[test]
    fn cancelled_turns_mark_the_last_answer() {
        let mut view = SessionView::new("s1");
        view.apply(&chunk("agent_message_chunk", "Half", "m"), &Sink::Quiet, 1);
        view.mark_aborted();
        assert!(matches!(
            view.items[0],
            TranscriptItem::Assistant { aborted: true, .. }
        ));
    }
}
