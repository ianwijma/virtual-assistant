//! One running `codex app-server` process and its JSON-RPC lines. This
//! file starts, talks to and ends the process; it keeps no conversation.
//!
//! One task owns the child. It alone reads the output, hands lines to the
//! input, waits on the child and holds the routes: the requests that wait
//! for a reply and the threads that are listened to. Callers talk to it
//! over a channel. A line is written by a writer of its own, with a
//! deadline, so a slow write never stops the task from reading.
//!
//! A message is one JSON object on one line. A reply is matched to its
//! request by id. A notification is passed to whoever listens to its
//! thread. A request from the server for an approval of Codex's own tools
//! (a command, a file change, more permissions) is denied; any other is
//! refused. See `wire::answer_to_server_request`.
//!
//! Each listened thread has its own silence deadline: only a line about
//! that thread moves it on, so a busy conversation does not keep a hung
//! turn of another alive.
//!
//! When the child ends, or stops reading its input, what it wrote is read
//! to the end first, for a bounded time, and only then is it killed. Then
//! it is reaped, and only then does every waiting request fail and every
//! listener's channel close, so each ends exactly once and a new process
//! starts only after the old one is gone. A request that failed says
//! whether its line may have reached the process (see `RequestFailure`).

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::PortError;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use super::wire;

/// How long a request may wait for its reply.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long one line may take to be written to the process.
const WRITE_LIMIT: Duration = Duration::from_secs(10);
/// How long the output is still read after the child has ended, for the
/// lines it wrote just before.
const DRAIN_LIMIT: Duration = Duration::from_secs(2);
/// Why a process ended, when nothing more is known.
const STOPPED: &str = "Codex stopped";

/// The code of a JSON-RPC error that says the method is not served.
const METHOD_NOT_FOUND: i64 = -32601;

/// A notification of the server.
#[derive(Debug)]
pub(super) struct Notification {
    pub method: String,
    pub params: Value,
}

/// Why a request that was handed to the process got no usable reply.
enum Failure {
    /// The process answered with an error.
    Refused(String),
    /// The process ended before it answered.
    Lost,
}

type Reply = Result<Value, Failure>;

/// Why a request failed, and whether the process may have acted on it.
pub(super) enum RequestFailure {
    /// It was never handed to the process, so the process did not see it.
    NotSent(PortError),
    /// The process answered with an error.
    Refused(PortError),
    /// No answer came: the process may have acted on it.
    Unknown(PortError),
}

impl RequestFailure {
    pub(super) fn into_error(self) -> PortError {
        match self {
            Self::NotSent(error) | Self::Refused(error) | Self::Unknown(error) => error,
        }
    }
}

/// What a caller asks of the task that owns the child.
enum Order {
    Request {
        id: u64,
        line: String,
        reply: oneshot::Sender<Reply>,
    },
    /// The request timed out: its reply is no longer awaited.
    Forget(u64),
    Notify(String),
    Listen {
        thread_id: String,
        sender: mpsc::UnboundedSender<Notification>,
    },
    StopListening(String),
    Close,
}

/// How a process is started.
pub(super) struct Launch<'a> {
    pub binary_path: &'a Path,
    /// Becomes its `CODEX_HOME` when it is not empty.
    pub home_dir: &'a Path,
    /// The empty folder it runs in.
    pub work_dir: &'a Path,
    /// The longest the process may stay silent while a thread is listened
    /// to, that is while a turn runs. After that it is ended.
    pub silence_limit: Duration,
}

/// A running app-server process.
pub(super) struct Rpc {
    orders: mpsc::UnboundedSender<Order>,
    next_request_id: AtomicU64,
    ending: Arc<Mutex<Option<&'static str>>>,
    reaped: watch::Receiver<bool>,
}

impl Rpc {
    /// Start the process and the task that owns it.
    pub(super) fn start(launch: Launch<'_>) -> Result<Arc<Self>, PortError> {
        std::fs::create_dir_all(launch.work_dir).map_err(|error| {
            PortError::other(format!("cannot make Codex's working folder: {error}"))
        })?;
        let mut command = Command::new(launch.binary_path);
        command
            .args(["app-server", "--stdio"])
            .current_dir(launch.work_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if !launch.home_dir.as_os_str().is_empty() {
            command.env("CODEX_HOME", launch.home_dir);
        }
        let mut child = command
            .spawn()
            .map_err(|error| PortError::unavailable(format!("Codex did not start: {error}")))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(PortError::unavailable("Codex gave no input or output"));
        };
        let (orders, order_receiver) = mpsc::unbounded_channel();
        let ending = Arc::new(Mutex::new(None));
        let (reaped_sender, reaped) = watch::channel(false);
        tokio::spawn(own_child(Owned {
            child,
            stdin,
            stdout,
            orders: order_receiver,
            silence_limit: launch.silence_limit,
            ending: ending.clone(),
            reaped: reaped_sender,
        }));
        Ok(Arc::new(Self {
            orders,
            next_request_id: AtomicU64::new(1),
            ending,
            reaped,
        }))
    }

