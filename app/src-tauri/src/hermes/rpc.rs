//! JSON-RPC 2.0 over a child process's stdio, one JSON object per line. This is the only place
//! that touches the `hermes-acp` process.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};

/// How many stderr lines are kept for the failure message.
const STDERR_KEEP: usize = 50;

/// A JSON-RPC failure.
#[derive(Clone, Debug, PartialEq)]
pub enum RpcError {
    /// The agent answered with an error object.
    Remote {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    /// The process ended before answering.
    Closed,
    /// No answer within the call's time (`timeout_for`).
    Timeout,
}

impl RpcError {
    pub fn message(&self) -> String {
        match self {
            RpcError::Remote { message, data, .. } => {
                let details = data
                    .as_ref()
                    .and_then(|d| d.get("details"))
                    .and_then(Value::as_str);
                match details {
                    Some(d) if !message.contains(d) => format!("{message}: {d}"),
                    _ => message.clone(),
                }
            }
            RpcError::Closed => "Hermes stopped".into(),
            RpcError::Timeout => "Hermes took too long to answer".into(),
        }
    }
}

/// A message from the agent that is not an answer to a call.
#[derive(Debug)]
pub enum Incoming {
    Notification {
        method: String,
        params: Value,
    },
    /// The agent asks us something. Its `id` is kept exactly as received (Hermes starts at 0).
    Request {
        id: Value,
        method: String,
        params: Value,
    },
}

/// Called in order for every `Incoming`, on the reader task: keep it quick and never block. For a
/// request, `Some(answer)` is sent at once; `None` means the answer comes later (`respond`).
pub type Handler = Box<dyn Fn(Incoming) -> Option<Result<Value, (i64, String)>> + Send + Sync>;

type Pending = Mutex<HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>>;

pub struct Rpc {
    lines: Mutex<Option<mpsc::UnboundedSender<String>>>,
    pending: Pending,
    next_id: AtomicU64,
    closed: watch::Sender<bool>,
    kill: Mutex<Option<oneshot::Sender<()>>>,
    stderr_tail: Mutex<VecDeque<String>>,
}

/// How long an ACP call may wait for its answer. No limit for `initialize` (a new Hermes home's
/// first one builds Python and takes minutes) and `session/prompt` (a reply, or a steer, takes as
/// long as it takes); opening a thread can mount a long one; the rest are quick.
fn timeout_for(method: &str) -> Option<Duration> {
    match method {
        "initialize" | "session/prompt" => None,
        "session/new" | "session/resume" | "session/load" => Some(Duration::from_secs(120)),
        _ => Some(Duration::from_secs(30)),
    }
}

/// Waits for call `id`'s answer on `rx`, at most `wait`. A call that times out gives up its
/// pending slot, so a late answer is dropped.
async fn await_answer(
    pending: &Pending,
    id: u64,
    rx: oneshot::Receiver<Result<Value, RpcError>>,
    wait: Option<Duration>,
) -> Result<Value, RpcError> {
    let Some(wait) = wait else {
        return rx.await.unwrap_or(Err(RpcError::Closed));
    };
    match tokio::time::timeout(wait, rx).await {
        Ok(answer) => answer.unwrap_or(Err(RpcError::Closed)),
        Err(_) => {
            pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            Err(RpcError::Timeout)
        }
    }
}

fn is_secret_word(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
    w.starts_with("sk-")
        || w.starts_with("ghp_")
        || (w.len() >= 32
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

fn is_secret_name(word: &str) -> bool {
    let w = word.to_ascii_lowercase();
    ["key", "token", "secret", "password", "authorization"]
        .iter()
        .any(|n| w.contains(n))
}

/// A stderr line with anything that looks like a key or token hidden.
pub fn redact(line: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut hide_next = false;
    for word in line.split_whitespace() {
        let word_out = if let Some((name, _)) = word.split_once('=') {
            if is_secret_name(name) {
                format!("{name}=***")
            } else if is_secret_word(word) {
                "***".into()
            } else {
                word.to_string()
            }
        } else if hide_next || is_secret_word(word) {
            "***".into()
        } else {
            word.to_string()
        };
        hide_next = word.eq_ignore_ascii_case("bearer")
            || (is_secret_name(word) && (word.ends_with(':') || word.ends_with("\":")));
        out.push(word_out);
    }
    out.join(" ")
}

impl Rpc {
    /// Starts `program` with `HERMES_HOME=home` in `cwd` and begins reading it. Hermes's gateway
    /// daemon must outlive `hermes-acp`, so the child is not put in a job object.
    pub async fn spawn(
        program: &Path,
        home: &Path,
        cwd: &Path,
        handler: Handler,
    ) -> std::io::Result<Arc<Rpc>> {
        let mut command = Command::new(program);
        command
            .env("HERMES_HOME", home)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = command.spawn()?;
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let stderr = child.stderr.take().expect("piped");

        let (line_tx, mut line_rx) = mpsc::unbounded_channel::<String>();
        let (kill_tx, kill_rx) = oneshot::channel();
        let rpc = Arc::new(Rpc {
            lines: Mutex::new(Some(line_tx)),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            closed: watch::channel(false).0,
            kill: Mutex::new(Some(kill_tx)),
            stderr_tail: Mutex::new(VecDeque::new()),
        });

        // Writer: ends (and so closes the child's stdin) when the sender is dropped.
        tauri::async_runtime::spawn(async move {
            let mut stdin = stdin;
            while let Some(line) = line_rx.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err()
                    || stdin.write_all(b"\n").await.is_err()
                    || stdin.flush().await.is_err()
                {
                    break;
                }
            }
        });

        // Reader: answers go to their callers, everything else to the handler, in order.
        let reader = rpc.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(&line) {
                    Ok(value) => reader.dispatch(value, &handler),
                    Err(_) => reader.push_stderr(format!("(unreadable stdout line) {line}")),
                }
            }
            reader.fail_pending();
        });

