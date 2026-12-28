//! Reset and sign out. The page asks with `reset_begin`, which writes a
//! marker, and `reset_restart`. At the next start, before anything opens the
//! device store, `finish_pending` wipes what the marker asks for.
//!
//! What the server answered to this device's own removal decides what may be
//! asked (`ServerRemoval`).
//!
//! A reset needs no answer, so it works without the server; a crash after its
//! marker is written finishes it. It is refused when the server said that an
//! admin has to confirm: a household tablet then clears nothing. A household
//! tablet that is signed in also waits for the server's answer. One without a
//! session first has the relay try to connect at once: home is out of reach
//! only when that try fails, or does not sign in within 15 seconds. A sign-out
//! needs an answer: the removal is done, or the server refused it, and then the
//! server keeps the device until an admin removes it. A crash before the marker
//! is written leaves the data here, and a reset still works from there. When a
//! sign-out cannot keep the computer's choices, the failure page can make a
//! reset of it, which needs no copy of the old database.
//!
//! The third kind is not asked by the page: another person pairs a device that
//! still holds someone's data (`another_person`).

pub mod another_person;
mod lock;
mod wipe;

use std::io;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use futures::future::{Either, select};
use heem_bridge::relay::OwnRemoval;
use heem_protocol::ids::DeviceId;
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tokio::sync::watch;

use crate::stored_server;

use lock::DataFolderLock;
use wipe::{WipeError, finish_pending};

/// The page the app shows, and does nothing else, when a wipe did not finish.
const FAILED_PAGE: &str = "start-failed.html";
/// The same page, saying that another process still holds the data folder.
const STILL_RUNNING_PAGE: &str = "start-failed.html?reason=still_running";
/// The same page for a sign-out that could not keep the computer's choices,
/// which offers a reset too.
const SIGN_OUT_PAGE: &str = "start-failed.html?reason=sign_out";
/// How long a start waits for another process to let the data folder go.
const LOCK_WAIT: Duration = Duration::from_secs(5);
/// How long one connection attempt gets to dial and sign in, before a household
/// tablet's reset counts home as out of reach. The dial alone may take 10
/// seconds.
const ATTEMPT_WAIT: Duration = Duration::from_secs(15);

/// In the app's state when this process showed that page and started nothing.
struct StartFailed {
    /// A sign-out could not keep the computer's choices: a reset may take its
    /// place.
    choices_not_kept: bool,
}

/// The data folder, held by this process and with no wipe left to do: the
/// device store may be opened.
pub struct ReadyFolder {
    lock: DataFolderLock,
    token: Option<PageStorageToken>,
}

/// Why the device store may not be opened.
pub struct NotReady {
    /// The page that says so.
    page: &'static str,
    /// The folder is held all the same, when only the wipe failed.
    lock: Option<DataFolderLock>,
}

/// What has to happen before anything opens the device store: this process
/// takes the data folder, then finishes a wipe left to do. On an error nothing
/// else may start.
pub fn ready_folder(data_dir: &Path) -> Result<ReadyFolder, NotReady> {
    let lock = lock::lock_data_folder(data_dir, LOCK_WAIT).map_err(|error| {
        eprintln!("heem: could not lock the data folder: {error}");
        NotReady {
            page: if error.kind() == io::ErrorKind::WouldBlock {
                STILL_RUNNING_PAGE
            } else {
                FAILED_PAGE
            },
            lock: None,
        }
    })?;
    match finish_pending(data_dir) {
        Ok(token) => Ok(ReadyFolder { lock, token }),
        // Old data is still there.
        Err(error) => {
            eprintln!("heem: could not finish the reset: {error}");
            Err(NotReady {
                page: match error {
                    WipeError::KeepChoices(_) => SIGN_OUT_PAGE,
                    WipeError::Other(_) => FAILED_PAGE,
                },
                lock: Some(lock),
            })
        }
    }
}