    /// Whether the process still takes work. One that does not is ending,
    /// or was reaped.
    pub(super) fn is_alive(&self) -> bool {
        !self.orders.is_closed()
    }

    /// Resolves when the child has ended and was reaped.
    pub(super) async fn reaped(&self) {
        let mut reaped = self.reaped.clone();
        // An error means the task is gone, which it is only once reaped.
        let _ = reaped.wait_for(|done| *done).await;
    }

    /// Why the process ended.
    pub(super) fn ending(&self) -> String {
        self.ending.lock().unwrap().unwrap_or(STOPPED).to_string()
    }

    /// End the process. It takes no more work at once, and is reaped soon
    /// after.
    pub(super) fn kill(&self) {
        let _ = self.orders.send(Order::Close);
    }

    /// Listen to the notifications of one thread.
    pub(super) fn listen(
        &self,
        thread_id: &str,
    ) -> Result<mpsc::UnboundedReceiver<Notification>, PortError> {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.orders
            .send(Order::Listen {
                thread_id: thread_id.to_string(),
                sender,
            })
            .map_err(|_| PortError::unavailable(STOPPED))?;
        Ok(receiver)
    }

    /// Stop listening to a thread.
    pub(super) fn stop_listening(&self, thread_id: &str) {
        let _ = self
            .orders
            .send(Order::StopListening(thread_id.to_string()));
    }

    /// Send a request and wait for its reply.
    pub(super) async fn request(
        &self,
        method: &str,
        params: impl Serialize,
    ) -> Result<Value, PortError> {
        self.try_request(method, params)
            .await
            .map_err(RequestFailure::into_error)
    }

    /// Send a request and wait for its reply, and say on failure whether
    /// the process may have acted on it.
    pub(super) async fn try_request(
        &self,
        method: &str,
        params: impl Serialize,
    ) -> Result<Value, RequestFailure> {
        let params = serde_json::to_value(params).map_err(|error| {
            RequestFailure::NotSent(PortError::other(format!("bad request: {error}")))
        })?;
        let id = self.next_request_id.fetch_add(1, Ordering::SeqCst);
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        let (reply, answer) = oneshot::channel();
        self.orders
            .send(Order::Request { id, line, reply })
            .map_err(|_| RequestFailure::NotSent(PortError::unavailable(STOPPED)))?;
        match tokio::time::timeout(REQUEST_TIMEOUT, answer).await {
            Ok(Ok(Ok(result))) => Ok(result),
            Ok(Ok(Err(Failure::Refused(message)))) => Err(RequestFailure::Refused(
                PortError::other(format!("Codex refused {method}: {message}")),
            )),
            Ok(Ok(Err(Failure::Lost))) => Err(RequestFailure::Unknown(PortError::unavailable(
                self.ending(),
            ))),
            // The order was dropped before the task took it: its line was
            // never written.
            Ok(Err(_)) => Err(RequestFailure::NotSent(PortError::unavailable(
                self.ending(),
            ))),
            Err(_) => {
                let _ = self.orders.send(Order::Forget(id));
                Err(RequestFailure::Unknown(PortError::unavailable(format!(
                    "Codex did not answer {method}"
                ))))
            }
        }
    }

    /// Send a notification, which has no reply.
    pub(super) fn notify(&self, method: &str) {
        let _ = self
            .orders
            .send(Order::Notify(json!({"method": method}).to_string()));
    }
}

/// All that the owning task holds.
struct Owned {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    orders: mpsc::UnboundedReceiver<Order>,
    silence_limit: Duration,
    ending: Arc<Mutex<Option<&'static str>>>,
    reaped: watch::Sender<bool>,
}

/// Who waits for what the process says.
#[derive(Default)]
struct Routes {
    waiting: HashMap<u64, oneshot::Sender<Reply>>,
    listeners: HashMap<String, Listener>,
}

/// A thread that is listened to, while its turn runs.
struct Listener {
    sender: mpsc::UnboundedSender<Notification>,
    /// When the process last said something about this thread.
    last_heard: Instant,
}

