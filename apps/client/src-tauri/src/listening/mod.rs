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
//! After an answer the server may listen on without the wake word. The
//! microphone is then open too ([`conversation`]), from there until the
//! conversation is quiet, also when only a push-to-talk key started it.
//!
//! Listening always and listening on pause while another application records
//! from the microphone ([`recorder_check`]), on a person's own computer. A held
//! key, the toggle and a call are asked for at that moment, so they work on.
//!
//! Muted ([`ListeningControl::set_muted`]) goes before all of them: the
//! microphone stays closed, also for a held key, a call and a recording of the
//! person's voice. It is kept in memory only: the app starts unmuted. A
//! household computer has no mute here.
//!
//! The setting is kept in the device store ([`store`]). The controller here is
//! free of devices: the lock check ([`lock_check`]) and the global shortcut
//! ([`shortcut`]) tell it what happened, and it switches the voice's
//! [`ListeningSwitch`] and tells it of the holds. The settings screen reaches
//! it through [`commands`] and hears of every change through a notifier, which
//! the app turns into the `heem-listening:status` event.

pub mod call;
pub mod commands;
pub mod conversation;
pub mod desktop_file;
mod lock_check;
#[cfg(target_os = "linux")]
pub(crate) mod portal;
mod recorder_check;
pub(crate) mod shortcut;
mod store;
pub(crate) mod talk_keys;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use futures::channel::oneshot;
use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::DeviceState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

pub use lock_check::watch_lock;
use recorder_check::OtherRecorder;
pub use store::ListeningSetting;
use talk_keys::TalkKeys;

use crate::storage::DeviceStore;
use crate::voice::ListeningSwitch;

/// The event the page hears when the status changes.
const STATUS_EVENT: &str = "heem-listening:status";

/// The event the pages hear when a person wants to talk while muted. A card
/// then says that the microphone is muted.
const TALK_WHILE_MUTED_EVENT: &str = "heem-listening:talk-while-muted";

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
    /// The person muted the microphone, and nothing it hears is passed on.
    pub muted: bool,
    pub always_listening_on: bool,
    pub push_to_talk_keys: Vec<String>,
    /// Kept keys that the desktop did not register.
    pub unregistered_keys: Vec<String>,
    /// For a kept key the system reports its own key for (Wayland): that
    /// text. Keys without one are not listed.
    pub system_keys: BTreeMap<String, String>,
    /// Whether the lock state could be read.
    pub lock_state_known: bool,
    /// The computer is known to be locked.
    pub locked: bool,
    /// The other application that records while always listening, or listening on
    /// after an answer, waits for it. Empty when it has no name.
    pub paused_by: Option<String>,
    /// Whether the desktop can tell that another application records.
    pub recorders_known: bool,
    pub key_choice: KeyChoice,
    /// A push-to-talk key is held, or the toggle is on: the server listens.
    pub talk_key_on: bool,
    /// A call is on, which holds the microphone open too.
    pub call_on: bool,
    /// The microphone was told to be open, for whatever reason. Only the tray
    /// needs it.
    #[serde(skip)]
    pub microphone_open: bool,
    /// The microphone should be open, and no sound comes from it. A household
    /// computer on which none ever worked does not say so.
    pub microphone_missing: bool,
    /// There is no speaker to play on.
    pub speaker_missing: bool,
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

/// Tells the server that the open conversation is muted, or is not. Nothing else
/// tells it so. It runs under the control's lock, as [`CallEnder`] does.
type MuteTeller = Arc<dyn Fn(bool) + Send + Sync>;

/// Told when a person wants to talk while the microphone is muted.
type TalkWhileMuted = Arc<dyn Fn() + Send + Sync>;