impl ReadyFolder {
    /// The app holds the folder from now on.
    pub fn hand_to(self, app: &tauri::App) {
        app.manage(self.lock);
        if let Some(token) = self.token {
            app.manage(token);
        }
    }
}

impl NotReady {
    /// The app shows this page and does nothing else.
    pub fn hand_to(self, app: &tauri::App) -> &'static str {
        if let Some(lock) = self.lock {
            app.manage(lock);
        }
        app.manage(StartFailed {
            choices_not_kept: self.page == SIGN_OUT_PAGE,
        });
        self.page
    }
}

/// [`ready_folder`] for an app that starts now. On an error, gives the page
/// that says so.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn before_the_store(app: &tauri::App, data_dir: &Path) -> Result<(), &'static str> {
    match ready_folder(data_dir) {
        Ok(ready) => {
            ready.hand_to(app);
            Ok(())
        }
        Err(not_ready) => Err(not_ready.hand_to(app)),
    }
}

/// The ways a device is cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetKind {
    /// Everything the device holds is cleared.
    Reset,
    /// As a reset, but the computer's own choices stay.
    SignOut,
    /// As a sign-out, but the sign-in of the person who just paired the device
    /// stays too. Only the relay's gate asks for it.
    AnotherPerson,
}

/// What the marker file holds.
#[derive(Serialize, Deserialize)]
struct PendingReset {
    kind: ResetKind,
    /// The id home gave the device for another person. Only a sign-in of that
    /// device stays: any other is still the first person's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device: Option<DeviceId>,
}

/// The marker as found. One that cannot be read is an error, not one of these:
/// it may still ask for a wipe.
enum Marker {
    Missing,
    /// It was read and does not parse: the next start clears everything.
    Damaged(String),
    Pending(PendingReset),
}

/// What the server answered to this device's own removal, and whether a
/// household tablet is signed in. An answer stays until a new removal or a
/// sign-in replaces it, or a marker is written for it. The lock is also held
/// while a marker is checked and written.
///
/// "Household tablet" here means any household device, a phone and a computer
/// too (decisions 2183, 2189).
#[derive(Clone, Default)]
pub struct ServerRemoval {
    state: Arc<Mutex<Removal>>,
    /// Reads whether the sign-in kept on this device names no person.
    kept_without_person: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
    /// Has the relay start a new attempt at once, in place of its pause or of
    /// an attempt that has not signed in; true when it does.
    retry_connection: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
    /// How often the relay has begun such a pause: an attempt failed or a
    /// connection was lost. Wakes a reset that waits.
    pauses: watch::Sender<u64>,
}

#[derive(Default)]
struct Removal {
    answer: OwnRemoval,
    /// The open connection has signed in a household tablet.
    household_tablet_signed_in: bool,
    /// How often a household tablet has signed in; wakes a reset that waits.
    household_sign_ins: watch::Sender<u64>,
}

impl ServerRemoval {
    /// The one of this process: a phone's relay may run before the app does.
    pub fn of_process() -> Self {
        static OF_PROCESS: LazyLock<ServerRemoval> = LazyLock::new(ServerRemoval::default);
        OF_PROCESS.clone()
    }

    pub fn set(&self, answer: OwnRemoval) {
        self.lock().answer = answer;
    }

    /// The server signed this device in, with a person or without one.
    pub fn signed_in(&self, person: bool) {
        let household_tablet = !person;
        let mut removal = self.lock();
        removal.household_tablet_signed_in = household_tablet;
        if household_tablet {
            removal.household_sign_ins.send_modify(|count| *count += 1);
        }
    }

    /// Where the kept sign-in is read from, which tells a household tablet also
    /// before its first sign-in of this run.
    pub fn read_kept_sign_in_with(
        &self,
        without_person: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        let _ = self.kept_without_person.set(Box::new(without_person));
    }

