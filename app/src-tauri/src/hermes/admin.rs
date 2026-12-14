//! The admin bridge's plumbing: how the shell asks Hermes to read and change what Settings shows
//! (model, memory, approvals, scheduled tasks, add-ons). Odysseus decides nothing here: every
//! answer and every change is Hermes's own, always run with Odysseus' Hermes home.
//!
//! Two doors, both Hermes's documented ones:
//!  - `cli`: the `hermes` command line (`config get/set`, `skills search`, `auth add`, …).
//!  - `Gateway`: the gateway's JSON-RPC over a WebSocket on this machine. `hermes gateway attach
//!    --json` prints the address and a single-use ticket; the ticket travels as a WebSocket
//!    subprotocol and is never logged or shown.
//!
//! `manage` builds the Settings commands out of these two; `rows` shapes the answers.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::{failure_text, rows};

/// A command-line call that takes longer than this fails.
const CLI_TIMEOUT: Duration = Duration::from_secs(120);
/// An install (`hermes computer-use install`) that takes longer than this fails.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// A gateway call that takes longer than this fails (installs use `LONG`).
pub const QUICK: Duration = Duration::from_secs(60);
pub const LONG: Duration = Duration::from_secs(180);

/// What running `hermes` takes: the program and Odysseus' Hermes home.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub program: PathBuf,
    pub home: PathBuf,
}

impl Ctx {
    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .env("HERMES_HOME", &self.home)
            // Windows pipes default to a legacy code page: ask for UTF-8 so descriptions survive.
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
}

/// Runs `hermes <args>` and returns what it printed. On failure: the last lines it complained
/// with.
pub async fn cli(ctx: &Ctx, args: &[&str]) -> Result<String, String> {
    let run = ctx.command().args(args).output();
    let output = match tokio::time::timeout(CLI_TIMEOUT, run).await {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => return Err(format!("Couldn't run Hermes: {e}")),
        Err(_) => return Err("Hermes took too long to answer".into()),
    };
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = format!(
        "Hermes refused ({})",
        output
            .status
            .code()
            .map_or("no exit code".into(), |c| format!("exit {c}"))
    );
    // Hermes sometimes explains on stdout, so both are searched for the reason.
    let detail = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr.into_owned()
    };
    Err(failure_text(&reason, &detail))
}

/// Like `cli`, but never cut short: no time limit and the process is not killed if this future is
/// dropped. For a config write that must not be interrupted (Hermes may first spend minutes
/// preparing its dependencies, and a half-written config would stop it starting).
pub async fn cli_patient(ctx: &Ctx, args: &[&str]) -> Result<String, String> {
    let output = ctx
        .command()
        .kill_on_drop(false)
        .args(args)
        .output()
        .await
        .map_err(|e| format!("Couldn't run Hermes: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let detail = String::from_utf8_lossy(&output.stderr);
    let code = output
        .status
        .code()
        .map_or("no exit code".into(), |c| format!("exit {c}"));
    Err(failure_text(&format!("Hermes refused ({code})"), &detail))
}

/// Runs `hermes <args>` and gives its exit status and what it printed (stdout, then stderr),
/// whether or not it succeeded: for commands that answer through their exit code.
pub async fn cli_status(ctx: &Ctx, args: &[&str]) -> Result<(bool, String), String> {
    let run = ctx.command().args(args).output();
    match tokio::time::timeout(CLI_TIMEOUT, run).await {
        Ok(Ok(output)) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push('\n');
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            Ok((output.status.success(), text))
        }
        Ok(Err(e)) => Err(format!("Couldn't run Hermes: {e}")),
        Err(_) => Err("Hermes took too long to answer".into()),
    }
}

/// Runs `hermes <args>` for a long job (an install), calling `on_line` with every line it prints
/// as it prints it. On failure: the last lines it printed.
pub async fn cli_stream(
    ctx: &Ctx,
    args: &[&str],
    on_line: &mut (dyn FnMut(&str) + Send),
) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut child = ctx
        .command()
        .args(args)
        .spawn()
        .map_err(|e| format!("Couldn't run Hermes: {e}"))?;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err("Couldn't read what Hermes printed".into());
    };
    let mut out = BufReader::new(stdout).lines();
    let mut err = BufReader::new(stderr).lines();
    let mut tail: Vec<String> = Vec::new();
    let run = async {
        let (mut out_open, mut err_open) = (true, true);
        while out_open || err_open {
            let line = tokio::select! {
                l = out.next_line(), if out_open => match l {
                    Ok(Some(l)) => Some(l),
                    _ => { out_open = false; None }
                },
                l = err.next_line(), if err_open => match l {
                    Ok(Some(l)) => Some(l),
                    _ => { err_open = false; None }
                },
            };
            if let Some(line) = line {
                let line = line.trim();
                if !line.is_empty() {
                    on_line(line);
                    tail.push(line.to_string());
                    if tail.len() > 20 {
                        tail.remove(0);
                    }
                }
            }
        }
        child.wait().await
    };
    let status = match tokio::time::timeout(INSTALL_TIMEOUT, run).await {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => return Err(format!("Couldn't run Hermes: {e}")),
        Err(_) => return Err("The install took too long".into()),
    };
    if status.success() {
        return Ok(());
    }
    let reason = format!(
        "Hermes refused ({})",
        status
            .code()
            .map_or("no exit code".into(), |c| format!("exit {c}"))
    );
    Err(failure_text(&reason, &tail.join("\n")))
}

