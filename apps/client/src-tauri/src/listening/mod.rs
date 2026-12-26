//! When the desktop's microphone is open. The person chooses ways to listen:
//! always (off at first), push-to-talk on one or more global shortcuts (none
//! at first), which hold the microphone open while one is pressed, and a
//! command line flag that opens or closes it each time it is used. A call
//! ([`call`]) holds it open too, for as long as the call lasts. The
//! microphone is open only while the computer is known to be unlocked and one
//! of these asks for it. A lock state that is not known counts as locked.
//!
//! A push-to-talk key held, or the toggle on, is also told to the server: one
//! pressed when the first of them starts, and one released when none is left.
//! Several keys and the toggle together make one hold. The server then listens
//! without the wake word and takes what was said in between as the request.
//! A hold that ends because the computer locks, the lock state cannot be read
//! or the keys are registered anew is told as cancelled: what was said is
//! dropped. Listening always is not a hold: it neither sends a message nor is
//! affected by one.
//!
//! Listening always pauses while another application records from the
//! microphone ([`recorder_check`]), on a person's own computer. A held key, the
//! toggle and a call are asked for at that moment, so they work on.
//!
//! The setting is kept in the device store ([`store`]). The controller here is
//! free of devices: the lock check ([`lock_check`]) and the global shortcut
//! ([`shortcut`]) tell it what happened, and it switches the voice's
//! [`ListeningSwitch`] and tells it of the holds. The settings screen reaches
//! it through [`commands`] and hears of every change through a notifier, which
//! the app turns into the `heem-listening:status` event.

pub mod call;
pub mod commands;
pub mod desktop_file;
mod lock_check;
#[cfg(target_os = "linux")]
pub(crate) mod portal;
mod recorder_check;
mod shortcut;
mod store;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_core::ports::PortError;
use heem_protocol::push_to_talk::PushToTalkChange;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

pub use lock_check::watch_lock;
use recorder_check::OtherRecorder;
pub use store::ListeningSetting;

use crate::storage::DeviceStore;
use crate::voice::ListeningSwitch;

/// The event the page hears when the status changes.
const STATUS_EVENT: &str = "heem-listening:status";

/// Who picks the push-to-talk keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyChoice {
    /// The app takes the keys itself.
    InApp,
    /// The desktop's own dialog confirms the keys (the portal).
    SystemDialog,
}

/// What the listening page shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStatus {
    pub always_listening_on: bool,
    pub push_to_talk_keys: Vec<String>,
    /// Kept keys that the desktop did not register.
    pub unregistered_keys: Vec<String>,
    /// For a kept key the system reports its own key for (Wayland): that
    /// text. Keys without one are not listed.
    pub system_keys: BTreeMap<String, String>,
    /// Whether the lock state could be read.
    pub lock_state_known: bool,
    /// The other application that records while always listening waits for it.
    /// Empty when it has no name.
    pub paused_by: Option<String>,
    /// Whether the desktop can tell that another application records.
    pub recorders_known: bool,
    pub key_choice: KeyChoice,
}

/// What a registration of the keys says about the keys the system reports.
#[derive(Debug)]
pub enum SystemKeyReport {
    /// The portal bound the keys and reported these (it may report none).
    Reported(BTreeMap<String, String>),
    /// The portal failed or said nothing: what was known stays.
    // Only the portal path (Linux) says nothing.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Nothing,
    /// The app takes the keys itself: the system reports none.
    AppTakesKeys,
}

/// Told of every change of the status.
type Notifier = Arc<dyn Fn(ListeningStatus) + Send + Sync>;

/// Ends the call that is on, for the server and the page too. It runs under
/// the control's lock: it must not block, nor call the control.
type CallEnder = Arc<dyn Fn() + Send + Sync>;