/// What decides whether the microphone is open.
struct ListeningState {
    /// The person muted the microphone. Nothing else opens it meanwhile.
    muted: bool,
    /// The number of the last mute.
    mute_number: u64,
    /// The voice said that the mute is in effect: nothing the microphone hears
    /// is passed on any more. Only then is "muted" shown.
    mute_in_effect: bool,
    /// Somebody wanted to talk since the mute, before it was in effect.
    tell_when_muted: bool,
    /// Whether this computer can be muted: a household computer cannot, since
    /// it has no tray icon and no keys to show and undo it.
    can_mute: bool,
    /// The person muted the open conversation with its own button: the
    /// microphone is closed meanwhile. The server holds that mute too, and drops
    /// it with the conversation; this is what it was last asked, or what it
    /// said last while idle.
    conversation_muted: bool,
    /// The voice said that this mute is in effect. Only then is the server told,
    /// and its answer is what the page shows.
    conversation_mute_in_effect: bool,
    /// The person unmuted the conversation, and the server did not say yet that
    /// it is. The microphone stays closed until then, as the page says "muted".
    conversation_unmute_asked: bool,
    mute_teller: Option<MuteTeller>,
    talk_while_muted: Option<TalkWhileMuted>,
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
    /// The server is busy with a conversation of this computer: it listens,
    /// thinks or speaks.
    in_conversation: bool,
    /// The server listens on after an answer, without a key or the wake word,
    /// until the conversation is quiet.
    listens_on: bool,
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
    /// What the voice said last of the microphone. It stays while the
    /// microphone is closed, so the next press of a key shows it at once.
    microphone_missing: bool,
    /// A missing microphone is worth telling: this is a person's computer, on
    /// which somebody asked for it, or one that worked before.
    microphone_expected: bool,
    speaker_missing: bool,
    /// What the voice was last told.
    microphone_on: bool,
    /// Whether the voice was last told that a recording of the person's voice
    /// may run: the computer is unlocked and the microphone is not muted.
    recording_allowed_told: bool,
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
            muted: self.muted && self.mute_in_effect,
            always_listening_on: self.always_listening_on,
            push_to_talk_keys: self.push_to_talk_keys.clone(),
            unregistered_keys: self.unregistered_keys.clone(),
            system_keys: self.system_keys.clone(),
            lock_state_known: self.lock_state_known,
            locked: self.lock_state_known && !self.unlocked,
            // During a turn of a key it is read ahead, and nothing waits yet.
            paused_by: match &self.other_recorder {
                Some(OtherRecorder::Application(name)) if self.listens_by_itself() => {
                    Some(name.clone())
                }
                _ => None,
            },
            recorders_known: !self.listens_by_itself()
                || self.other_recorder != Some(OtherRecorder::Unreadable),
            key_choice: self.key_choice,
            talk_key_on: self.push_to_talk_on,
            call_on: self.call_on,
            microphone_open: self.microphone_on,
            microphone_missing: self.microphone_missing
                && self.microphone_on
                && (self.microphone_expected || self.call_on || self.push_to_talk_on),
            speaker_missing: self.speaker_missing,
        }
    }

    /// Whether the server is to hold the open conversation as muted: by the mute
    /// of the microphone, or by its own.
    fn is_muted_for_server(&self) -> bool {
        let by_its_own = self.conversation_muted
            && self.conversation_mute_in_effect
            && !self.conversation_unmute_asked;
        self.muted || by_its_own
    }

    fn tell_server_of_mute(&self) {
        if let Some(tell) = &self.mute_teller {
            tell(self.is_muted_for_server());
        }
    }

    /// The mute of the conversation is over. The server is not told.
    fn drop_conversation_mute(&mut self, switch: &ListeningSwitch) {
        let was_muted = std::mem::take(&mut self.conversation_muted);
        self.conversation_mute_in_effect = false;
        self.conversation_unmute_asked = false;
        if was_muted && !self.muted {
            switch.open_mute_gate();
        }
    }

    /// A person wants to talk. When the microphone is muted, gives what to call
    /// to say so, once no lock is held. A mute that is not in effect yet says it
    /// itself when it is, and not at all when it is undone first.
    fn wants_to_talk_while_muted(&mut self) -> Option<TalkWhileMuted> {
        if !self.muted || !self.unlocked {
            return None;
        }
        if !self.mute_in_effect {
            self.tell_when_muted = true;
            return None;
        }
        self.talk_while_muted.clone()
    }

    /// Tell the notifier when the status has changed.
    fn notify(&mut self) {
        let status = self.status();
        if self.notified.as_ref() == Some(&status) {
            return;
        }
        self.notified = Some(status.clone());
        if let Some(notifier) = &self.notifier {
            notifier(status);
        }
    }

    /// The microphone would be open though nobody asked for it just now: always
    /// listening is on, or the server listens on after an answer.
    fn listens_by_itself(&self) -> bool {
        self.always_listening_on || self.listens_on
    }

    /// Listening by itself waits: another application records, or it is not
    /// known that none does.
    fn waits_for_recorder(&self) -> bool {
        self.listens_by_itself()
            && !matches!(self.other_recorder, None | Some(OtherRecorder::Nobody))
    }

    /// Whether it matters now if another application records. During a
    /// conversation it is read ahead, so that it is known when the answer ends.
    fn asks_for_recorders(&self) -> bool {
        (self.always_listening_on || self.in_conversation) && self.other_recorder.is_some()
    }

    /// Nobody is asked any more, so what was read is old.
    fn forget_recorder_unless_asked(&mut self) {
        if self.other_recorder.is_some() && !self.asks_for_recorders() {
            self.other_recorder = Some(OtherRecorder::NotRead);
        }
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
    talk_keys: Arc<TalkKeys>,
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
        // Not known counts as worked before: then it is said.
        let heard_before = store.heard_a_microphone().unwrap_or(true);
        let control = Self::with_setting(store, switch, setting);
        {
            let mut state = control.state();
            state.can_mute = false;
            state.microphone_expected = heard_before;
        }
        control
    }

    fn with_setting(
        store: Arc<DeviceStore>,
        switch: ListeningSwitch,
        setting: ListeningSetting,
    ) -> Self {
        let control = Self {
            store,
            switch,
            talk_keys: Arc::default(),
            state: Arc::new(Mutex::new(ListeningState {
                muted: false,
                mute_number: 0,
                mute_in_effect: false,
                tell_when_muted: false,
                can_mute: true,
                conversation_muted: false,
                conversation_mute_in_effect: false,
                conversation_unmute_asked: false,
                mute_teller: None,
                talk_while_muted: None,
                always_listening_on: setting.always_listening_on,
                push_to_talk_keys: setting.push_to_talk_keys,
                unregistered_keys: Vec::new(),
                system_keys: setting.system_keys,
                held_keys: HashSet::new(),
                toggled_open: false,
                call_on: false,
                in_conversation: false,
                listens_on: false,
                call_ender: None,
                other_recorder: None,
                unlocked: false,
                lock_state_known: false,
                lock_read: false,
                pending_toggle: false,
                generation: 0,
                key_choice: KeyChoice::InApp,
                microphone_missing: false,
                microphone_expected: true,
                speaker_missing: false,
                microphone_on: false,
                recording_allowed_told: false,
                push_to_talk_on: false,
                notifier: None,
                notified: None,
            })),
        };
        // Weak: the switch is part of the control.
        let state = Arc::downgrade(&control.state);
        control.switch.on_mute_in_effect(move |number| {
            let Some(state) = state.upgrade() else { return };
            let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
            // One that was undone, or followed by another, says nothing.
            if state.mute_number != number {
                return;
            }
            if state.conversation_muted {
                state.conversation_mute_in_effect = true;
                state.tell_server_of_mute();
            }
            if state.muted {
                state.mute_in_effect = true;
                state.notify();
                let tell = std::mem::take(&mut state.tell_when_muted)
                    .then(|| state.talk_while_muted.clone())
                    .flatten();
                drop(state);
                if let Some(tell) = tell {
                    tell();
                }
            }
        });
        control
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

    /// The voice found that the microphone is missing, or that it works.
    pub fn on_microphone_missing(&self, missing: bool) {
        if !missing && let Err(error) = self.store.keep_heard_microphone(Timestamp(now_ms())) {
            eprintln!("heem: could not keep that a microphone works: {error}");
        }
        let mut state = self.state();
        state.microphone_missing = missing;
        state.microphone_expected |= !missing;
        self.notify(&mut state);
    }

    /// The speaker went away, or came back.
    pub fn on_speaker_missing(&self, missing: bool) {
        let mut state = self.state();
        state.speaker_missing = missing;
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
        // A call begins unmuted, unless the microphone itself is muted. Its mute
        // ends with it, on the server too.
        let was_muted = state.conversation_muted;
        state.drop_conversation_mute(&self.switch);
        if on && was_muted {
            state.tell_server_of_mute();
        }
        state.call_on = on;
        state.end_call_if_locked();
        self.apply(&mut state, PushToTalkChange::Released);
    }

    /// The server said what this computer does now, or its session ended (idle).
    /// Once it listens on after an answer, the microphone stays open until it is
    /// idle, so the person can also talk over the next answer. A household
    /// computer listens always. `muted_there` is the server's mute of the
    /// conversation: once idle it decides, so that a mute which ended with its
    /// conversation does not keep the wake word from being heard.
    pub fn on_server_state(&self, server_state: DeviceState, muted_there: bool) {
        let mut state = self.state();
        state.in_conversation = server_state != DeviceState::Idle;
        let is_idle = server_state == DeviceState::Idle;
        if !muted_there && (is_idle || state.conversation_unmute_asked) {
            state.drop_conversation_mute(&self.switch);
        }
        // The server has the mute of the microphone as the conversation's too.
        let is_muted_only_there =
            muted_there && is_idle && !state.muted && !state.conversation_muted;
        match server_state {
            // A lock ended it here: what the server still waits for is not heard.
            DeviceState::FollowUp => state.listens_on = state.unlocked,
            DeviceState::Idle => state.listens_on = false,
            _ => {}
        }
        state.forget_recorder_unless_asked();
        self.apply(&mut state, PushToTalkChange::Released);
        if is_muted_only_there {
            self.mute_conversation(&mut state);
        }
    }

    /// Whether a call that starts now is to be muted on the server.
    fn starts_calls_muted(&self) -> bool {
        self.state().is_muted_for_server()
    }

    /// The person ends the conversation: a talk key that is held, the toggle and
    /// a call no longer keep the microphone open, at once. What was said since a
    /// press is dropped. Then the server is told, behind the end of the hold.
    /// The receiver hears when that went out. Listening always goes on, for the
    /// next wake word.
    pub fn end_conversation(&self) -> oneshot::Receiver<()> {
        let mut state = self.state();
        state.toggled_open = false;
        state.pending_toggle = false;
        state.held_keys.clear();
        state.call_on = false;
        state.listens_on = false;
        state.drop_conversation_mute(&self.switch);
        self.apply(&mut state, PushToTalkChange::Cancelled);
        // Under the lock, so that a new press comes behind it.
        self.switch.end_conversation()
    }

    /// Whether the computer is known to be locked.
    pub fn known_locked(&self) -> bool {
        let state = self.state();
        state.lock_state_known && !state.unlocked
    }

    fn set_call_ender(&self, call_ender: CallEnder) {
        self.state().call_ender = Some(call_ender);
    }

    /// `mute_teller` hears of a mute that was there already too.
    fn set_mute_teller(&self, mute_teller: MuteTeller) {
        let mut state = self.state();
        if state.muted {
            mute_teller(true);
        }
        state.mute_teller = Some(mute_teller);
    }

    fn set_talk_while_muted(&self, talk_while_muted: TalkWhileMuted) {
        self.state().talk_while_muted = Some(talk_while_muted);
    }

    /// The push-to-talk keys that are down, for the other global keys.
    pub(crate) fn talk_keys(&self) -> &TalkKeys {
        &self.talk_keys
    }

    /// Mute or unmute the microphone. Muting drops a held key and the toggle,
    /// as a lock does, so unmuting does not start a hold; a call goes on, muted.
    /// Kept in memory only. It does nothing on a household computer.
    pub fn set_muted(&self, muted: bool) {
        let mut state = self.state();
        self.mute(&mut state, muted);
    }

    /// Mute the microphone, or unmute it when it is muted.
    pub fn toggle_mute(&self) {
        let mut state = self.state();
        let muted = !state.muted;
        self.mute(&mut state, muted);
    }

    fn mute(&self, state: &mut ListeningState, muted: bool) {
        if !state.can_mute || state.muted == muted {
            return;
        }
        state.muted = muted;
        if muted {
            // First of all: from here on no frame is passed on.
            state.mute_number = self.switch.close_mute_gate();
            state.toggled_open = false;
            state.pending_toggle = false;
            state.held_keys.clear();
        } else {
            // "Muted" goes off before anything can be heard.
            state.mute_in_effect = false;
            state.tell_when_muted = false;
            state.notify();
            // The conversation is unmuted with it.
            state.drop_conversation_mute(&self.switch);
            self.switch.open_mute_gate();
        }
        self.apply(state, PushToTalkChange::Cancelled);
        if muted {
            self.switch.muted(state.mute_number);
        }
        state.tell_server_of_mute();
    }

    /// Mute or unmute the open conversation only, with its own button. Nothing
    /// is captured or sent meanwhile: the server, and with it the page, hears of
    /// the mute once what was recorded has gone out, and the microphone opens
    /// again once the server says that the conversation is unmuted. The
    /// microphone keeps its own mute. Every ask is sent, also the same one
    /// again: the server drops this mute with the conversation.
    pub fn set_conversation_muted(&self, muted: bool) {
        let mut state = self.state();
        state.conversation_unmute_asked = !muted && state.conversation_muted;
        if muted && !state.conversation_muted {
            self.mute_conversation(&mut state);
        } else {
            state.tell_server_of_mute();
        }
    }

    /// From here on no frame is passed on. The voice says when the mute is in
    /// effect, and the server is told then.
    fn mute_conversation(&self, state: &mut ListeningState) {
        state.conversation_muted = true;
        state.conversation_mute_in_effect = false;
        state.mute_number = self.switch.close_mute_gate();
        self.apply(state, PushToTalkChange::Released);
        self.switch.muted(state.mute_number);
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
        state.forget_recorder_unless_asked();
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
        self.state().asks_for_recorders()
    }

    /// What was read of the other applications that record. One that comes
    /// when it no longer matters is dropped.
    #[cfg(any(test, target_os = "linux"))]
    fn on_other_recorder(&self, recorder: OtherRecorder) {
        let mut state = self.state();
        if state.asks_for_recorders() && state.other_recorder.as_ref() != Some(&recorder) {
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
        self.talk_keys.clear();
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
            self.talk_keys.clear();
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
    /// unlock. A press while muted is not replayed either, but the person is
    /// told.
    pub fn push_to_talk(&self, generation: u64, key: &str, held: bool) {
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        // Under the lock, as the clearing at a new registration is: a press of
        // an older one must not stay behind as held.
        let press_watcher = self.talk_keys.set(key, held, Instant::now());
        let tell = held.then(|| state.wants_to_talk_while_muted()).flatten();
        if !held {
            state.held_keys.remove(key);
        } else if state.unlocked && !state.muted {
            state.held_keys.insert(key.to_owned());
        }
        self.apply(&mut state, PushToTalkChange::Released);
        drop(state);
        for told in [press_watcher, tell].into_iter().flatten() {
            told();
        }
    }

    /// The toggle command was used: the microphone opens, or closes when the
    /// last use opened it. While the computer is locked it does nothing. Before
    /// the lock state was first read, one use is kept and applied if the first
    /// reading says unlocked. While muted it only tells the person so.
    pub fn toggle_microphone(&self) {
        let mut state = self.state();
        if state.muted {
            let tell = state.wants_to_talk_while_muted();
            drop(state);
            if let Some(tell) = tell {
                tell();
            }
            return;
        }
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
            state.listens_on = false;
            // The lock screen takes the keyboard: a release may never come.
            self.talk_keys.clear();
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
        state.listens_on = false;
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
        let open_allowed = state.unlocked && !state.muted;
        let talking = open_allowed && (!state.held_keys.is_empty() || state.toggled_open);
        if talking != state.push_to_talk_on {
            state.push_to_talk_on = talking;
            self.switch.push_to_talk(if talking {
                PushToTalkChange::Pressed
            } else {
                end
            });
        }
        let waits = state.waits_for_recorder();
        let by_itself = state.listens_by_itself() && !waits;
        // A hold goes on while the conversation is muted, and hears nothing.
        let wanted =
            !state.conversation_muted && open_allowed && (talking || by_itself || state.call_on);
        if wanted != state.microphone_on {
            state.microphone_on = wanted;
            // What was said before the mute still counts (decision 1493), so it
            // is ended as before a pause.
            let muted_in_listening =
                (state.muted || state.conversation_muted) && (by_itself || state.call_on);
            if !wanted && state.unlocked && (waits || muted_in_listening) {
                self.switch.pause();
            } else {
                self.switch.set(wanted);
            }
        }
        // The enrolment recorder needs this also while listening is off. A mute
        // takes the microphone from it too.
        let may_record = open_allowed && !state.conversation_muted;
        if may_record != state.recording_allowed_told {
            state.recording_allowed_told = may_record;
            self.switch.set_recording_allowed(may_record);
        }
        self.notify(state);
    }

    fn notify(&self, state: &mut ListeningState) {
        state.notify();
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
        #[cfg(target_os = "linux")]
        crate::linux::tray::refresh_soon(&emitter);
    }));
    let emitter = app.clone();
    control.set_talk_while_muted(Arc::new(move || {
        if let Err(error) = emitter.emit(TALK_WHILE_MUTED_EVENT, ()) {
            eprintln!("heem: could not say that the microphone is muted: {error}");
        }
    }));
    // The portal knows the app by its desktop file, so it is there first.
    #[cfg(target_os = "linux")]
    desktop_file::write_in_app();
    // A mute asked for by this very start, or by a second one meanwhile, holds
    // before anything can open the microphone.
    if let Some(early) = app.try_state::<crate::command_keys::EarlyRequests>() {
        early.attach_control(control.clone());
    }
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