    /// How the relay is told to try again at once.
    pub fn retry_connection_with(&self, retry: impl Fn() -> bool + Send + Sync + 'static) {
        let _ = self.retry_connection.set(Box::new(retry));
    }

    /// The relay began a pause before its next try.
    pub fn relay_paused(&self) {
        self.pauses.send_modify(|count| *count += 1);
    }

    fn retry_connection(&self) -> bool {
        self.retry_connection.get().is_some_and(|retry| retry())
    }

    /// Before a reset on a household tablet without a session: have the relay
    /// try afresh at once, and wait until it signs in, or until that attempt
    /// fails or takes longer than `limit`. Gives the count of
    /// sign-ins before the wait, or nothing when there was nothing to wait for.
    async fn wait_for_sign_in(&self, kind: ResetKind, limit: Duration) -> Option<u64> {
        let household_tablet = self.kept_without_person.get().is_some_and(|read| read());
        if kind != ResetKind::Reset || !household_tablet {
            return None;
        }
        let (mut sign_ins, before) = {
            let removal = self.lock();
            // An answer of the server stands without a new session.
            if removal.household_tablet_signed_in || removal.answer != OwnRemoval::Unanswered {
                return None;
            }
            let sign_ins = removal.household_sign_ins.subscribe();
            let before = *sign_ins.borrow();
            (sign_ins, before)
        };
        let mut pauses = self.pauses.subscribe();
        // Whether the attempt that runs now began after this call.
        let mut fresh = self.retry_connection();
        if fresh {
            pauses.mark_unchanged();
        }
        // Whether it signed in is decided under the lock, by the count.
        loop {
            let signed_in = pin!(sign_ins.changed());
            let paused = pin!(pauses.changed());
            match tokio::time::timeout(limit, select(signed_in, paused)).await {
                // The relay was between two steps and started none: the
                // attempt before this call failed, and the next one counts.
                Ok(Either::Right((Ok(()), _))) if !fresh => {
                    self.retry_connection();
                    fresh = true;
                }
                _ => break,
            }
        }
        Some(before)
    }

    /// A needed confirmation holds for its connection only: it never allows
    /// anything, and without home a household tablet may be reset by anyone.
    /// The other answers stay, as the connection may end right after them.
    pub fn connection_ended(&self) {
        let mut removal = self.lock();
        removal.household_tablet_signed_in = false;
        if removal.answer == OwnRemoval::ConfirmationNeeded {
            removal.answer = OwnRemoval::Unanswered;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Removal> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Made anew by each wipe, and kept, so that the page storage is cleared once
/// for each wipe, however often the app stops in between.
pub struct PageStorageToken(String);

impl PageStorageToken {
    /// Clears `localStorage` before any page script, unless it was already
    /// cleared for this token.
    pub fn page_storage_script(&self) -> String {
        let token = format!("{:?}", self.0);
        format!(
            "if (localStorage.getItem(\"heem.reset\") !== {token}) {{ \
             localStorage.clear(); localStorage.setItem(\"heem.reset\", {token}); }}"
        )
    }
}

fn marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join("pending_reset.json")
}

fn read_marker(data_dir: &Path) -> io::Result<Marker> {
    let bytes = match std::fs::read(marker_path(data_dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Marker::Missing),
        read => read?,
    };
    let parsed = String::from_utf8(bytes)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            serde_json::from_str::<PendingReset>(&text).map_err(|error| error.to_string())
        });
    Ok(match parsed {
        Ok(pending) => Marker::Pending(pending),
        Err(reason) => Marker::Damaged(reason),
    })
}

/// Makes renames and deletes in the folder last over a power cut.
fn sync_folder(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Once this succeeds the marker lasts, also over a power cut. After an error
/// it may be there all the same, and the next start then wipes; the caller
/// counts on nothing. `device` is only for [`ResetKind::AnotherPerson`].
fn write_marker(data_dir: &Path, kind: ResetKind, device: Option<&DeviceId>) -> io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let device = device.cloned();
    let text = serde_json::to_string(&PendingReset { kind, device })?;
    stored_server::write_private(&marker_path(data_dir), &text)?;
    sync_folder(data_dir)
}