/// A visible console running `hermes auth add <provider>`: Hermes asks for the key or opens its
/// own browser sign-in there, and Odysseus never sees what is typed. Returns at once.
pub fn sign_in(ctx: &Ctx, provider: &str) -> Result<(), String> {
    let valid = !provider.is_empty()
        && !provider.starts_with('-')
        && provider
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !valid {
        return Err("That isn't a provider name Hermes would know".into());
    }
    spawn_console(ctx, provider)
}

#[cfg(windows)]
fn spawn_console(ctx: &Ctx, provider: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    // The console stays open after Hermes finishes, so its last words can be read.
    let line = format!(
        "/S /C \"\"{}\" auth add {provider} & echo. & pause\"",
        ctx.program.display()
    );
    std::process::Command::new("cmd.exe")
        .raw_arg(line)
        .env("HERMES_HOME", &ctx.home)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(drop)
        .map_err(|e| format!("Couldn't open a console: {e}"))
}

#[cfg(not(windows))]
fn spawn_console(_ctx: &Ctx, provider: &str) -> Result<(), String> {
    Err(format!(
        "Signing in needs a console window. Run `hermes auth add {provider}` in a terminal."
    ))
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Why a gateway call failed: the line never worked (`Transport`, the connection is dropped), or
/// Hermes answered with an error (`Remote`, the connection stays).
enum Failure {
    /// `sent`: the request had left, so Hermes may have acted on it.
    Transport {
        reason: String,
        sent: bool,
    },
    Remote(String),
}

/// The gateway connection, opened when first needed and kept. Calls go one at a time.
#[derive(Default)]
pub struct Gateway {
    socket: Mutex<Option<Socket>>,
    next_id: AtomicU64,
    /// Held for the whole of a Settings change, so two changes never interleave (a two-key
    /// write, or a list read, edited and written back).
    writes: Mutex<()>,
}

impl Gateway {
    /// Waits until no other Settings change runs; the change runs while the guard lives.
    pub async fn write_lock(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.writes.lock().await
    }

    /// Drops the connection (the gateway is being restarted); the next call attaches again.
    pub async fn reset(&self) {
        *self.socket.lock().await = None;
    }

    /// One JSON-RPC call; the answer's `result`, or Hermes's error message. A connection that
    /// has gone away is replaced once, but a request that may already have been acted on is
    /// never sent twice.
    pub async fn call(
        &self,
        ctx: &Ctx,
        method: &str,
        params: Value,
        wait: Duration,
    ) -> Result<Value, String> {
        let mut guard = self.socket.lock().await;
        let mut last = String::new();
        for _ in 0..2 {
            if guard.is_none() {
                *guard = Some(connect(ctx).await?);
            }
            let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
            let socket = guard.as_mut().expect("connected above");
            match exchange(socket, id, method, &params, wait).await {
                Ok(result) => return Ok(result),
                Err(Failure::Remote(message)) => return Err(message),
                Err(Failure::Transport { reason, sent }) => {
                    *guard = None;
                    last = reason;
                    if sent {
                        break;
                    }
                }
            }
        }
        Err(last)
    }
}

/// `hermes gateway attach --json --start` and a WebSocket to what it prints.
async fn connect(ctx: &Ctx) -> Result<Socket, String> {
    let printed = cli(ctx, &["gateway", "attach", "--json", "--start"]).await?;
    let attach = rows::parse_json(&printed).ok_or("Hermes gave no address for its gateway")?;
    let url = attach
        .get("url")
        .and_then(Value::as_str)
        .ok_or("Hermes gave no address for its gateway")?;
    let protocols: Vec<&str> = attach
        .get("protocols")
        .and_then(Value::as_array)
        .map(|p| p.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut request = url
        .into_client_request()
        .map_err(|_| "Hermes gave an address Odysseus can't use")?;
    if !protocols.is_empty() {
        let header = HeaderValue::from_str(&protocols.join(", "))
            .map_err(|_| "Hermes gave a sign-in Odysseus can't use")?;
        request
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", header);
    }
    // Neither the request nor the ticket in it is put in an error message.
    let attempt = tokio::time::timeout(
        Duration::from_secs(15),
        tokio_tungstenite::connect_async(request),
    );
    match attempt.await {
        Ok(Ok((socket, _))) => Ok(socket),
        Ok(Err(_)) => Err("Couldn't connect to Hermes's gateway".into()),
        Err(_) => Err("Hermes's gateway took too long to answer".into()),
    }
}

/// Sends one request and reads frames until its answer; events and other answers are skipped.
async fn exchange(
    socket: &mut Socket,
    id: u64,
    method: &str,
    params: &Value,
    wait: Duration,
) -> Result<Value, Failure> {
    let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let lost = |reason: &str, sent: bool| Failure::Transport {
        reason: reason.to_string(),
        sent,
    };
    socket
        .send(Message::text(request.to_string()))
        .await
        .map_err(|_| lost("Lost the connection to Hermes", false))?;
    let read = async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
                        continue;
                    };
                    if frame.get("id").and_then(Value::as_u64) != Some(id) {
                        continue;
                    }
                    return answer(&frame);
                }
                Some(Ok(Message::Close(_))) | None => {
                    return Err(lost("Hermes closed the connection", false));
                }
                Some(Ok(_)) => {}
                Some(Err(_)) => return Err(lost("Lost the connection to Hermes", false)),
            }
        }
    };
    tokio::time::timeout(wait, read)
        .await
        .unwrap_or_else(|_| Err(lost("Hermes took too long to answer", true)))
}

