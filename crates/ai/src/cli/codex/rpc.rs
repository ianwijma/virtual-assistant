//! One running `codex app-server` process and its JSON-RPC lines. This
//! file starts, talks to and ends the process; it keeps no conversation.
//!
//! A message is one JSON object on one line. A reply is matched to its
//! request by id. A notification is passed to whoever listens to its
//! thread. A request from the server (an approval, a question to a
//! person) is refused: Codex runs without approvals, and nothing here can
//! answer it. When the process ends, every waiting request fails and every
//! listener's channel closes, so each ends exactly once.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use heem_core::ports::PortError;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};

/// How long a request may wait for its reply.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The code of a JSON-RPC error that says the method is not served.
const METHOD_NOT_FOUND: i64 = -32601;

/// A notification of the server.
#[derive(Debug)]
pub(super) struct Notification {
    pub method: String,
    pub params: Value,
}

type Reply = Result<Value, String>;

#[derive(Default)]
struct Routes {
    next_request_id: u64,
    waiting: HashMap<u64, oneshot::Sender<Reply>>,
    listeners: HashMap<String, mpsc::UnboundedSender<Notification>>,
}

/// A running app-server process.
pub(super) struct Rpc {
    lines_out: mpsc::UnboundedSender<String>,
    routes: Mutex<Routes>,
    alive: AtomicBool,
    kill: Mutex<Option<oneshot::Sender<()>>>,
    exit: watch::Sender<bool>,
}

impl Rpc {
    /// Start the process. `home_dir` becomes its `CODEX_HOME` when it is not
    /// empty.
    pub(super) fn start(
        binary_path: &Path,
        home_dir: &Path,
    ) -> Result<std::sync::Arc<Self>, PortError> {
        let mut command = Command::new(binary_path);
        command
            .args(["app-server", "--stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if !home_dir.as_os_str().is_empty() {
            command.env("CODEX_HOME", home_dir);
        }
        let mut child = command
            .spawn()
            .map_err(|error| PortError::unavailable(format!("Codex did not start: {error}")))?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(PortError::unavailable("Codex gave no input or output"));
        };

        let (lines_out, mut lines_in) = mpsc::unbounded_channel::<String>();
        let (kill_tx, kill_rx) = oneshot::channel();
        let (exit, _) = watch::channel(false);
        let rpc = std::sync::Arc::new(Self {
            lines_out,
            routes: Mutex::new(Routes::default()),
            alive: AtomicBool::new(true),
            kill: Mutex::new(Some(kill_tx)),
            exit,
        });

        tokio::spawn(async move {
            while let Some(line) = lines_in.recv().await {
                let written = async {
                    stdin.write_all(line.as_bytes()).await?;
                    stdin.write_all(b"\n").await?;
                    stdin.flush().await
                }
                .await;
                if written.is_err() {
                    break;
                }
            }
        });

        let reader = rpc.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                reader.handle_line(&line);
            }
            reader.mark_dead();
        });

        // The one owner of the child: it ends it on request, or notices
        // that it ended.
        let owner = rpc.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = child.wait() => {}
                _ = kill_rx => {
                    let _ = child.kill().await;
                }
            }
            owner.mark_dead();
        });
        Ok(rpc)
    }

    /// Whether the process still runs.
    pub(super) fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// Resolves when the process has ended.
    pub(super) async fn exited(&self) {
        let mut exit = self.exit.subscribe();
        let _ = exit.wait_for(|ended| *ended).await;
    }

    /// End the process. It is marked dead at once.
    pub(super) fn kill(&self) {
        if let Some(kill) = self.kill.lock().unwrap().take() {
            let _ = kill.send(());
        }
        self.mark_dead();
    }

    /// The process is gone: fail what waits and close what listens.
    fn mark_dead(&self) {
        self.alive.store(false, Ordering::SeqCst);
        let mut routes = self.routes.lock().unwrap();
        routes.waiting.clear();
        routes.listeners.clear();
        drop(routes);
        self.exit.send_replace(true);
    }

    /// Listen to the notifications of one thread.
    pub(super) fn listen(
        &self,
        thread_id: &str,
    ) -> Result<mpsc::UnboundedReceiver<Notification>, PortError> {
        let mut routes = self.routes.lock().unwrap();
        if !self.is_alive() {
            return Err(PortError::unavailable("Codex stopped"));
        }
        let (tx, rx) = mpsc::unbounded_channel();
        routes.listeners.insert(thread_id.to_string(), tx);
        Ok(rx)
    }

    /// Stop listening to a thread.
    pub(super) fn stop_listening(&self, thread_id: &str) {
        self.routes.lock().unwrap().listeners.remove(thread_id);
    }

    /// Send a request and wait for its reply.
    pub(super) async fn request(
        &self,
        method: &str,
        params: impl Serialize,
    ) -> Result<Value, PortError> {
        let params = serde_json::to_value(params)
            .map_err(|error| PortError::other(format!("bad request: {error}")))?;
        let (reply_tx, reply_rx) = oneshot::channel();
        let id = {
            let mut routes = self.routes.lock().unwrap();
            if !self.is_alive() {
                return Err(PortError::unavailable("Codex stopped"));
            }
            routes.next_request_id += 1;
            let id = routes.next_request_id;
            routes.waiting.insert(id, reply_tx);
            id
        };
        self.send(&json!({"id": id, "method": method, "params": params}));
        let outcome = tokio::time::timeout(REQUEST_TIMEOUT, reply_rx).await;
        match outcome {
            Ok(Ok(Ok(result))) => Ok(result),
            Ok(Ok(Err(message))) => Err(PortError::other(format!(
                "Codex refused {method}: {message}"
            ))),
            Ok(Err(_)) => Err(PortError::unavailable("Codex stopped")),
            Err(_) => {
                self.routes.lock().unwrap().waiting.remove(&id);
                Err(PortError::unavailable(format!(
                    "Codex did not answer {method}"
                )))
            }
        }
    }

    /// Send a notification, which has no reply.
    pub(super) fn notify(&self, method: &str) {
        self.send(&json!({"method": method}));
    }

    fn send(&self, message: &Value) {
        let _ = self.lines_out.send(message.to_string());
    }

    fn handle_line(&self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let method = message.get("method").and_then(Value::as_str);
        match (message.get("id"), method) {
            // A request of the server. Nothing here can answer it.
            (Some(id), Some(_)) => self.send(&json!({
                "id": id,
                "error": {"code": METHOD_NOT_FOUND, "message": "not supported by this client"},
            })),
            (Some(id), None) => {
                let Some(id) = id.as_u64() else {
                    return;
                };
                let reply = match message.get("error") {
                    Some(error) => Err(error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown error")
                        .to_string()),
                    None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                };
                if let Some(waiting) = self.routes.lock().unwrap().waiting.remove(&id) {
                    let _ = waiting.send(reply);
                }
            }
            (None, Some(method)) => {
                let params = message.get("params").cloned().unwrap_or(Value::Null);
                let Some(thread_id) = params.get("threadId").and_then(Value::as_str) else {
                    return;
                };
                if let Some(listener) = self.routes.lock().unwrap().listeners.get(thread_id) {
                    let _ = listener.send(Notification {
                        method: method.to_string(),
                        params,
                    });
                }
            }
            (None, None) => {}
        }
    }
}
