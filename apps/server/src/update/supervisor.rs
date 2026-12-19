//! The supervisor: `heem-server supervise` runs the server as a child, starts
//! it again after an update, and goes back to the version before when a new
//! one does not start.
//!
//! It talks to the server only through the files in [`super::layout`].

use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use tokio::process::{Child, Command};

use super::copies::copies_dir;
use super::layout::{
    PROGRAM_NAME, current_link, link_version, pending_path, point_link, previous_link, ready_path,
    rolled_back_path, version_dir, write_hand_off,
};

/// How long a new version has to become ready.
const READY_TIMEOUT: Duration = Duration::from_secs(30);
/// How many failed starts of a new version are allowed before going back.
const FAILURES_BEFORE_ROLLBACK: u32 = 3;
/// How long to wait before starting again after a failed start.
const RESTART_DELAY: Duration = Duration::from_millis(500);

/// What happened to a child that was just started.
enum Start {
    Ready,
    Exited,
    TimedOut,
}

/// Run the server until the supervisor itself is stopped. `server_arguments`
/// are given to every child as they are.
pub async fn supervise(data_dir: PathBuf, server_arguments: Vec<String>) -> Result<(), String> {
    let mut stop = stop_signal()?;
    let mut failures = 0u32;
    loop {
        let _ = std::fs::remove_file(ready_path(&data_dir));
        // The update this child is the first start of. An update the child
        // installs itself, before this loop sees it ready, is not this one.
        let pending_at_start = std::fs::read_to_string(pending_path(&data_dir)).ok();
        let mut child = spawn_child(&data_dir, &server_arguments)?;
        let started = tokio::select! {
            started = wait_until_ready(&mut child, &data_dir) => started,
            () = stop.recv() => return stop_child(child).await,
        };
        match started {
            Start::Ready => {
                if pending_at_start.is_some()
                    && std::fs::read_to_string(pending_path(&data_dir)).ok() == pending_at_start
                {
                    let _ = std::fs::remove_file(pending_path(&data_dir));
                }
                failures = 0;
                tokio::select! {
                    status = child.wait() => log_exit(status),
                    () = stop.recv() => return stop_child(child).await,
                }
            }
            Start::Exited | Start::TimedOut => {
                tracing::error!("the server did not become ready");
                if let Start::TimedOut = started {
                    let _ = child.kill().await;
                }
                if pending_path(&data_dir).exists() {
                    failures += 1;
                    if failures >= FAILURES_BEFORE_ROLLBACK {
                        match roll_back(&data_dir) {
                            Ok(()) => failures = 0,
                            Err(error) => tracing::error!("cannot go back: {error}"),
                        }
                    }
                }
            }
        }
        tokio::select! {
            () = tokio::time::sleep(RESTART_DELAY) => {}
            () = stop.recv() => return Ok(()),
        }
    }
}

/// A termination request: Ctrl-C or the service manager's stop.
struct StopSignal {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
}

impl StopSignal {
    async fn recv(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
    }
}

fn stop_signal() -> Result<StopSignal, String> {
    use tokio::signal::unix::{SignalKind, signal};
    let make = |kind| signal(kind).map_err(|e| format!("cannot listen for a stop signal: {e}"));
    Ok(StopSignal {
        interrupt: make(SignalKind::interrupt())?,
        terminate: make(SignalKind::terminate())?,
    })
}

async fn stop_child(mut child: Child) -> Result<(), String> {
    let _ = child.kill().await;
    Ok(())
}

fn log_exit(status: std::io::Result<ExitStatus>) {
    match status {
        Ok(status) => tracing::info!("the server stopped: {status}"),
        Err(error) => tracing::error!("cannot wait for the server: {error}"),
    }
}

/// The program to run: the `current` version, or this program itself.
fn program_to_run(data_dir: &Path) -> Result<PathBuf, String> {
    if let Some(version) = link_version(&current_link(data_dir)) {
        let program = version_dir(data_dir, &version).join(PROGRAM_NAME);
        if program.is_file() {
            return Ok(program);
        }
    }
    std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))
}

fn spawn_child(data_dir: &Path, server_arguments: &[String]) -> Result<Child, String> {
    let program = program_to_run(data_dir)?;
    tracing::info!("starting {}", program.display());
    let mut command = Command::new(&program);
    command.args(server_arguments).env("HEEM_SUPERVISED", "1");
    if let Some(version) = link_version(&current_link(data_dir)) {
        let admin = version_dir(data_dir, &version).join("admin");
        if admin.is_dir() {
            command.env("HEEM_ADMIN_DIR", admin);
        }
    }
    command
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", program.display()))
}

async fn wait_until_ready(child: &mut Child, data_dir: &Path) -> Start {
    let ready = ready_path(data_dir);
    let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
    loop {
        if ready.exists() {
            return Start::Ready;
        }
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            // It may have written the file just before it stopped.
            return if ready.exists() {
                Start::Ready
            } else {
                Start::Exited
            };
        }
        if tokio::time::Instant::now() >= deadline {
            return Start::TimedOut;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Go back to the version before: point `current` at `previous`, put the
/// database copy made before the update in place, and leave a note for the
/// server to tell the admins.
fn roll_back(data_dir: &Path) -> Result<(), String> {
    let pending = std::fs::read_to_string(pending_path(data_dir))
        .map_err(|e| format!("cannot read the pending update: {e}"))?;
    let mut lines = pending.lines();
    let failed_version = lines.next().unwrap_or_default().to_owned();
    let copy_name = lines.next().unwrap_or_default().to_owned();
    // Only a plain file name: the file is read from the copies folder.
    if copy_name.is_empty() || Path::new(&copy_name).file_name() != Some(copy_name.as_ref()) {
        return Err(format!("the pending update names no copy: {copy_name:?}"));
    }
    let copy = copies_dir(data_dir).join(&copy_name);
    let database = data_dir.join("heem.db");
    let restoring = data_dir.join("heem.db.restoring");
    std::fs::copy(&copy, &restoring)
        .and_then(|_| std::fs::rename(&restoring, &database))
        .map_err(|e| format!("cannot restore {}: {e}", copy.display()))?;
    for sidecar in ["heem.db-wal", "heem.db-shm"] {
        let _ = std::fs::remove_file(data_dir.join(sidecar));
    }
    match link_version(&previous_link(data_dir)) {
        Some(previous) => {
            point_link(data_dir, &current_link(data_dir), &previous).map_err(|e| e.to_string())?
        }
        None => {
            // Nothing before: run this program itself.
            let _ = std::fs::remove_file(current_link(data_dir));
        }
    }
    write_hand_off(&rolled_back_path(data_dir), &failed_version).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(pending_path(data_dir));
    tracing::warn!("{failed_version} did not start: went back to the version before");
    Ok(())
}
