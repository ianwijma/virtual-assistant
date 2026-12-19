//! The supervisor: `heem-server supervise` runs the server as a child, starts
//! it again after an update, and goes back to the version before when a new
//! one does not start.
//!
//! It talks to the server only through the files in [`super::layout`].

use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use heem_protocol::ids::Timestamp;
use tokio::process::{Child, Command};

use super::copies::{copies_dir, copy_file_name};
use super::layout::{
    PROGRAM_NAME, PendingUpdate, UpdatePhase, committed_path, current_link, link_version,
    not_installed_path, pending_path, point_link, previous_link, ready_path, rolled_back_path,
    version_dir, write_hand_off,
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
        // Every start, the old server has stopped: finish what an accepted
        // update still needs (the database copy and the links).
        let pending_at_start = match reconcile(&data_dir) {
            Ok(pending) => pending,
            Err(error) => {
                tracing::error!("cannot prepare the update: {error}");
                tokio::select! {
                    () = tokio::time::sleep(RESTART_DELAY) => continue,
                    () = stop.recv() => return Ok(()),
                }
            }
        };
        // The version that has to report ready: the update's target.
        let expected = pending_at_start.as_ref().map(|p| p.target.clone());
        // A program that cannot start counts as a failed start.
        let (child, started) = match spawn_child(&data_dir, &server_arguments) {
            Ok(mut child) => {
                let started = tokio::select! {
                    started = wait_until_ready(&mut child, &data_dir, expected.as_deref()) => started,
                    () = stop.recv() => return stop_child(child).await,
                };
                (Some(child), started)
            }
            Err(error) => {
                tracing::error!("{error}");
                (None, Start::Exited)
            }
        };
        match (started, child) {
            (Start::Ready, Some(mut child)) => {
                // An update the child installs itself, after it is ready, is
                // not this one.
                if let Some(started_with) = &pending_at_start
                    && std::fs::read_to_string(pending_path(&data_dir)).ok()
                        == Some(started_with.to_text())
                {
                    // The candidate waits for `committed`, then serves. Written
                    // before `pending` goes, so a stop in between is retried.
                    match write_hand_off(&committed_path(&data_dir), &started_with.target) {
                        Ok(()) => {
                            let _ = std::fs::remove_file(pending_path(&data_dir));
                        }
                        Err(error) => tracing::error!("cannot commit the update: {error}"),
                    }
                }
                failures = 0;
                tokio::select! {
                    status = child.wait() => log_exit(status),
                    () = stop.recv() => return stop_child(child).await,
                }
            }
            (started, child) => {
                tracing::error!("the server did not become ready");
                if let (Start::TimedOut, Some(mut child)) = (started, child) {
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

/// The program to run: the `current` version, or this program itself when
/// there is no `current` link at all. A link to a version without a program is
/// an error, not a reason to run something else.
fn program_to_run(data_dir: &Path) -> Result<PathBuf, String> {
    if let Some(version) = link_version(&current_link(data_dir)) {
        let program = version_dir(data_dir, &version).join(PROGRAM_NAME);
        return if program.is_file() {
            Ok(program)
        } else {
            Err(format!("{} is not a program", program.display()))
        };
    }
    std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))
}

/// Bring an accepted update to the point where its program can start, from
/// whatever point an earlier run got to: make the database copy (the old server
/// has stopped, so nothing is written after it), then point `previous` at the
/// old version and `current` at the new one. Every step can be repeated.
fn reconcile(data_dir: &Path) -> Result<Option<PendingUpdate>, String> {
    let Ok(text) = std::fs::read_to_string(pending_path(data_dir)) else {
        return Ok(None);
    };
    let Some(mut pending) = PendingUpdate::parse(&text) else {
        tracing::warn!("the pending update is not readable: dropped");
        let _ = std::fs::remove_file(pending_path(data_dir));
        return Ok(None);
    };
    // A rollback that stopped half way is finished first, never switched
    // forward again.
    if pending.phase == UpdatePhase::RollingBack {
        roll_back(data_dir)?;
        return Ok(None);
    }
    if pending.copy_name.is_none() {
        match copy_database(data_dir, &pending.from) {
            Ok(name) => pending.copy_name = Some(name),
            Err(error) => {
                // Nothing is switched yet: give the update up and keep running
                // the old version. The version stays offerable.
                tracing::error!("{} is not installed: {error}", pending.target);
                // The note is best effort: the old version starts either way.
                if let Err(error) = write_hand_off(&not_installed_path(data_dir), &pending.target) {
                    tracing::warn!("cannot leave the not-installed note: {error}");
                }
                let _ = std::fs::remove_file(pending_path(data_dir));
                return Ok(None);
            }
        }
        write_hand_off(&pending_path(data_dir), &pending.to_text()).map_err(|e| e.to_string())?;
    }
    for (link, version) in [
        (previous_link(data_dir), &pending.from),
        (current_link(data_dir), &pending.target),
    ] {
        if link_version(&link).as_deref() != Some(version.as_str()) {
            point_link(data_dir, &link, version).map_err(|e| e.to_string())?;
        }
    }
    Ok(Some(pending))
}

/// Copy `heem.db` into the copies folder, named for `version`, which is the
/// version whose database it is. Returns the file name.
fn copy_database(data_dir: &Path, version: &str) -> Result<String, String> {
    let now = Timestamp(jiff::Timestamp::now().as_millisecond());
    let name = copy_file_name(version, now).map_err(|e| e.to_string())?;
    let folder = copies_dir(data_dir);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    let path = folder.join(&name);
    // A copy of an earlier try that stopped half way.
    let _ = std::fs::remove_file(&path);
    let target = path
        .to_str()
        .ok_or_else(|| "the copy's path is not text".to_owned())?;
    let database = rusqlite::Connection::open_with_flags(
        data_dir.join("heem.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .map_err(|e| format!("cannot open the database: {e}"))?;
    database
        .execute("VACUUM INTO ?1", [target])
        .map_err(|e| format!("cannot copy the database: {e}"))?;
    Ok(name)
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

/// Whether the server says it is ready, as the `expected` version when one is
/// given.
fn is_ready(data_dir: &Path, expected: Option<&str>) -> bool {
    match (std::fs::read_to_string(ready_path(data_dir)), expected) {
        (Ok(version), Some(expected)) => version.trim() == expected,
        (Ok(_), None) => true,
        (Err(_), _) => false,
    }
}

async fn wait_until_ready(child: &mut Child, data_dir: &Path, expected: Option<&str>) -> Start {
    let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
    loop {
        if is_ready(data_dir, expected) {
            return Start::Ready;
        }
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            // It may have written the file just before it stopped.
            return if is_ready(data_dir, expected) {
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

/// Go back to the version before: point `current` at the version that ran
/// before the update, put the database copy made before the update in place,
/// and leave a note for the server to tell the admins.
fn roll_back(data_dir: &Path) -> Result<(), String> {
    let pending = std::fs::read_to_string(pending_path(data_dir))
        .map_err(|e| format!("cannot read the pending update: {e}"))?;
    let mut pending = PendingUpdate::parse(&pending).ok_or("the pending update is not readable")?;
    // From here on every step can be repeated: a stop half way is finished at
    // the next start.
    if pending.phase != UpdatePhase::RollingBack {
        pending.phase = UpdatePhase::RollingBack;
        write_hand_off(&pending_path(data_dir), &pending.to_text()).map_err(|e| e.to_string())?;
    }
    let failed_version = pending.target;
    let copy_name = pending.copy_name.unwrap_or_default();
    // Only a plain file name: the file is read from the copies folder.
    if copy_name.is_empty() || Path::new(&copy_name).file_name() != Some(copy_name.as_ref()) {
        return Err(format!("the pending update names no copy: {copy_name:?}"));
    }
    let copy = copies_dir(data_dir).join(&copy_name);
    let database = data_dir.join("heem.db");
    let restoring = data_dir.join("heem.db.restoring");
    // The failed version's database is thrown away: remove it first, so its
    // space covers the copy and no second database-sized file is needed. A stop
    // after this is finished at the next start, which copies the same snapshot.
    for name in ["heem.db", "heem.db-wal", "heem.db-shm"] {
        match std::fs::remove_file(data_dir.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot remove {name}: {error}")),
        }
    }
    std::fs::copy(&copy, &restoring)
        .and_then(|_| std::fs::rename(&restoring, &database))
        .map_err(|e| format!("cannot restore {}: {e}", copy.display()))?;
    point_link(data_dir, &current_link(data_dir), &pending.from).map_err(|e| e.to_string())?;
    write_hand_off(&rolled_back_path(data_dir), &failed_version).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(pending_path(data_dir));
    tracing::warn!("{failed_version} did not start: went back to the version before");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(data_dir: &Path) -> Vec<String> {
        let database = rusqlite::Connection::open(data_dir.join("heem.db")).unwrap();
        let mut statement = database.prepare("SELECT name FROM marks").unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    /// A rollback that stopped half way is finished at the next start, and
    /// never switches forward again.
    #[test]
    fn a_rollback_that_stopped_half_way_is_finished() {
        let folder = tempfile::tempdir().unwrap();
        let data_dir = folder.path();
        rusqlite::Connection::open(data_dir.join("heem.db"))
            .unwrap()
            .execute_batch("CREATE TABLE marks (name TEXT); INSERT INTO marks VALUES ('old')")
            .unwrap();
        let copy_name = copy_database(data_dir, "1.0.0").unwrap();
        rusqlite::Connection::open(data_dir.join("heem.db"))
            .unwrap()
            .execute_batch("INSERT INTO marks VALUES ('new')")
            .unwrap();
        std::fs::create_dir_all(version_dir(data_dir, "1.0.0")).unwrap();
        std::fs::create_dir_all(version_dir(data_dir, "2.0.0")).unwrap();
        point_link(data_dir, &current_link(data_dir), "2.0.0").unwrap();
        let pending = PendingUpdate {
            target: "2.0.0".to_owned(),
            from: "1.0.0".to_owned(),
            copy_name: Some(copy_name),
            phase: UpdatePhase::RollingBack,
        };
        write_hand_off(&pending_path(data_dir), &pending.to_text()).unwrap();
        // The stop came after the live database was removed.
        std::fs::remove_file(data_dir.join("heem.db")).unwrap();

        assert_eq!(reconcile(data_dir).unwrap(), None);

        assert_eq!(
            link_version(&current_link(data_dir)).as_deref(),
            Some("1.0.0")
        );
        assert_eq!(marks(data_dir), ["old"]);
        assert!(!pending_path(data_dir).exists());
        assert_eq!(
            std::fs::read_to_string(rolled_back_path(data_dir)).unwrap(),
            "2.0.0"
        );
    }

    /// A database that cannot be copied gives the update up: no pending, the
    /// old version stays current, and a note for the admins is left.
    #[test]
    fn a_failed_database_copy_gives_the_update_up() {
        let folder = tempfile::tempdir().unwrap();
        let data_dir = folder.path();
        // No heem.db: the copy fails.
        std::fs::create_dir_all(version_dir(data_dir, "1.0.0")).unwrap();
        point_link(data_dir, &current_link(data_dir), "1.0.0").unwrap();
        let pending = PendingUpdate {
            target: "2.0.0".to_owned(),
            from: "1.0.0".to_owned(),
            copy_name: None,
            phase: UpdatePhase::Forward,
        };
        write_hand_off(&pending_path(data_dir), &pending.to_text()).unwrap();

        assert_eq!(reconcile(data_dir).unwrap(), None);

        assert!(!pending_path(data_dir).exists());
        assert_eq!(
            link_version(&current_link(data_dir)).as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            std::fs::read_to_string(not_installed_path(data_dir)).unwrap(),
            "2.0.0"
        );
    }

    /// A target without a program cannot be launched: that counts as a failed
    /// start, and after three the old version runs again.
    #[tokio::test]
    async fn a_launch_error_counts_toward_the_rollback() {
        let folder = tempfile::tempdir().unwrap();
        let data_dir = folder.path();
        rusqlite::Connection::open(data_dir.join("heem.db"))
            .unwrap()
            .execute_batch("CREATE TABLE marks (name TEXT)")
            .unwrap();
        std::fs::create_dir_all(version_dir(data_dir, "1.0.0")).unwrap();
        std::fs::create_dir_all(version_dir(data_dir, "2.0.0")).unwrap();
        point_link(data_dir, &current_link(data_dir), "1.0.0").unwrap();
        let pending = PendingUpdate {
            target: "2.0.0".to_owned(),
            from: "1.0.0".to_owned(),
            copy_name: None,
            phase: UpdatePhase::Forward,
        };
        write_hand_off(&pending_path(data_dir), &pending.to_text()).unwrap();

        let rolled_back = async {
            while !rolled_back_path(data_dir).exists() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            _ = supervise(data_dir.to_path_buf(), Vec::new()) => panic!("the supervisor ended"),
            result = tokio::time::timeout(Duration::from_secs(20), rolled_back) => {
                result.expect("the update was not rolled back");
            }
        }
        assert_eq!(
            link_version(&current_link(data_dir)).as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            std::fs::read_to_string(rolled_back_path(data_dir)).unwrap(),
            "2.0.0"
        );
        assert!(!pending_path(data_dir).exists());
    }
}
