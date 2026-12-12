//! When the desktop's microphone is open. The person chooses two ways to
//! listen: always (off at first), and push-to-talk on a global shortcut (no
//! key at first), which holds the microphone open while it is pressed. The
//! microphone is open only while the computer is known to be unlocked and one
//! of the two asks for it. A lock state that is not known counts as locked.
//!
//! The setting is kept in the device store ([`store`]). The controller here is
//! free of devices: the lock check ([`lock_check`]) and the global shortcut
//! ([`shortcut`]) tell it what happened, and it switches the voice's
//! [`ListeningSwitch`]. The settings screen will reach it through
//! [`commands`].

// Nothing in the app starts listening control yet (the wiring comes next).
#![allow(dead_code)]

pub mod commands;
mod lock_check;
#[cfg(target_os = "linux")]
mod portal;
mod shortcut;
mod store;
#[cfg(test)]
mod tests;

use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_core::ports::PortError;
use tauri::{AppHandle, Manager};

pub use store::ListeningSetting;

use crate::storage::DeviceStore;
use crate::voice::ListeningSwitch;

/// What decides whether the microphone is open.
struct ListeningState {
    /// The person's setting: listen always.
    always_listening_on: bool,
    /// The push-to-talk key that is kept, if any.
    push_to_talk_key: Option<String>,
    /// Whether the push-to-talk key is held down now.
    push_to_talk_held: bool,
    /// Whether the computer is known to be unlocked. False until the lock
    /// check says so.
    unlocked: bool,
    /// What the voice was last told.
    microphone_on: bool,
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
        Ok(Self {
            store,
            switch,
            state: Arc::new(Mutex::new(ListeningState {
                always_listening_on: setting.always_listening_on,
                push_to_talk_key: setting.push_to_talk_key,
                push_to_talk_held: false,
                unlocked: false,
                microphone_on: false,
            })),
        })
    }

    fn state(&self) -> MutexGuard<'_, ListeningState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The setting as it is now.
    pub fn setting(&self) -> ListeningSetting {
        let state = self.state();
        ListeningSetting {
            always_listening_on: state.always_listening_on,
            push_to_talk_key: state.push_to_talk_key.clone(),
        }
    }

    /// Switch listening always on or off: kept first, then applied.
    pub fn set_always_listening(&self, on: bool) -> Result<(), PortError> {
        store::write_always_listening(&self.store, on, now_ms())?;
        let mut state = self.state();
        state.always_listening_on = on;
        self.apply(&mut state);
        Ok(())
    }

    /// Keep the push-to-talk key (None clears it).
    fn keep_push_to_talk_key(&self, key: Option<&str>) -> Result<(), PortError> {
        store::write_push_to_talk_key(&self.store, key, now_ms())?;
        self.state().push_to_talk_key = key.map(str::to_owned);
        Ok(())
    }

    /// The push-to-talk key was pressed (`held`) or let go.
    pub fn push_to_talk(&self, held: bool) {
        let mut state = self.state();
        state.push_to_talk_held = held;
        self.apply(&mut state);
    }

    /// The computer was locked or unlocked.
    pub fn on_lock_changed(&self, locked: bool) {
        let mut state = self.state();
        state.unlocked = !locked;
        self.apply(&mut state);
    }

    /// Tell the voice when the microphone has to change.
    fn apply(&self, state: &mut ListeningState) {
        let wanted = state.unlocked && (state.always_listening_on || state.push_to_talk_held);
        if wanted != state.microphone_on {
            state.microphone_on = wanted;
            self.switch.set(wanted);
        }
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Start listening control in the app: the lock check, the stored push-to-talk
/// key (when it cannot be registered it is logged and left), and the control
/// kept in the app's state so the commands reach it.
pub fn start_in_app(
    app: &AppHandle,
    store: Arc<DeviceStore>,
    switch: ListeningSwitch,
) -> Result<ListeningControl, Box<dyn Error>> {
    let control = ListeningControl::start(store, switch).map_err(|e| e.to_string())?;
    lock_check::start_lock_check(control.clone());
    app.manage(control.clone());
    // The keys are kept before the stored key is taken: the portal's
    // background task finds them there.
    app.manage(shortcut::PushToTalkKeys::choose());
    if let Some(key) = control.setting().push_to_talk_key {
        app.state::<shortcut::PushToTalkKeys>()
            .start(app, &control, &key);
    }
    Ok(control)
}