/// Why the task stopped taking work.
enum Ending {
    /// The child ended, its output did, or it stopped reading its input:
    /// what it wrote is still read, for this reason.
    Stopped(&'static str),
    /// We end it, for this reason.
    Kill(&'static str),
}

/// Own the child until it is reaped.
async fn own_child(owned: Owned) {
    let Owned {
        mut child,
        stdin,
        stdout,
        mut orders,
        silence_limit,
        ending,
        reaped,
    } = owned;
    let (lines_out, lines_in) = mpsc::unbounded_channel::<String>();
    let mut writer = tokio::spawn(write_lines(stdin, lines_in));
    let mut output = BufReader::new(stdout).lines();
    let mut routes = Routes::default();
    let end = loop {
        // Silence counts only while a turn runs, that is while a thread is
        // listened to, and for each thread on its own.
        let silence_deadline = routes
            .listeners
            .values()
            .map(|listener| listener.last_heard + silence_limit)
            .min();
        tokio::select! {
            // Output first, so a line is read before the end it comes with.
            biased;
            line = output.next_line() => match line {
                Ok(Some(line)) => routes.handle_line(&line, &lines_out),
                _ => break Ending::Stopped(STOPPED),
            },
            _ = child.wait() => break Ending::Stopped(STOPPED),
            _ = &mut writer => break Ending::Stopped("Codex stopped reading its input"),
            order = orders.recv() => match order {
                Some(Order::Request { id, line, reply }) => {
                    routes.waiting.insert(id, reply);
                    let _ = lines_out.send(line);
                }
                Some(Order::Forget(id)) => {
                    routes.waiting.remove(&id);
                }
                Some(Order::Notify(line)) => {
                    let _ = lines_out.send(line);
                }
                Some(Order::Listen { thread_id, sender }) => {
                    routes.listeners.insert(
                        thread_id,
                        Listener {
                            sender,
                            last_heard: Instant::now(),
                        },
                    );
                }
                Some(Order::StopListening(thread_id)) => {
                    routes.listeners.remove(&thread_id);
                }
                Some(Order::Close) | None => break Ending::Kill("Codex was closed"),
            },
            () = sleep_until(silence_deadline) => break Ending::Kill("Codex went silent"),
        }
    };
    // No more work. Orders still queued are dropped, which fails them.
    orders.close();
    drop(orders);
    writer.abort();
    let reason = match end {
        Ending::Stopped(reason) => {
            // Read what the child wrote, such as the end of a turn, before
            // it is killed: a child that stopped reading may still be
            // writing. Bounded, as it may never close its output.
            let _ = tokio::time::timeout(DRAIN_LIMIT, async {
                while let Ok(Some(line)) = output.next_line().await {
                    routes.handle_line(&line, &lines_out);
                }
            })
            .await;
            reason
        }
        Ending::Kill(reason) => reason,
    };
    let _ = child.start_kill();
    let _ = child.wait().await;
    // The reason is set before the routes close, so a listener that sees
    // its channel close can read it.
    *ending.lock().unwrap() = Some(reason);
    // A request still waiting was handed to the process: it may have acted
    // on it.
    for (_, waiting) in routes.waiting.drain() {
        let _ = waiting.send(Err(Failure::Lost));
    }
    drop(routes);
    let _ = reaped.send(true);
}

/// Wait until the deadline, or for ever when there is none.
async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// Write the lines to the process, one at a time. Returns when a write
/// fails or misses its deadline.
async fn write_lines(mut stdin: ChildStdin, mut lines: mpsc::UnboundedReceiver<String>) {
    while let Some(line) = lines.recv().await {
        let write = async {
            stdin.write_all(line.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await
        };
        if !matches!(tokio::time::timeout(WRITE_LIMIT, write).await, Ok(Ok(()))) {
            return;
        }
    }
    // The task let go of the input: it is ending anyway.
    std::future::pending::<()>().await;
}

impl Routes {
    fn handle_line(&mut self, line: &str, lines_out: &mpsc::UnboundedSender<String>) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let method = message.get("method").and_then(Value::as_str);
        // A line about a thread moves that thread's silence deadline on.
        if let Some(listener) = message
            .get("params")
            .and_then(|params| params.get("threadId"))
            .and_then(Value::as_str)
            .and_then(|thread_id| self.listeners.get_mut(thread_id))
        {
            listener.last_heard = Instant::now();
        }
        match (message.get("id"), method) {
            // A request of the server: an approval of Codex's own tools is
            // denied, anything else is refused.
            (Some(id), Some(method)) => {
                let answer = match wire::answer_to_server_request(method) {
                    Some(result) => json!({"id": id, "result": result}),
                    None => json!({
                        "id": id,
                        "error": {"code": METHOD_NOT_FOUND, "message": "not supported by this client"},
                    }),
                };
                let _ = lines_out.send(answer.to_string());
            }
            (Some(id), None) => {
                let Some(id) = id.as_u64() else {
                    return;
                };
                let reply = match message.get("error") {
                    Some(error) => Err(Failure::Refused(
                        error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown error")
                            .to_string(),
                    )),
                    None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                };
                if let Some(waiting) = self.waiting.remove(&id) {
                    let _ = waiting.send(reply);
                }
            }
            (None, Some(method)) => {
                let params = message.get("params").cloned().unwrap_or(Value::Null);
                let Some(thread_id) = params.get("threadId").and_then(Value::as_str) else {
                    return;
                };
                if let Some(listener) = self.listeners.get(thread_id) {
                    let _ = listener.sender.send(Notification {
                        method: method.to_string(),
                        params,
                    });
                }
            }
            (None, None) => {}
        }
    }
}
