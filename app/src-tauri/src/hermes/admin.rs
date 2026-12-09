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
use std::time::Duration;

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
}

impl Gateway {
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

/// `hermes gateway restart --detach`: Hermes starts its gateway again (or starts one if none ran)
/// so that plugins and settings are read afresh. No `-y`: Hermes refuses while work is running.
/// A refusal is not an error here.
pub async fn restart_gateway(gateway: &Gateway, ctx: &Ctx) {
    gateway.reset().await;
    let _ = cli(ctx, &["gateway", "restart", "--detach"]).await;
}

/// What a gateway frame says about a finished background review: the text of a `review.summary`
/// event for `session_id` (Hermes's "Self-improvement review" line, its marker and label taken
/// off), none for any other frame, another session, an answer (it has an `id`) or an empty text.
pub fn review_text(frame: &Value, session_id: &str) -> Option<String> {
    if frame.get("id").is_some() {
        return None;
    }
    let params = frame.get("params")?;
    if params.get("type").and_then(Value::as_str) != Some("review.summary")
        || params.get("session_id").and_then(Value::as_str) != Some(session_id)
    {
        return None;
    }
    let text = params.get("payload")?.get("text")?.as_str()?;
    let text = text
        .trim()
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim();
    let text = match text.get(..SUMMARY_LABEL.len()) {
        Some(head) if head.eq_ignore_ascii_case(SUMMARY_LABEL) => {
            text[SUMMARY_LABEL.len()..].trim()
        }
        _ => text,
    };
    (!text.is_empty()).then(|| text.to_string())
}

/// How Hermes's English locale starts the line (`display.review.summary_callback`); Odysseus
/// words it as "Hermes learned", so the label would say it twice.
const SUMMARY_LABEL: &str = "Self-improvement review:";

/// The `subscription_id` of a `session.resume` answer: what `session.detach` needs.
fn subscription_id(result: &Value) -> Option<String> {
    result
        .get("subscription_id")
        .and_then(Value::as_str)
        .map(str::to_string)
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

/// The thread this viewer is attached to: its session id and the subscription Hermes gave.
struct Attached {
    session_id: String,
    subscription_id: String,
}

/// Follows Hermes's own review summaries for the current thread (`thread` carries its session
/// id, none while there is no thread). Hermes publishes `review.summary` on the gateway's event
/// stream for every viewer of a session, but `hermes-acp` does not forward it; so this attaches
/// to the thread as one more viewer on a socket of its own (`session.resume`, the way Hermes's
/// own command line does), never the shared `Gateway`, whose calls skip events. `on_text` gets
/// each summary. It reconnects when the socket is lost and follows the thread as it changes;
/// it runs until the sender of `thread` is dropped.
pub async fn follow_reviews(
    ctx: impl Fn() -> Result<Ctx, String>,
    mut thread: tokio::sync::watch::Receiver<Option<String>>,
    mut on_text: impl FnMut(String),
) {
    let mut failures = 0u32;
    loop {
        // Nothing to follow until there is a thread.
        while thread.borrow_and_update().is_none() {
            if thread.changed().await.is_err() {
                return;
            }
        }
        let attempt = async {
            let ctx = ctx()?;
            connect(&ctx).await
        };
        let mut socket = match attempt.await {
            Ok(socket) => socket,
            Err(_) => {
                failures += 1;
                tokio::time::sleep(reconnect_wait(failures)).await;
                continue;
            }
        };
        failures = 0;
        let mut attached: Option<Attached> = None;
        // The session id a failed resume was for: not asked again until the thread changes.
        let mut refused: Option<String> = None;
        let mut next_id = 0u64;
        loop {
            let wanted = thread.borrow_and_update().clone();
            let held = attached.as_ref().map(|a| a.session_id.clone());
            if refused.is_some() && refused != wanted {
                refused = None;
            }
            if held != wanted && refused != wanted {
                if let Some(old) = attached.take() {
                    next_id += 1;
                    let request = json!({ "jsonrpc": "2.0", "id": next_id, "method": "session.detach",
                        "params": { "session_id": old.session_id, "subscription_id": old.subscription_id } });
                    if socket
                        .send(Message::text(request.to_string()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                if let Some(session_id) = wanted {
                    next_id += 1;
                    match resume(&mut socket, next_id, &session_id, &mut on_text).await {
                        Ok(Some(subscription_id)) => {
                            attached = Some(Attached {
                                session_id,
                                subscription_id,
                            });
                        }
                        // Hermes does not know the session by that id (not_found, or an alias
                        // ACP keeps): no summaries for this thread; Odysseus builds no mapping.
                        Ok(None) => refused = Some(session_id),
                        Err(()) => break,
                    }
                }
                continue;
            }
            tokio::select! {
                changed = thread.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                frame = socket.next() => match frame {
                    Some(Ok(Message::Text(text))) => {
                        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                        if let Some(a) = &attached {
                            if let Some(line) = review_text(&frame, &a.session_id) {
                                on_text(line);
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
            }
        }
        failures += 1;
        tokio::time::sleep(reconnect_wait(failures)).await;
    }
}

/// `session.resume` for `session_id` on the viewer's socket, with no transcript asked for. The
/// subscription Hermes gives; none when Hermes answered with an error. Events that arrive while
/// waiting go to `on_text`. `Err` when the socket is lost.
async fn resume(
    socket: &mut Socket,
    id: u64,
    session_id: &str,
    on_text: &mut impl FnMut(String),
) -> Result<Option<String>, ()> {
    let request = json!({ "jsonrpc": "2.0", "id": id, "method": "session.resume",
        "params": { "session_id": session_id, "omit_messages": true } });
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
                        return Ok(answer(&frame).ok().and_then(|r| subscription_id(&r)));
                    }
                    if let Some(line) = review_text(&frame, session_id) {
                        on_text(line);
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

    #[test]
    fn review_summaries_are_read_from_event_frames() {
        let frame = |kind: &str, session: &str, text: &str| {
            json!({ "jsonrpc": "2.0", "method": "event", "params": {
                "type": kind, "session_id": session, "payload": { "text": text } } })
        };
        assert_eq!(
            review_text(
                &frame(
                    "review.summary",
                    "s1",
                    "\u{1F4BE} Self-improvement review: Memory updated"
                ),
                "s1"
            ),
            Some("Memory updated".into())
        );
        assert_eq!(
            review_text(&frame("review.summary", "s1", "  Skill 'x' created "), "s1"),
            Some("Skill 'x' created".into())
        );
        // Another session, another kind, no text, and an answer are not summaries.
        assert_eq!(review_text(&frame("review.summary", "s2", "a"), "s1"), None);
        assert_eq!(review_text(&frame("message.delta", "s1", "a"), "s1"), None);
        assert_eq!(
            review_text(&frame("review.summary", "s1", " \u{1F4BE} "), "s1"),
            None
        );
        assert_eq!(review_text(&json!({ "id": 3, "result": {} }), "s1"), None);
        assert_eq!(
            review_text(
                &json!({ "id": 3, "params": { "type": "review.summary", "session_id": "s1",
                "payload": { "text": "a" } } }),
                "s1"
            ),
            None
        );
    }

    #[test]
    fn a_resume_answer_carries_the_subscription() {
        assert_eq!(
            subscription_id(&json!({ "subscription_id": "sub-1", "session_id": "s1" })),
            Some("sub-1".into())
        );
        assert_eq!(subscription_id(&json!({})), None);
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