/// Why `reset_begin` did not note anything, as the page tells them apart.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalKind {
    /// An admin has to confirm first.
    ConfirmationNeeded,
    Other,
}

/// What `reset_begin` rejects with.
#[derive(Debug, Serialize)]
pub struct BeginRefusal {
    kind: RefusalKind,
    message: String,
}

impl BeginRefusal {
    fn confirmation_needed(message: &str) -> Self {
        Self {
            kind: RefusalKind::ConfirmationNeeded,
            message: message.to_owned(),
        }
    }

    fn other(message: impl ToString) -> Self {
        Self {
            kind: RefusalKind::Other,
            message: message.to_string(),
        }
    }
}

const RESET_NEEDS_ADMIN: &str = "An admin has to confirm before this device can be reset.";

/// Keep what is to be cleared, unless that may not be asked now. Only the
/// process that holds the data folder may: the lock is asked for as proof.
/// `waited_since` is what `wait_for_sign_in` gave. With `needs_answer`, the
/// server's answer to the removal has to allow it.
fn begin(
    _held: &DataFolderLock,
    data_dir: &Path,
    removal: &ServerRemoval,
    kind: ResetKind,
    needs_answer: bool,
    waited_since: Option<u64>,
) -> Result<(), BeginRefusal> {
    if kind == ResetKind::AnotherPerson {
        return Err(BeginRefusal::other("Only a new pairing may ask for this."));
    }
    let mut removal = removal.lock();
    match read_marker(data_dir).map_err(BeginRefusal::other)? {
        // Asked again, such as after a restart that failed. It is written
        // again, as the first write may have failed at its end.
        Marker::Pending(pending) if pending.kind == kind => {
            return write_marker(data_dir, kind, None).map_err(BeginRefusal::other);
        }
        Marker::Pending(_) => {
            return Err(BeginRefusal::other(
                "Another reset is waiting for a restart.",
            ));
        }
        Marker::Missing | Marker::Damaged(_) => {}
    }
    // It signed in while the reset waited: home is in reach.
    if waited_since.is_some_and(|before| *removal.household_sign_ins.borrow() != before) {
        return Err(BeginRefusal::confirmation_needed(RESET_NEEDS_ADMIN));
    }
    let unanswered = "The server has not answered the removal of this device.";
    let refusal = match (kind, removal.answer) {
        // With home in reach, a household tablet's reset waits for its answer.
        (ResetKind::Reset, OwnRemoval::Unanswered)
            if needs_answer || removal.household_tablet_signed_in =>
        {
            Some(BeginRefusal::other(unanswered))
        }
        (ResetKind::SignOut, OwnRemoval::Unanswered) => Some(BeginRefusal::other(unanswered)),
        (ResetKind::SignOut, OwnRemoval::ConfirmationNeeded) => {
            Some(BeginRefusal::confirmation_needed(
                "An admin has to confirm before this device can be signed out.",
            ))
        }
        (ResetKind::Reset, OwnRemoval::ConfirmationNeeded) => {
            Some(BeginRefusal::confirmation_needed(RESET_NEEDS_ADMIN))
        }
        _ => None,
    };
    if let Some(refusal) = refusal {
        return Err(refusal);
    }
    write_marker(data_dir, kind, None).map_err(BeginRefusal::other)?;
    // The marker has used the answer up.
    removal.answer = OwnRemoval::Unanswered;
    Ok(())
}

/// Make a reset of the sign-out that waits, or of the clearing for another
/// person: the next start then clears everything, which needs nothing of the
/// old database.
fn reset_for_sign_out(_held: &DataFolderLock, data_dir: &Path) -> Result<(), String> {
    match read_marker(data_dir).map_err(|error| error.to_string())? {
        Marker::Pending(pending) if pending.kind != ResetKind::Reset => {
            write_marker(data_dir, ResetKind::Reset, None).map_err(|error| error.to_string())
        }
        _ => Err("No sign out is waiting.".to_owned()),
    }
}