/// The `result` of a JSON-RPC answer, or its error's message.
fn answer(frame: &Value) -> Result<Value, Failure> {
    if let Some(error) = frame.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Hermes reported an error");
        return Err(Failure::Remote(message.to_string()));
    }
    Ok(frame.get("result").cloned().unwrap_or(Value::Null))
}

/// How often, and how far apart, a refused gateway restart is tried.
const RESTART_TRIES: u32 = 3;
const RESTART_WAIT: Duration = Duration::from_secs(10);

/// `hermes gateway restart --detach`: Hermes starts its gateway again (or starts one if none ran)
/// so that plugins and settings are read afresh. No `-y`: Hermes refuses while work is running,
/// so a refusal is tried again a few times; `Err` with Hermes's last words when it never agreed.
pub async fn restart_gateway(gateway: &Gateway, ctx: &Ctx) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..RESTART_TRIES {
        if attempt > 0 {
            tokio::time::sleep(RESTART_WAIT).await;
        }
        gateway.reset().await;
        match cli_status(ctx, &["gateway", "restart", "--detach"]).await {
            Ok((true, _)) => return Ok(()),
            Ok((false, said)) => {
                last = failure_text("Hermes refused to restart its gateway", &said)
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// What the thread watcher tells the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Watch {
    /// Hermes's background review saved something: its summary, marker and label taken off.
    Learned(String),
    /// The model the gateway runs `thread` with (`provider:model`, or the bare model when the
    /// provider is unknown); empty while the gateway itself doesn't know (a thread with no model
    /// before its first turn).
    Model { thread: String, model: String },
    /// Whether a turn runs in `thread` right now (a `session.resume` answer).
    Running { thread: String, running: bool },
    /// A turn in `thread` ended (`message.complete`): its final text, when Hermes gave one.
    TurnDone {
        thread: String,
        text: Option<String>,
    },
}

/// The text of a review summary, Hermes's marker and label taken off. Hermes words it
/// `💾 <label>: <summary>` in every locale (`display.review.summary_callback`; Chinese uses a
/// full-width colon), and Odysseus words it as "Hermes learned", so the label would say it twice.
/// Text without the marker is kept whole.
pub fn review_line(text: &str) -> Option<String> {
    let text = text.trim();
    let text = match text.strip_prefix(REVIEW_MARKER) {
        Some(rest) => match rest.find([':', '：']) {
            Some(at) => {
                let colon = rest[at..].chars().next().map_or(1, char::len_utf8);
                &rest[at + colon..]
            }
            None => rest,
        },
        None => text,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The marker Hermes puts before a review summary.
const REVIEW_MARKER: &str = "\u{1F4BE}";

/// The model in a gateway `session.info` (or a resume answer's `info`): `provider:model`, the
/// bare model when no provider is named, empty when the model is empty. None when it names no
/// model at all (a partial info).
fn info_model(info: &Value) -> Option<String> {
    let model = match info.get("model")? {
        Value::String(m) => m.trim(),
        Value::Null => "",
        _ => return None,
    };
    let provider = info
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    Some(match (provider, model) {
        (_, "") => String::new(),
        ("", model) => model.to_string(),
        (provider, model) => format!("{provider}:{model}"),
    })
}

/// What a gateway frame says about a thread the watcher is attached to. Answers (they have an
/// `id`), other sessions and other kinds say nothing. Review summaries count for every attached
/// thread; model changes only for the current one.
fn frame_watch(frame: &Value, attached: &Attachments) -> Option<Watch> {
    if frame.get("id").is_some() {
        return None;
    }
    let params = frame.get("params")?;
    let session_id = params.get("session_id").and_then(Value::as_str)?;
    let (thread, current) = attached.find(session_id)?;
    let payload = params.get("payload");
    match params.get("type").and_then(Value::as_str)? {
        "review.summary" => review_line(payload?.get("text")?.as_str()?).map(Watch::Learned),
        "session.info" if current => Some(Watch::Model {
            thread: thread.to_string(),
            model: info_model(payload?)?,
        }),
        "message.complete" => {
            let payload = payload?;
            // An interrupted turn its interrupter continues has not ended.
            if payload.get("paused").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            Some(Watch::TurnDone {
                thread: thread.to_string(),
                text: payload
                    .get("text")
                    .and_then(Value::as_str)
                    .filter(|t| !t.trim().is_empty())
                    .map(str::to_string),
            })
        }
        _ => None,
    }
}

/// What a `session.resume` answer for `thread` says: the attachment (the session id Hermes
/// resolved, which events carry and may differ from the one asked after a compression, and the
/// subscription `session.detach` needs), and what it tells about the thread.
fn resume_answer(result: &Value, thread: &str) -> Option<(Attached, Vec<Watch>)> {
    let subscription_id = result.get("subscription_id").and_then(Value::as_str)?;
    let session_id = result
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or(thread);
    let mut watches = Vec::new();
    if let Some(model) = result.get("info").and_then(info_model) {
        watches.push(Watch::Model {
            thread: thread.to_string(),
            model,
        });
    }
    if let Some(running) = result.get("running").and_then(Value::as_bool) {
        watches.push(Watch::Running {
            thread: thread.to_string(),
            running,
        });
    }
    let attached = Attached {
        thread: thread.to_string(),
        session_id: session_id.to_string(),
        subscription_id: subscription_id.to_string(),
    };
    Some((attached, watches))
}

/// How long the viewer waits before it connects again after the socket was lost: 1 s, then 5 s,
/// then 30 s.
fn reconnect_wait(failures: u32) -> Duration {
    Duration::from_secs(match failures {
        0 | 1 => 1,
        2 => 5,
        _ => 30,
    })
}

/// How long the watcher stays attached to a thread after the user left it: Hermes's background
/// review runs after the turn and can finish after a switch.
const LINGER: Duration = Duration::from_secs(60);

/// One thread the watcher is attached to: the id Odysseus knows it by, the gateway session id
/// Hermes resolved it to, and the subscription Hermes gave.
#[derive(Clone, Debug, PartialEq)]
struct Attached {
    thread: String,
    session_id: String,
    subscription_id: String,
}

/// The threads the watcher is attached to: the current one, and earlier ones kept for `LINGER`
/// after a switch.
#[derive(Debug, Default)]
struct Attachments {
    current: Option<Attached>,
    lingering: Vec<(Attached, Instant)>,
}

impl Attachments {
    /// The thread odysseus follows changed at `now`: the current one lingers until `now + LINGER`.
    fn release_current(&mut self, now: Instant) {
        if let Some(current) = self.current.take() {
            self.lingering.retain(|(a, _)| a.thread != current.thread);
            self.lingering.push((current, now + LINGER));
        }
    }

    /// `thread` taken back from the lingering ones (it is current again), if it lingers.
    fn take_lingering(&mut self, thread: &str) -> Option<Attached> {
        let at = self
            .lingering
            .iter()
            .position(|(a, _)| a.thread == thread)?;
        Some(self.lingering.remove(at).0)
    }

    /// The lingering threads whose time is up at `now`, no longer held.
    fn expired(&mut self, now: Instant) -> Vec<Attached> {
        let (gone, kept) = std::mem::take(&mut self.lingering)
            .into_iter()
            .partition(|(_, until)| *until <= now);
        self.lingering = kept;
        gone.into_iter().map(|(a, _)| a).collect()
    }

    /// When the next lingering thread's time is up.
    fn next_deadline(&self) -> Option<Instant> {
        self.lingering.iter().map(|(_, until)| *until).min()
    }

    /// The thread a frame for gateway session `session_id` belongs to, and whether it is current.
    fn find(&self, session_id: &str) -> Option<(&str, bool)> {
        if let Some(a) = self.current.as_ref().filter(|a| a.session_id == session_id) {
            return Some((&a.thread, true));
        }
        self.lingering
            .iter()
            .find(|(a, _)| a.session_id == session_id)
            .map(|(a, _)| (a.thread.as_str(), false))
    }
}

/// Watches the current thread through the gateway (`thread` carries its session id, none while
/// there is no thread). Hermes publishes review summaries, `session.info` and the end of every
/// turn on the gateway's event stream for every viewer of a session, but `hermes-acp` forwards
/// none of them to a viewer that didn't start the turn; so this attaches to the thread as one
/// more viewer on a socket of its own (`session.resume`, the way Hermes's own command line does),
/// never the shared `Gateway`, whose calls skip events. It stays attached to a thread `LINGER`
/// after a switch, so a late review summary still shows. `on_watch` gets what it learns. It
/// reconnects when the socket is lost and runs until the sender of `thread` is dropped.
///
/// It is also how Stop reaches a turn ACP can't cancel (one `hermes-acp` took back after a
/// restart): each new value of `stop` (when it was asked) sends `session.interrupt` for the
/// current thread. A request older than `STOP_FRESH`, or made while the socket was down, is
/// dropped, so it never stops a later turn.
pub async fn watch_thread(
    ctx: impl Fn() -> Result<Ctx, String>,
    thread: tokio::sync::watch::Receiver<Option<String>>,
    stop: tokio::sync::watch::Receiver<Option<Instant>>,
    on_watch: impl FnMut(Watch),
) {
    let open = || async {
        let ctx = ctx()?;
        connect(&ctx).await
    };
    watch_with(open, thread, stop, on_watch).await;
}

/// How long a Stop request stays good for the watcher.
const STOP_FRESH: Duration = Duration::from_secs(10);

/// `watch_thread` with the gateway socket opened by `open` (a test opens one to a stand-in).
async fn watch_with<Open, Opening>(
    open: Open,
    mut thread: tokio::sync::watch::Receiver<Option<String>>,
    mut stop: tokio::sync::watch::Receiver<Option<Instant>>,
    mut on_watch: impl FnMut(Watch),
) where
    Open: Fn() -> Opening,
    Opening: std::future::Future<Output = Result<Socket, String>>,
{
    let mut failures = 0u32;
    loop {
        // Nothing to follow until there is a thread.
        while thread.borrow_and_update().is_none() {
            if thread.changed().await.is_err() {
                return;
            }
        }
        let mut socket = match open().await {
            Ok(socket) => socket,
            Err(_) => {
                failures += 1;
                tokio::time::sleep(reconnect_wait(failures)).await;
                continue;
            }
        };
        failures = 0;
        // A Stop asked while the socket was down is stale by now.
        stop.borrow_and_update();
        let mut stop_live = true;
        let mut attached = Attachments::default();
        // The thread a failed resume was for: not asked again until the thread changes.
        let mut refused: Option<String> = None;
        let mut next_id = 0u64;
        'socket: loop {
            let now = Instant::now();
            for old in attached.expired(now) {
                next_id += 1;
                if detach(&mut socket, next_id, &old).await.is_err() {
                    break 'socket;
                }
            }
            let wanted = thread.borrow_and_update().clone();
            let held = attached.current.as_ref().map(|a| a.thread.clone());
            if refused.is_some() && refused != wanted {
                refused = None;
            }
            if held != wanted && refused != wanted {
                attached.release_current(now);
                if let Some(wanted) = wanted {
                    let kept = attached.take_lingering(&wanted);
                    next_id += 1;
                    let resumed =
                        resume(&mut socket, next_id, &wanted, &attached, &mut on_watch).await;
                    let fresh = match resumed {
                        Ok(Some(fresh)) => Some(fresh),
                        // Hermes does not know the session by that id (not_found, or an alias
                        // ACP keeps): nothing to watch for this thread; Odysseus builds no mapping.
                        Ok(None) => {
                            refused = Some(wanted);
                            None
                        }
                        Err(()) => break 'socket,
                    };
                    // A second resume on this socket may give a new subscription: the old one goes.
                    if let Some(old) = kept.filter(|k| {
                        fresh
                            .as_ref()
                            .is_none_or(|f| f.subscription_id != k.subscription_id)
                    }) {
                        next_id += 1;
                        if detach(&mut socket, next_id, &old).await.is_err() {
                            break 'socket;
                        }
                    }
                    attached.current = fresh;
                }
                continue;
            }
            let deadline = attached.next_deadline();
            tokio::select! {
                changed = thread.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                _ = sleep_until(deadline), if deadline.is_some() => {}
                asked = stop.changed(), if stop_live => {
                    if asked.is_err() {
                        stop_live = false;
                        continue;
                    }
                    let at = *stop.borrow_and_update();
                    let fresh = at.is_some_and(|at| at.elapsed() < STOP_FRESH);
                    if let (true, Some(current)) = (fresh, attached.current.as_ref()) {
                        next_id += 1;
                        if interrupt(&mut socket, next_id, current).await.is_err() {
                            break 'socket;
                        }
                    }
                }
                frame = socket.next() => match frame {
                    Some(Ok(Message::Text(text))) => {
                        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                        if let Some(watch) = frame_watch(&frame, &attached) {
                            on_watch(watch);
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break 'socket,
                    Some(Ok(_)) => {}
                },
            }
        }
        failures += 1;
        tokio::time::sleep(reconnect_wait(failures)).await;
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    if let Some(deadline) = deadline {
        tokio::time::sleep_until(deadline.into()).await;
    }
}

/// `session.interrupt` for the attached thread (Hermes's own Stop, the way its command line
/// stops a turn); the answer is not waited for. The turn's end comes as `message.complete`.
async fn interrupt(socket: &mut Socket, id: u64, attached: &Attached) -> Result<(), ()> {
    let request = json!({ "jsonrpc": "2.0", "id": id, "method": "session.interrupt",
        "params": { "session_id": attached.session_id } });
    socket
        .send(Message::text(request.to_string()))
        .await
        .map_err(drop)
}

/// `session.detach` for one attachment; the answer is not waited for.
async fn detach(socket: &mut Socket, id: u64, attached: &Attached) -> Result<(), ()> {
    let request = json!({ "jsonrpc": "2.0", "id": id, "method": "session.detach",
        "params": { "session_id": attached.session_id, "subscription_id": attached.subscription_id } });
    socket
        .send(Message::text(request.to_string()))
        .await
        .map_err(drop)
}

/// `session.resume` for `thread` on the watcher's socket, with no transcript asked for. The
/// attachment Hermes gives; none when Hermes answered with an error. What the answer says, and
/// events for the threads already attached that arrive while waiting, go to `on_watch`. `Err`
/// when the socket is lost.
async fn resume(
    socket: &mut Socket,
    id: u64,
    thread: &str,
    attached: &Attachments,
    on_watch: &mut impl FnMut(Watch),
) -> Result<Option<Attached>, ()> {
    let request = json!({ "jsonrpc": "2.0", "id": id, "method": "session.resume",
        "params": { "session_id": thread, "omit_messages": true } });
    socket
        .send(Message::text(request.to_string()))
        .await
        .map_err(drop)?;
    let read = async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
                        continue;
                    };
                    if frame.get("id").and_then(Value::as_u64) == Some(id) {
                        let Some((fresh, watches)) =
                            answer(&frame).ok().and_then(|r| resume_answer(&r, thread))
                        else {
                            return Ok(None);
                        };
                        watches.into_iter().for_each(&mut *on_watch);
                        return Ok(Some(fresh));
                    }
                    if let Some(watch) = frame_watch(&frame, attached) {
                        on_watch(watch);
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err(()),
                Some(Ok(_)) => {}
            }
        }
    };
    tokio::time::timeout(QUICK, read).await.unwrap_or(Err(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: &str, session: &str, payload: Value) -> Value {
        json!({ "jsonrpc": "2.0", "method": "event", "params": {
            "type": kind, "session_id": session, "payload": payload } })
    }

    fn attached(thread: &str, session: &str, sub: &str) -> Attached {
        Attached {
            thread: thread.into(),
            session_id: session.into(),
            subscription_id: sub.into(),
        }
    }

    /// Attached to `t1` (gateway session `g1`) as the current thread.
    fn current_t1() -> Attachments {
        Attachments {
            current: Some(attached("t1", "g1", "sub-1")),
            lingering: Vec::new(),
        }
    }

    #[test]
    fn review_lines_lose_the_marker_and_label_in_any_language() {
        for (text, want) in [
            (
                "\u{1F4BE} Self-improvement review: Memory updated",
                Some("Memory updated"),
            ),
            (
                "\u{1F4BE} Revue d'auto-amélioration : Skill créé",
                Some("Skill créé"),
            ),
            ("\u{1F4BE} 自我改进回顾：记住了", Some("记住了")),
            ("\u{1F4BE} Selbstverbesserungs-Review: a: b", Some("a: b")),
            ("  Skill 'x' created ", Some("Skill 'x' created")),
            ("Note: kept whole", Some("Note: kept whole")),
            (" \u{1F4BE} ", None),
            ("\u{1F4BE} Self-improvement review:  ", None),
        ] {
            assert_eq!(review_line(text).as_deref(), want, "{text:?}");
        }
    }

    #[test]
    fn frames_are_read_for_the_resolved_session_id() {
        let held = current_t1();
        let summary = |s: &str| {
            event(
                "review.summary",
                s,
                json!({ "text": "\u{1F4BE} Self-improvement review: Memory updated" }),
            )
        };
        assert_eq!(
            frame_watch(&summary("g1"), &held),
            Some(Watch::Learned("Memory updated".into()))
        );
        // The id Odysseus asked with is not what events carry once Hermes resolved it.
        assert_eq!(frame_watch(&summary("t1"), &held), None);
        assert_eq!(frame_watch(&summary("g2"), &held), None);
        // Another kind, an empty text and an answer say nothing.
        let delta = event("message.delta", "g1", json!({ "text": "a" }));
        assert_eq!(frame_watch(&delta, &held), None);
        let empty = event("review.summary", "g1", json!({ "text": " \u{1F4BE} " }));
        assert_eq!(frame_watch(&empty, &held), None);
        let answer = json!({ "id": 3, "params": { "type": "review.summary", "session_id": "g1",
            "payload": { "text": "a" } } });
        assert_eq!(frame_watch(&answer, &held), None);
    }

    #[test]
    fn session_info_names_the_model_the_gateway_runs() {
        let held = current_t1();
        let info = |payload: Value| frame_watch(&event("session.info", "g1", payload), &held);
        let model = |m: &str| {
            Some(Watch::Model {
                thread: "t1".into(),
                model: m.into(),
            })
        };
        assert_eq!(
            info(json!({ "model": "kimi-k3", "provider": "moonshot" })),
            model("moonshot:kimi-k3")
        );
        assert_eq!(info(json!({ "model": "kimi-k3" })), model("kimi-k3"));
        // A thread with no model before its first turn: the gateway doesn't know either.
        assert_eq!(info(json!({ "model": "", "lazy": true })), model(""));
        assert_eq!(info(json!({ "model": null })), model(""));
        assert_eq!(info(json!({ "title": "x" })), None);
    }

    #[test]
    fn a_lingering_thread_still_gets_its_summary_but_not_its_model() {
        let mut held = current_t1();
        held.release_current(Instant::now());
        let summary = event("review.summary", "g1", json!({ "text": "Skill saved" }));
        assert_eq!(
            frame_watch(&summary, &held),
            Some(Watch::Learned("Skill saved".into()))
        );
        let info = event("session.info", "g1", json!({ "model": "m" }));
        assert_eq!(frame_watch(&info, &held), None);
    }

    #[test]
    fn a_finished_turn_is_reported_unless_it_only_paused() {
        let held = current_t1();
        let done = |payload: Value| frame_watch(&event("message.complete", "g1", payload), &held);
        assert_eq!(
            done(json!({ "text": "All done.", "status": "complete" })),
            Some(Watch::TurnDone {
                thread: "t1".into(),
                text: Some("All done.".into())
            })
        );
        assert_eq!(
            done(json!({ "text": "", "status": "error" })),
            Some(Watch::TurnDone {
                thread: "t1".into(),
                text: None
            })
        );
        assert_eq!(done(json!({ "text": "x", "paused": true })), None);
    }

    #[test]
    fn a_resume_answer_gives_the_attachment_model_and_running_state() {
        let result = json!({ "session_id": "g1", "subscription_id": "sub-1", "running": true,
            "info": { "model": "kimi-k3", "provider": "moonshot" } });
        let (fresh, watches) = resume_answer(&result, "t1").expect("attached");
        assert_eq!(fresh, attached("t1", "g1", "sub-1"));
        assert_eq!(
            watches,
            [
                Watch::Model {
                    thread: "t1".into(),
                    model: "moonshot:kimi-k3".into()
                },
                Watch::Running {
                    thread: "t1".into(),
                    running: true
                }
            ]
        );
        // No resolved id: the asked one. No subscription: not held.
        let (fresh, watches) = resume_answer(&json!({ "subscription_id": "s" }), "t1").unwrap();
        assert_eq!(fresh.session_id, "t1");
        assert!(watches.is_empty());
        assert!(resume_answer(&json!({ "session_id": "g1" }), "t1").is_none());
    }

    #[test]
    fn a_left_thread_lingers_for_a_minute_then_is_detached() {
        let start = Instant::now();
        let mut held = current_t1();
        held.release_current(start);
        assert!(held.current.is_none());
        assert_eq!(held.next_deadline(), Some(start + LINGER));
        assert!(held
            .expired(start + LINGER - Duration::from_secs(1))
            .is_empty());
        assert_eq!(
            held.expired(start + LINGER),
            [attached("t1", "g1", "sub-1")]
        );
        assert!(held.lingering.is_empty());
        assert_eq!(held.next_deadline(), None);
    }

    #[test]
    fn going_back_to_a_lingering_thread_takes_it_back() {
        let now = Instant::now();
        let mut held = current_t1();
        held.release_current(now);
        held.current = Some(attached_t2());
        held.release_current(now);
        assert_eq!(held.lingering.len(), 2);
        assert_eq!(
            held.take_lingering("t1"),
            Some(attached("t1", "g1", "sub-1"))
        );
        assert_eq!(held.take_lingering("t1"), None);
        assert_eq!(held.find("g2"), Some(("t2", false)));
    }

    fn attached_t2() -> Attached {
        attached("t2", "g2", "sub-2")
    }

    #[test]
    fn leaving_a_thread_twice_keeps_one_linger() {
        let now = Instant::now();
        let mut held = current_t1();
        held.release_current(now);
        held.current = Some(attached("t1", "g1", "sub-3"));
        held.release_current(now + Duration::from_secs(5));
        assert_eq!(held.lingering.len(), 1);
        assert_eq!(held.lingering[0].0.subscription_id, "sub-3");
    }

    /// A stand-in for Hermes's gateway on 127.0.0.1. It answers `session.resume` for `tN` as
    /// gateway session `gN` (a turn runs in t1 only), records every method asked, and sends the
    /// frames the test pushes.
    async fn fake_gateway() -> (
        String,
        tokio::sync::mpsc::UnboundedSender<Value>,
        std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (push, mut pushed) = tokio::sync::mpsc::unbounded_channel::<Value>();
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = asked.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            loop {
                tokio::select! {
                    frame = ws.next() => {
                        let Some(Ok(Message::Text(text))) = frame else { return };
                        let request: Value = serde_json::from_str(text.as_str()).unwrap();
                        let method = request["method"].as_str().unwrap_or("").to_string();
                        let thread = request["params"]["session_id"].as_str().unwrap_or("").to_string();
                        log.lock().unwrap().push(format!("{method} {thread}"));
                        let result = if method == "session.resume" {
                            json!({ "session_id": thread.replace('t', "g"),
                                "subscription_id": format!("sub-{thread}"), "running": thread == "t1",
                                "info": { "model": "kimi-k3", "provider": "moonshot" } })
                        } else {
                            json!({})
                        };
                        let reply = json!({ "jsonrpc": "2.0", "id": request["id"], "result": result });
                        if ws.send(Message::text(reply.to_string())).await.is_err() {
                            return;
                        }
                    }
                    Some(frame) = pushed.recv() => {
                        if ws.send(Message::text(frame.to_string())).await.is_err() {
                            return;
                        }
                    }
                }
            }
        });
        (url, push, asked)
    }

    async fn next(seen: &mut tokio::sync::mpsc::UnboundedReceiver<Watch>) -> Watch {
        tokio::time::timeout(Duration::from_secs(5), seen.recv())
            .await
            .expect("the watcher reports in time")
            .expect("the watcher runs")
    }

    #[tokio::test]
    async fn the_watcher_follows_the_thread_through_a_gateway() {
        let (url, push, asked) = fake_gateway().await;
        let (thread, followed) = tokio::sync::watch::channel(Some("t1".to_string()));
        let (seen_tx, mut seen) = tokio::sync::mpsc::unbounded_channel();
        let open = move || {
            let url = url.clone();
            async move {
                tokio_tungstenite::connect_async(url)
                    .await
                    .map(|(socket, _)| socket)
                    .map_err(|e| e.to_string())
            }
        };
        let (stop, stop_rx) = tokio::sync::watch::channel(None);
        let watcher = tokio::spawn(watch_with(open, followed, stop_rx, move |w| {
            let _ = seen_tx.send(w);
        }));
        let model = |t: &str| Watch::Model {
            thread: t.into(),
            model: "moonshot:kimi-k3".into(),
        };
        let learned = |text: &str| Watch::Learned(text.into());
        // Attached: the gateway's model and that a turn runs.
        assert_eq!(next(&mut seen).await, model("t1"));
        assert_eq!(
            next(&mut seen).await,
            Watch::Running {
                thread: "t1".into(),
                running: true
            }
        );
        // Stop: a stale request is dropped, a fresh one interrupts g1 (the id Hermes resolved).
        stop.send_replace(Instant::now().checked_sub(Duration::from_secs(60)));
        stop.send_replace(Some(Instant::now()));
        // Events carry the id Hermes resolved, g1.
        push.send(event(
            "review.summary",
            "g1",
            json!({ "text": "\u{1F4BE} Self-improvement review: Memory updated" }),
        ))
        .unwrap();
        assert_eq!(next(&mut seen).await, learned("Memory updated"));
        push.send(event("message.complete", "g1", json!({ "text": "Done." })))
            .unwrap();
        assert_eq!(
            next(&mut seen).await,
            Watch::TurnDone {
                thread: "t1".into(),
                text: Some("Done.".into())
            }
        );
        // A switch: t2 is followed, and t1 still is for a while.
        thread.send(Some("t2".into())).unwrap();
        assert_eq!(next(&mut seen).await, model("t2"));
        assert_eq!(
            next(&mut seen).await,
            Watch::Running {
                thread: "t2".into(),
                running: false
            }
        );
        push.send(event(
            "review.summary",
            "g1",
            json!({ "text": "Skill saved" }),
        ))
        .unwrap();
        assert_eq!(next(&mut seen).await, learned("Skill saved"));
        // The left thread's model no longer matters: only the next summary comes through.
        push.send(event("session.info", "g1", json!({ "model": "other" })))
            .unwrap();
        push.send(event("review.summary", "g2", json!({ "text": "Noted" })))
            .unwrap();
        assert_eq!(next(&mut seen).await, learned("Noted"));
        assert_eq!(
            *asked.lock().unwrap(),
            ["session.resume t1", "session.interrupt g1", "session.resume t2"],
            "Stop interrupts once; t1 is not detached at once"
        );
        drop(thread);
        tokio::time::timeout(Duration::from_secs(5), watcher)
            .await
            .expect("the watcher ends with its thread sender")
            .unwrap();
    }

    #[test]
    fn reconnecting_backs_off_to_thirty_seconds() {
        let waits: Vec<u64> = (1..=5).map(|n| reconnect_wait(n).as_secs()).collect();
        assert_eq!(waits, [1, 5, 30, 30, 30]);
    }

    #[test]
    fn answers_unwrap_result_or_error() {
        let ok = json!({ "jsonrpc": "2.0", "id": 1, "result": { "a": 1 } });
        assert_eq!(answer(&ok).ok(), Some(json!({ "a": 1 })));
        let none = json!({ "jsonrpc": "2.0", "id": 1 });
        assert_eq!(answer(&none).ok(), Some(Value::Null));
        let bad = json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": 4090, "message": "already exists" } });
        match answer(&bad) {
            Err(Failure::Remote(m)) => assert_eq!(m, "already exists"),
            _ => panic!("expected a remote error"),
        }
    }

    #[test]
    fn sign_in_only_takes_a_provider_name() {
        let ctx = Ctx {
            program: PathBuf::from("hermes"),
            home: PathBuf::from("home"),
        };
        for bad in ["", "-h", "a b", "a&b", "x\"y", "a|b"] {
            assert!(sign_in(&ctx, bad).is_err(), "{bad:?}");
        }
    }
}
