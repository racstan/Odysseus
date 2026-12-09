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

#[cfg(test)]
mod tests {
    use super::*;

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