        let errors = rpc.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                errors.push_stderr(redact(&line));
            }
        });

        // Owner of the child: waits for it, or kills it on request.
        let owner = rpc.clone();
        tauri::async_runtime::spawn(async move {
            let mut kill_rx = kill_rx;
            tokio::select! {
                _ = child.wait() => {}
                killed = &mut kill_rx => {
                    if killed.is_ok() {
                        let _ = child.kill().await;
                    } else {
                        let _ = child.wait().await;
                    }
                }
            }
            owner.fail_pending();
            owner.closed.send_replace(true);
        });
        Ok(rpc)
    }

    fn push_stderr(&self, line: String) {
        crate::eventlog::record("stderr", &json!(line));
        let mut tail = self.stderr_tail.lock().unwrap_or_else(|e| e.into_inner());
        if tail.len() >= STDERR_KEEP {
            tail.pop_front();
        }
        tail.push_back(line);
    }

    fn fail_pending(&self) {
        let pending: Vec<_> = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
            .collect();
        for (_, tx) in pending {
            let _ = tx.send(Err(RpcError::Closed));
        }
    }

    fn dispatch(&self, value: Value, handler: &Handler) {
        crate::eventlog::record("acp_in", &value);
        let method = value.get("method").and_then(Value::as_str);
        let id = value.get("id").filter(|i| !i.is_null());
        match (method, id) {
            (Some(method), Some(id)) => {
                let incoming = Incoming::Request {
                    id: id.clone(),
                    method: method.to_string(),
                    params: value.get("params").cloned().unwrap_or(Value::Null),
                };
                match handler(incoming) {
                    Some(Ok(result)) => self.respond(id.clone(), result),
                    Some(Err((code, message))) => self.send(json!({
                        "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message }
                    })),
                    None => {}
                }
            }
            (Some(method), None) => {
                handler(Incoming::Notification {
                    method: method.to_string(),
                    params: value.get("params").cloned().unwrap_or(Value::Null),
                });
            }
            (None, Some(id)) => {
                let Some(id) = id.as_u64() else { return };
                let Some(tx) = self
                    .pending
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&id)
                else {
                    return;
                };
                let answer = match value.get("error") {
                    Some(error) => Err(RpcError::Remote {
                        code: error.get("code").and_then(Value::as_i64).unwrap_or(-32603),
                        message: error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("error")
                            .to_string(),
                        data: error.get("data").cloned(),
                    }),
                    None => Ok(value.get("result").cloned().unwrap_or(Value::Null)),
                };
                let _ = tx.send(answer);
            }
            (None, None) => {}
        }
    }

    fn send(&self, value: Value) {
        crate::eventlog::record("acp_out", &value);
        if let Some(tx) = self
            .lines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let _ = tx.send(value.to_string());
        }
    }

    /// Calls a method and waits for its answer, as long as `timeout_for` allows.
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);
        if *self.closed.borrow() {
            self.fail_pending();
        } else {
            self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        }
        await_answer(&self.pending, id, rx, timeout_for(method)).await
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    /// Answers a request from the agent, with the id exactly as it came.
    pub fn respond(&self, id: Value, result: Value) {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    /// Resolves when the process has exited.
    pub async fn wait_closed(&self) {
        let mut rx = self.closed.subscribe();
        let _ = rx.wait_for(|closed| *closed).await;
    }

    /// The last stderr lines (redacted), oldest first.
    pub fn stderr_tail(&self) -> String {
        let tail = self.stderr_tail.lock().unwrap_or_else(|e| e.into_inner());
        tail.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    /// Closes the child's stdin so it can finish, waits up to `grace`, then kills it. Only the
    /// child itself: Hermes's gateway daemon is not ours to stop.
    pub async fn shutdown(&self, grace: Duration) {
        drop(self.lines.lock().unwrap_or_else(|e| e.into_inner()).take());
        if tokio::time::timeout(grace, self.wait_closed())
            .await
            .is_err()
        {
            if let Some(kill) = self.kill.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = kill.send(());
            }
            let _ = tokio::time::timeout(Duration::from_secs(2), self.wait_closed()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_hidden_in_stderr_lines() {
        assert_eq!(
            redact("OPENAI_API_KEY=sk-abc123 loaded"),
            "OPENAI_API_KEY=*** loaded"
        );
        assert_eq!(
            redact("Authorization: Bearer abcdef"),
            "Authorization: *** ***"
        );
        assert_eq!(redact("using sk-proj-12345 now"), "using *** now");
        assert_eq!(
            redact("token 0123456789abcdef0123456789abcdef01 ok"),
            "token *** ok"
        );
        assert_eq!(
            redact("starting gateway on port 8080"),
            "starting gateway on port 8080"
        );
    }

    #[test]
    fn rpc_errors_carry_their_details() {
        let e = RpcError::Remote {
            code: -32603,
            message: "Internal error".into(),
            data: Some(json!({ "details": "admitted_turn_failed" })),
        };
        assert_eq!(e.message(), "Internal error: admitted_turn_failed");
        assert_eq!(RpcError::Closed.message(), "Hermes stopped");
    }

    #[test]
    fn only_initialize_and_prompts_wait_without_limit() {
        assert_eq!(timeout_for("initialize"), None);
        assert_eq!(timeout_for("session/prompt"), None);
        assert_eq!(
            timeout_for("session/resume"),
            Some(Duration::from_secs(120))
        );
        assert_eq!(timeout_for("session/list"), Some(Duration::from_secs(30)));
        assert_eq!(
            timeout_for("session/set_config_option"),
            Some(Duration::from_secs(30))
        );
    }

    #[tokio::test]
    async fn a_timed_out_call_gives_up_its_slot() {
        let pending: Pending = Mutex::new(HashMap::new());
        let (tx, rx) = oneshot::channel();
        pending.lock().unwrap().insert(7, tx);
        let answer = await_answer(&pending, 7, rx, Some(Duration::from_millis(20))).await;
        assert!(matches!(answer, Err(RpcError::Timeout)));
        assert!(pending.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_answer_in_time_is_returned() {
        let pending: Pending = Mutex::new(HashMap::new());
        let (tx, rx) = oneshot::channel();
        tx.send(Ok(json!(1))).unwrap();
        let answer = await_answer(&pending, 7, rx, Some(Duration::from_secs(30))).await;
        assert_eq!(answer.ok(), Some(json!(1)));
    }
}