/// Only the main window has the settings and the failure page, so only it may
/// ask.
fn main_only(window: &tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Only the main window may reset this device.".to_owned());
    }
    Ok(())
}

fn data_dir_for(window: &tauri::WebviewWindow) -> Result<PathBuf, String> {
    main_only(window)?;
    window
        .app_handle()
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())
}

/// Keep that the device is to be cleared at the next start. `needs_answer` is
/// for a reset that goes on because the server said yes: it never waits.
#[tauri::command]
pub async fn reset_begin(
    window: tauri::WebviewWindow,
    removal: tauri::State<'_, ServerRemoval>,
    kind: ResetKind,
    needs_answer: Option<bool>,
) -> Result<(), BeginRefusal> {
    let needs_answer = needs_answer.unwrap_or(false);
    let data_dir = data_dir_for(&window).map_err(BeginRefusal::other)?;
    if window.try_state::<DataFolderLock>().is_none() {
        return simulated(&window, kind).map_err(BeginRefusal::other);
    }
    let waited_since = if needs_answer {
        None
    } else {
        removal.wait_for_sign_in(kind, ATTEMPT_WAIT).await
    };
    let held = window.state::<DataFolderLock>();
    begin(&held, &data_dir, &removal, kind, needs_answer, waited_since)
}

/// The fake core takes no lock, and the data folder may be a developer's own:
/// a reset only seems to work there, and nothing is written. A fake server
/// never removes a device, so a sign-out is refused.
fn simulated(window: &tauri::WebviewWindow, kind: ResetKind) -> Result<(), String> {
    if window.try_state::<StartFailed>().is_some() || kind != ResetKind::Reset {
        return Err("This process may not clear the device.".to_owned());
    }
    Ok(())
}

/// Restart the app, which then clears the device.
#[tauri::command]
pub fn reset_restart(window: tauri::WebviewWindow) -> Result<(), String> {
    let data_dir = data_dir_for(&window)?;
    if window.try_state::<DataFolderLock>().is_none() {
        return simulated(&window, ResetKind::Reset);
    }
    let marker = read_marker(&data_dir).map_err(|error| error.to_string())?;
    if !matches!(marker, Marker::Pending(_)) {
        return Err("No reset was begun.".to_owned());
    }
    restart(&window)
}

/// The failure page's "Try again": restart the app, which tries the start anew.
#[tauri::command]
pub fn start_again(window: tauri::WebviewWindow) -> Result<(), String> {
    main_only(&window)?;
    if window.try_state::<StartFailed>().is_none() {
        return Err("Heem did not fail to start.".to_owned());
    }
    restart(&window)
}

/// The failure page's "Reset this app": clear everything instead of the
/// sign-out that could not keep the computer's choices, then restart.
#[tauri::command]
pub fn reset_instead(window: tauri::WebviewWindow) -> Result<(), String> {
    let data_dir = data_dir_for(&window)?;
    let Some(failed) = window.try_state::<StartFailed>() else {
        return Err("Heem did not fail to start.".to_owned());
    };
    if !failed.choices_not_kept {
        return Err("A reset is not offered for this failure.".to_owned());
    }
    let Some(held) = window.try_state::<DataFolderLock>() else {
        return Err("Another Heem holds the data folder.".to_owned());
    };
    reset_for_sign_out(&held, &data_dir)?;
    restart(&window)
}

fn restart(window: &tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(desktop)]
    {
        // Not `restart()`: on the main thread it skips the exit events, and
        // the single-instance name must be given up first.
        window.app_handle().request_restart();
        Ok(())
    }
    // Tauri's restart does not suit an Android app, so the activity does it.
    #[cfg(target_os = "android")]
    {
        crate::app_settings::call_activity(window, "restartApp")
    }
    #[cfg(not(any(desktop, target_os = "android")))]
    {
        let _ = window;
        Err("This device cannot restart the app yet. Close it and open it again.".to_owned())
    }
}