/// What decides whether the microphone is open.
struct ListeningState {
    /// The person's setting: listen always.
    always_listening_on: bool,
    /// The push-to-talk keys that are kept.
    push_to_talk_keys: Vec<String>,
    /// Kept keys that could not be registered.
    unregistered_keys: Vec<String>,
    /// The keys the system reports for the kept keys.
    system_keys: BTreeMap<String, String>,
    /// The push-to-talk keys held down now.
    held_keys: HashSet<String>,
    /// Whether the microphone was opened by the toggle command and not yet
    /// closed by it.
    toggled_open: bool,
    /// Whether a call is on. Not a hold: the server listens for the whole
    /// call by itself.
    call_on: bool,
    call_ender: Option<CallEnder>,
    /// What is known of the other applications that record. None when always
    /// listening does not wait for them (a household computer).
    other_recorder: Option<OtherRecorder>,
    /// Whether the computer is known to be unlocked. False until the lock
    /// check says so.
    unlocked: bool,
    /// Whether the lock state could be read the last time.
    lock_state_known: bool,
    /// Whether the lock check has reported at all yet.
    lock_read: bool,
    /// Whether the toggle was used an odd number of times before the first
    /// lock reading.
    pending_toggle: bool,
    /// The registration of the push-to-talk keys that counts now. Events of
    /// an older one are ignored.
    generation: u64,
    key_choice: KeyChoice,
    /// What the voice was last told.
    microphone_on: bool,
    /// The lock state the voice was last told.
    unlocked_told: bool,
    /// Whether the server was last told that a push-to-talk key is held (a key
    /// or the toggle).
    push_to_talk_on: bool,
    notifier: Option<Notifier>,
    /// What the notifier heard last.
    notified: Option<ListeningStatus>,
}

impl ListeningState {
    fn status(&self) -> ListeningStatus {
        ListeningStatus {
            always_listening_on: self.always_listening_on,
            push_to_talk_keys: self.push_to_talk_keys.clone(),
            unregistered_keys: self.unregistered_keys.clone(),
            system_keys: self.system_keys.clone(),
            lock_state_known: self.lock_state_known,
            paused_by: match &self.other_recorder {
                Some(OtherRecorder::Application(name)) => Some(name.clone()),
                _ => None,
            },
            recorders_known: self.other_recorder != Some(OtherRecorder::Unreadable),
            key_choice: self.key_choice,
        }
    }

    /// Always listening is on and waits: another application records, or it is
    /// not known that none does.
    fn waits_for_recorder(&self) -> bool {
        self.always_listening_on
            && !matches!(self.other_recorder, None | Some(OtherRecorder::Nobody))
    }

    /// End the call when the computer is known to be locked. A lock state
    /// that is not known closes the microphone, but ends no call.
    fn end_call_if_locked(&mut self) {
        let locked = self.lock_state_known && !self.unlocked;
        if !locked || !self.call_on {
            return;
        }
        self.call_on = false;
        if let Some(end_call) = &self.call_ender {
            end_call();
        }
    }
}

/// Decides when the microphone is open and keeps the setting. Clones share
/// one state.
#[derive(Clone)]
pub struct ListeningControl {
    store: Arc<DeviceStore>,
    switch: ListeningSwitch,
    state: Arc<Mutex<ListeningState>>,
}

impl ListeningControl {
    /// A control on the stored setting. The microphone stays off until the
    /// lock check says the computer is unlocked.
    pub fn start(store: Arc<DeviceStore>, switch: ListeningSwitch) -> Result<Self, PortError> {
        let setting = store::read_listening_setting(&store)?;
        Ok(Self::with_setting(store, switch, setting))
    }

    /// A household computer listens always while it is unlocked, as a household
    /// tablet does, and has no push-to-talk keys. The stored setting plays no
    /// part.
    fn start_household(store: Arc<DeviceStore>, switch: ListeningSwitch) -> Self {
        let setting = ListeningSetting {
            always_listening_on: true,
            push_to_talk_keys: Vec::new(),
            system_keys: BTreeMap::new(),
        };
        Self::with_setting(store, switch, setting)
    }

    fn with_setting(
        store: Arc<DeviceStore>,
        switch: ListeningSwitch,
        setting: ListeningSetting,
    ) -> Self {
        Self {
            store,
            switch,
            state: Arc::new(Mutex::new(ListeningState {
                always_listening_on: setting.always_listening_on,
                push_to_talk_keys: setting.push_to_talk_keys,
                unregistered_keys: Vec::new(),
                system_keys: setting.system_keys,
                held_keys: HashSet::new(),
                toggled_open: false,
                call_on: false,
                call_ender: None,
                other_recorder: None,
                unlocked: false,
                lock_state_known: false,
                lock_read: false,
                pending_toggle: false,
                generation: 0,
                key_choice: KeyChoice::InApp,
                microphone_on: false,
                unlocked_told: false,
                push_to_talk_on: false,
                notifier: None,
                notified: None,
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, ListeningState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The setting as it is now.
    pub fn setting(&self) -> ListeningSetting {
        let state = self.state();
        ListeningSetting {
            always_listening_on: state.always_listening_on,
            push_to_talk_keys: state.push_to_talk_keys.clone(),
            system_keys: state.system_keys.clone(),
        }
    }

    /// What the listening page shows, as it is now.
    pub fn status(&self) -> ListeningStatus {
        self.state().status()
    }

    /// Tell `notifier` of every change of the status from now on.
    pub fn set_notifier(&self, notifier: Notifier) {
        let mut state = self.state();
        state.notifier = Some(notifier);
        self.notify(&mut state);
    }

    /// Whether a household computer still is one: once it was removed, it does
    /// not listen, and the microphone closes at once. Nothing is kept.
    pub fn set_household(&self, household: bool) {
        let mut state = self.state();
        state.always_listening_on = household;
        if !household {
            state.toggled_open = false;
            state.pending_toggle = false;
            state.call_on = false;
        }
        self.apply(&mut state, PushToTalkChange::Released);
    }

    /// A call started or is over. The microphone is open during the call, and
    /// afterwards only when something else asks for it. A call that starts just
    /// as the computer locks is ended.
    pub fn set_call(&self, on: bool) {
        let mut state = self.state();
        state.call_on = on;
        state.end_call_if_locked();
        self.apply(&mut state, PushToTalkChange::Released);
    }

    fn set_call_ender(&self, call_ender: CallEnder) {
        self.state().call_ender = Some(call_ender);
    }

    fn set_key_choice(&self, key_choice: KeyChoice) {
        let mut state = self.state();
        state.key_choice = key_choice;
        self.notify(&mut state);
    }

    /// Switch listening always on or off: kept first, then applied.
    pub fn set_always_listening(&self, on: bool) -> Result<(), PortError> {
        store::write_always_listening(&self.store, on, now_ms())?;
        let mut state = self.state();
        state.always_listening_on = on;
        // Nobody is asked while it is off, so what was read is old.
        if !on && state.other_recorder.is_some() {
            state.other_recorder = Some(OtherRecorder::NotRead);
        }
        self.apply(&mut state, PushToTalkChange::Released);
        Ok(())
    }

    /// From now on always listening waits until no other application is known
    /// to record from the microphone.
    fn wait_for_recorders(&self) {
        let mut state = self.state();
        state.other_recorder = Some(OtherRecorder::NotRead);
        self.apply(&mut state, PushToTalkChange::Released);
    }

    /// Whether it matters now if another application records.
    #[cfg(any(test, target_os = "linux"))]
    fn asks_for_recorders(&self) -> bool {
        let state = self.state();
        state.always_listening_on && state.other_recorder.is_some()
    }

    /// What was read of the other applications that record. One that comes
    /// after always listening was turned off is dropped.
    #[cfg(any(test, target_os = "linux"))]
    fn on_other_recorder(&self, recorder: OtherRecorder) {
        let mut state = self.state();
        if state.always_listening_on
            && state
                .other_recorder
                .as_ref()
                .is_some_and(|known| *known != recorder)
        {
            state.other_recorder = Some(recorder);
            self.apply(&mut state, PushToTalkChange::Released);
        }
    }

    /// Keep the push-to-talk keys and start a new registration (see
    /// [`Self::begin_registration`]). None is known to be unregistered until
    /// the registering says so. Returns the new generation.
    fn keep_push_to_talk_keys(&self, keys: &[String]) -> Result<u64, PortError> {
        store::write_push_to_talk_keys(&self.store, keys, now_ms())?;
        let kept = store::read_listening_setting(&self.store)?.push_to_talk_keys;
        let mut state = self.state();
        state.system_keys.retain(|key, _| kept.contains(key));
        state.push_to_talk_keys = kept;
        state.unregistered_keys.clear();
        Ok(self.start_generation(&mut state))
    }

    /// Start a new registration of the keys (at start-up or a retry): the
    /// events of the one before no longer count and the keys held are
    /// dropped. Returns the new generation.
    fn begin_registration(&self) -> u64 {
        let mut state = self.state();
        self.start_generation(&mut state)
    }

    fn start_generation(&self, state: &mut ListeningState) -> u64 {
        state.generation += 1;
        state.held_keys.clear();
        // The change drops what was said (decision 1981), also when the toggle
        // keeps the microphone open. The toggle stays on, so `apply` starts a
        // new hold for it.
        if state.push_to_talk_on {
            state.push_to_talk_on = false;
            self.switch.push_to_talk(PushToTalkChange::Cancelled);
        }
        self.apply(state, PushToTalkChange::Cancelled);
        state.generation
    }

    /// The generation of the registration that counts now.
    #[cfg(any(test, target_os = "linux"))]
    fn generation(&self) -> u64 {
        self.state().generation
    }

    /// The events of the registration `generation` are over (its session
    /// closed): its held keys no longer count.
    #[cfg(target_os = "linux")]
    fn clear_held(&self, generation: u64) {
        let mut state = self.state();
        if state.generation == generation {
            state.held_keys.clear();
            self.apply(&mut state, PushToTalkChange::Cancelled);
        }
    }

    /// The outcome of the registration `generation`: these kept keys could not
    /// be registered, and `report` says what the system reports for the others
    /// (kept beside the rows). An older registration says nothing.
    fn set_registration(
        &self,
        generation: u64,
        unregistered: Vec<String>,
        report: SystemKeyReport,
    ) {
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        match report {
            SystemKeyReport::Reported(reported) => {
                if let Err(error) = store::write_system_keys(&self.store, &reported, false) {
                    eprintln!("heem: could not keep the keys the system reports: {error}");
                }
                state.system_keys.extend(reported);
                let kept = state.push_to_talk_keys.clone();
                state.system_keys.retain(|key, _| kept.contains(key));
            }
            // The portal said nothing: what it reported before still stands.
            SystemKeyReport::Nothing => {}
            SystemKeyReport::AppTakesKeys => {
                if let Err(error) = store::write_system_keys(&self.store, &BTreeMap::new(), true) {
                    eprintln!("heem: could not keep the keys the system reports: {error}");
                }
                state.system_keys.clear();
            }
        }
        state.unregistered_keys = unregistered;
        self.notify(&mut state);
    }

    /// The push-to-talk `key` of the registration `generation` was pressed
    /// (`held`) or let go. An older registration is ignored, and so is a press
    /// while the computer is not known to be unlocked: it is not replayed at
    /// unlock.
    pub fn push_to_talk(&self, generation: u64, key: &str, held: bool) {
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        if held {
            if !state.unlocked {
                return;
            }
            state.held_keys.insert(key.to_owned());
        } else {
            state.held_keys.remove(key);
        }
        self.apply(&mut state, PushToTalkChange::Released);
    }

    /// The toggle command was used: the microphone opens, or closes when the
    /// last use opened it. While the computer is locked it does nothing. Before
    /// the lock state was first read, one use is kept and applied if the first
    /// reading says unlocked.
    pub fn toggle_microphone(&self) {
        let mut state = self.state();
        if !state.lock_read {
            // Two uses cancel each other: only the parity is kept.
            state.pending_toggle = !state.pending_toggle;
            return;
        }
        if !state.unlocked {
            return;
        }
        state.toggled_open = !state.toggled_open;
        self.apply(&mut state, PushToTalkChange::Released);
    }

    /// The computer was locked or unlocked. Locking drops the toggle and the
    /// keys held and ends a call, so the microphone does not open again at
    /// unlock.
    pub fn on_lock_changed(&self, locked: bool) {
        let mut state = self.state();
        state.unlocked = !locked;
        state.lock_state_known = true;
        state.lock_read = true;
        let pending_toggle = std::mem::take(&mut state.pending_toggle);
        if locked {
            state.toggled_open = false;
            state.held_keys.clear();
        } else if pending_toggle {
            state.toggled_open = !state.toggled_open;
        }
        state.end_call_if_locked();
        // A lock drops a hold: what was said is not a request.
        self.apply(&mut state, PushToTalkChange::Cancelled);
    }

    /// The lock state could not be read: the computer counts as locked.
    pub fn on_lock_unreadable(&self) {
        let mut state = self.state();
        state.unlocked = false;
        state.lock_state_known = false;
        state.lock_read = true;
        state.pending_toggle = false;
        state.toggled_open = false;
        state.held_keys.clear();
        self.apply(&mut state, PushToTalkChange::Cancelled);
    }

    /// Tell the voice when the microphone has to change, and the notifier when
    /// the status has.
    ///
    /// The server is told of a hold first: pressed goes before the first
    /// frame, and the end goes before the microphone is dropped, so the frames
    /// that were ready come before it. `end` is how a hold that ends here is
    /// told: let go, or cancelled. It is not used when no hold ends.
    fn apply(&self, state: &mut ListeningState, end: PushToTalkChange) {
        let talking = state.unlocked && (!state.held_keys.is_empty() || state.toggled_open);
        if talking != state.push_to_talk_on {
            state.push_to_talk_on = talking;
            self.switch.push_to_talk(if talking {
                PushToTalkChange::Pressed
            } else {
                end
            });
        }
        let waits = state.waits_for_recorder();
        let always = state.always_listening_on && !waits;
        let wanted = talking || (state.unlocked && (always || state.call_on));
        if wanted != state.microphone_on {
            state.microphone_on = wanted;
            if !wanted && waits && state.unlocked {
                self.switch.pause();
            } else {
                self.switch.set(wanted);
            }
        }
        // The enrolment recorder needs the lock state also while listening is off.
        if state.unlocked != state.unlocked_told {
            state.unlocked_told = state.unlocked;
            self.switch.set_unlocked(state.unlocked);
        }
        self.notify(state);
    }

    fn notify(&self, state: &mut ListeningState) {
        let status = state.status();
        if state.notified.as_ref() == Some(&status) {
            return;
        }
        state.notified = Some(status.clone());
        if let Some(notifier) = &state.notifier {
            notifier(status);
        }
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The flag of the command that opens or closes the microphone.
pub const TOGGLE_MICROPHONE_FLAG: &str = "--toggle-microphone";

/// Toggles of the bound command that come before the controller exists are
/// counted (two are none) and handed over when it starts.
pub struct MicrophoneToggles(Mutex<Toggles>);

enum Toggles {
    Early { odd: bool },
    Ready(ListeningControl),
}

impl MicrophoneToggles {
    /// `first_start_has_flag`: the first start itself carried the flag.
    pub fn new(first_start_has_flag: bool) -> Self {
        Self(Mutex::new(Toggles::Early {
            odd: first_start_has_flag,
        }))
    }

    fn toggles(&self) -> MutexGuard<'_, Toggles> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The command was used. The lock is held throughout, so a toggle cannot
    /// slip in between the count and the hand-over.
    pub fn toggle(&self) {
        match &mut *self.toggles() {
            Toggles::Early { odd } => *odd = !*odd,
            Toggles::Ready(control) => control.toggle_microphone(),
        }
    }

    /// The controller exists: hand over an odd count and send every toggle on.
    pub fn attach(&self, control: ListeningControl) {
        let mut toggles = self.toggles();
        if matches!(*toggles, Toggles::Early { odd: true }) {
            control.toggle_microphone();
        }
        *toggles = Toggles::Ready(control);
    }
}

/// Start listening control in the app: the lock check, the stored push-to-talk
/// keys (a key that cannot be registered is logged and reported in the
/// status), the desktop file on Linux, and the control kept in the app's state
/// so the commands reach it. A `household` computer takes no keys.
pub fn start_in_app(
    app: &AppHandle,
    store: Arc<DeviceStore>,
    switch: ListeningSwitch,
    household: bool,
) -> Result<ListeningControl, Box<dyn Error>> {
    let control = if household {
        ListeningControl::start_household(store, switch)
    } else {
        ListeningControl::start(store, switch).map_err(|e| e.to_string())?
    };
    let emitter = app.clone();
    control.set_notifier(Arc::new(move |status| {
        if let Err(error) = emitter.emit(STATUS_EVENT, status) {
            eprintln!("heem: could not send the listening status: {error}");
        }
    }));
    // The portal knows the app by its desktop file, so it is there first.
    #[cfg(target_os = "linux")]
    desktop_file::write_in_app();
    // Before the lock check, whose first reading can open the microphone.
    if !household {
        control.wait_for_recorders();
        recorder_check::start_recorder_check(control.clone());
    }
    lock_check::start_lock_check(control.clone());
    app.manage(control.clone());
    // The keys are kept before the stored keys are taken: the portal's
    // background task finds them there.
    app.manage(shortcut::PushToTalkKeys::choose());
    let keys = app.state::<shortcut::PushToTalkKeys>();
    control.set_key_choice(keys.key_choice());
    // Not on a household computer: taking no keys would still write the
    // stored ones.
    if !household {
        keys.start(app, &control);
    }
    Ok(control)
}