/// Restart the app for another person, from whatever thread and at once back.
/// `app` is absent on a phone whose screens never opened.
pub fn restart_app(app: Option<&tauri::AppHandle>) {
    let app = app.cloned();
    // Not here: the relay asks on its own task.
    tauri::async_runtime::spawn(async move {
        #[cfg(desktop)]
        if let Some(app) = app {
            app.request_restart();
        }
        #[cfg(not(desktop))]
        {
            // Without a window there is no activity to do it, and one that
            // fails leaves this process with a closed store. The next process
            // clears the device.
            let Some(window) = app.and_then(|app| app.get_webview_window("main")) else {
                std::process::exit(0);
            };
            #[cfg(target_os = "android")]
            let restarted = crate::app_settings::call_activity_or(&window, "restartApp", || {
                eprintln!("heem: the activity could not restart the app");
                std::process::exit(0);
            });
            #[cfg(not(target_os = "android"))]
            let restarted = restart(&window);
            if let Err(error) = restarted {
                eprintln!("heem: could not restart the app: {error}");
                std::process::exit(0);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Instant;

    use heem_bridge::Bridge;
    use heem_bridge::relay::{RelayCore, SessionEvent};
    use heem_core::fakes::{FakeNetwork, ServerEnd};
    use heem_core::ports::PortError;
    use heem_core::ports::network::{Connection, Frame, Network};
    use heem_protocol::ids::{Credential, DeviceId};
    use heem_protocol::signin::Granted;
    use heem_protocol::{Envelope, MessageId};

    use super::*;

    #[test]
    fn the_servers_answer_decides_what_may_begin_and_a_damaged_marker_blocks_nothing() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let removal = ServerRemoval::default();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();
        let ask = |kind| begin(&held, dir, &removal, kind, false, None);

        // An answer is used up once its marker is written.
        removal.set(Removed);
        ask(ResetKind::SignOut).unwrap();
        assert_eq!(removal.lock().answer, Unanswered);

        // The answer, then whether a sign-out and a reset may begin.
        for (answer, sign_out, reset) in [
            (Unanswered, false, true),
            (Removed, true, true),
            (ConfirmationNeeded, false, false),
            (Refused, true, true),
        ] {
            for (kind, allowed) in [(ResetKind::SignOut, sign_out), (ResetKind::Reset, reset)] {
                removal.set(answer);
                std::fs::write(marker_path(dir), "not a marker").unwrap();
                assert_eq!(ask(kind).is_ok(), allowed, "{answer:?} {kind:?}");
            }
        }

        // The same again is fine; the other kind may not take its place.
        std::fs::remove_file(marker_path(dir)).unwrap();
        removal.set(Removed);
        ask(ResetKind::SignOut).unwrap();
        ask(ResetKind::SignOut).unwrap();
        assert!(ask(ResetKind::Reset).is_err());
        assert!(matches!(
            read_marker(dir),
            Ok(Marker::Pending(pending)) if pending.kind == ResetKind::SignOut
        ));

        // Never the page's to ask, also when it waits already.
        write_marker(dir, ResetKind::AnotherPerson, None).unwrap();
        assert!(ask(ResetKind::AnotherPerson).is_err());
    }

    #[test]
    fn only_a_needed_confirmation_ends_with_its_connection() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let removal = ServerRemoval::default();
        for (answer, kept) in [
            (Refused, Refused),
            (ConfirmationNeeded, Unanswered),
            (Removed, Removed),
        ] {
            removal.set(answer);
            removal.connection_ended();
            assert_eq!(removal.lock().answer, kept);
        }
    }

    #[test]
    fn a_signed_in_household_tablet_is_reset_only_after_an_answer() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();

        // Household tablet, signed in, answer, then whether a reset may begin.
        for (household, signed_in, answer, allowed) in [
            (true, true, Unanswered, false),
            (true, true, Removed, true),
            (true, true, Refused, true),
            (true, true, ConfirmationNeeded, false),
            (true, false, Unanswered, true),
            (false, true, Unanswered, true),
        ] {
            let removal = ServerRemoval::default();
            // A signed-in device with a person is no household tablet.
            removal.signed_in(!household);
            if !signed_in {
                removal.connection_ended();
            }
            removal.set(answer);
            let began = begin(&held, dir, &removal, ResetKind::Reset, false, None);
            assert_eq!(began.is_ok(), allowed, "{household} {signed_in} {answer:?}");
            let _ = std::fs::remove_file(marker_path(dir));
        }

        // A reset that goes on because of a yes needs that yes.
        let removal = ServerRemoval::default();
        assert!(begin(&held, dir, &removal, ResetKind::Reset, true, None).is_err());
        removal.set(Removed);
        begin(&held, dir, &removal, ResetKind::Reset, true, None).unwrap();
    }

    #[tokio::test]
    async fn a_household_tablet_without_a_session_waits_to_sign_in_before_a_reset() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();
        let tablet = ServerRemoval::default();
        tablet.read_kept_sign_in_with(|| true);

        // It signs in during the wait, which ends it: nothing is written.
        let (waited_since, ()) = tokio::join!(
            tablet.wait_for_sign_in(ResetKind::Reset, Duration::from_secs(60)),
            async { tablet.signed_in(false) },
        );
        let refusal =
            begin(&held, dir, &tablet, ResetKind::Reset, false, waited_since).unwrap_err();
        assert_eq!(refusal.kind, RefusalKind::ConfirmationNeeded);
        assert!(matches!(read_marker(dir), Ok(Marker::Missing)));

        // No sign-in within the limit: home is out of reach.
        tablet.connection_ended();
        let limit = Duration::from_millis(10);
        let waited_since = tablet.wait_for_sign_in(ResetKind::Reset, limit).await;
        assert!(waited_since.is_some());
        begin(&held, dir, &tablet, ResetKind::Reset, false, waited_since).unwrap();
    }

    #[tokio::test]
    async fn an_attempt_older_than_the_press_does_not_count_the_next_one_does() {
        let tablet = ServerRemoval::default();
        tablet.read_kept_sign_in_with(|| true);
        // The relay is dialing at the press, so there is no pause to end then.
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        tablet.retry_connection_with(move || counted.fetch_add(1, Ordering::SeqCst) > 0);

        let wait = tablet.wait_for_sign_in(ResetKind::Reset, Duration::from_secs(60));
        let relay = async {
            tablet.relay_paused();
            while calls.load(Ordering::SeqCst) < 2 {
                tokio::task::yield_now().await;
            }
            tablet.relay_paused();
        };
        tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(wait, relay) })
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    /// The fake network, which can be out of reach.
    #[derive(Default)]
    struct Home {
        network: FakeNetwork,
        away: AtomicBool,
    }

    #[async_trait::async_trait]
    impl Network for Home {
        async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
            if self.away.load(Ordering::SeqCst) {
                return Err(PortError::unavailable("no route"));
            }
            self.network.connect(address).await
        }
    }

    async fn until(done: impl Fn() -> bool) {
        while !done() {
            tokio::task::yield_now().await;
        }
    }

    async fn next_connection(home: &Home) -> ServerEnd {
        loop {
            if let Some(server) = home.network.take_server_end() {
                return server;
            }
            tokio::task::yield_now().await;
        }
    }

    /// Take the next connection and sign it in as a household tablet. The
    /// server's end is given back, as dropping it closes the connection.
    async fn sign_in(home: &Home) -> ServerEnd {
        let mut server = next_connection(home).await;
        server.recv().await.expect("a hello");
        let granted = Granted {
            credential: Credential("kept".into()),
            device: DeviceId("tablet".into()),
            person: None,
            role: None,
        };
        let granted = Envelope::new(MessageId(1), &granted).unwrap();
        server
            .send(Frame::Text(granted.to_json().unwrap()))
            .unwrap();
        server
    }

    #[tokio::test]
    async fn a_reset_tries_home_afresh_in_the_relays_pause_and_when_a_sign_in_hangs() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();
        let tablet = ServerRemoval::default();
        tablet.read_kept_sign_in_with(|| true);
        let home = Arc::new(Home::default());
        let (signed_in, ended, paused) = (tablet.clone(), tablet.clone(), tablet.clone());
        let relay = Arc::new(
            RelayCore::new(home.clone(), "wss://home/connection")
                .with_sign_in_observer(move |person| signed_in.signed_in(person))
                .with_session_observer(move |event| {
                    if matches!(event, SessionEvent::Ended(_)) {
                        ended.connection_ended();
                    }
                })
                .with_pause_observer(move || paused.relay_paused()),
        );
        let weak = Arc::downgrade(&relay);
        tablet.retry_connection_with(move || {
            weak.upgrade().is_some_and(|relay| relay.start_afresh())
        });
        let bridge = Bridge::new(relay.clone());
        let pauses = || *tablet.pauses.borrow();
        // Shorter than the relay's own pause of one second.
        let at_once = Duration::from_millis(500);
        let limit = Duration::from_secs(60);

        let script = async {
            let _server = sign_in(&home).await;
            until(|| tablet.lock().household_tablet_signed_in).await;
            // The connection is lost, and the next attempt fails too.
            home.away.store(true, Ordering::SeqCst);
            home.network.cut();
            until(|| pauses() == 1).await;
            assert!(relay.retry_now());
            until(|| pauses() == 2).await;

            // Home is back.
            home.away.store(false, Ordering::SeqCst);
            let asked = Instant::now();
            let (waited_since, _server) = tokio::join!(
                tablet.wait_for_sign_in(ResetKind::Reset, limit),
                sign_in(&home),
            );
            assert!(asked.elapsed() < at_once);
            let refusal =
                begin(&held, dir, &tablet, ResetKind::Reset, false, waited_since).unwrap_err();
            assert_eq!(refusal.kind, RefusalKind::ConfirmationNeeded);
            assert!(matches!(read_marker(dir), Ok(Marker::Missing)));

            // An attempt hangs in its sign-in: a new one takes its place.
            home.network.cut();
            until(|| pauses() == 3).await;
            assert!(relay.retry_now());
            let mut silent = next_connection(&home).await;
            silent.recv().await.expect("a hello");
            let asked = Instant::now();
            let (waited_since, _server) = tokio::join!(
                tablet.wait_for_sign_in(ResetKind::Reset, limit),
                sign_in(&home),
            );
            assert!(asked.elapsed() < at_once);
            let refusal =
                begin(&held, dir, &tablet, ResetKind::Reset, false, waited_since).unwrap_err();
            assert_eq!(refusal.kind, RefusalKind::ConfirmationNeeded);
            assert!(matches!(read_marker(dir), Ok(Marker::Missing)));
            // A signed-in connection is never dropped.
            assert!(!relay.start_afresh());

            // Home stays away: the attempt after the press fails.
            home.away.store(true, Ordering::SeqCst);
            home.network.cut();
            until(|| pauses() == 4).await;
            let asked = Instant::now();
            let waited_since = tablet.wait_for_sign_in(ResetKind::Reset, limit).await;
            assert!(asked.elapsed() < at_once);
            begin(&held, dir, &tablet, ResetKind::Reset, false, waited_since).unwrap();
        };
        tokio::select! {
            () = relay.run(bridge.ui()) => panic!("the relay stopped"),
            () = script => {}
        }
    }
}
