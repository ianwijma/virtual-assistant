//! Push-to-talk on global shortcuts: the microphone is open while any of the
//! keys is held. How the keys are taken depends on the desktop, chosen once at
//! start-up:
//!
//! - Windows, macOS and Linux on X11: the app registers each key itself, with
//!   the Tauri plugin.
//! - Linux on Wayland: the GlobalShortcuts portal ([`super::portal`]).
//! - Any desktop: a command bound in the desktop's own settings runs the app
//!   with `--toggle-microphone`, which opens or closes the microphone
//!   ([`super::ListeningControl::toggle_microphone`]).

use std::str::FromStr;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, mpsc};

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use super::{KeyChoice, ListeningControl, SystemKeyReport};
use crate::command_keys;

/// The shortcut a text names. A key needs a modifier, so typing cannot open
/// the microphone; only F1 to F24 may be used alone (decision 1554).
pub(crate) fn checked_key_combination(text: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(text).map_err(|error| error.to_string())?;
    if shortcut.mods == Modifiers::empty() && !is_function_key(shortcut.key) {
        return Err("A key needs a modifier with it, such as Ctrl or Shift.".to_owned());
    }
    Ok(shortcut)
}

/// F1 to F24.
fn is_function_key(key: Code) -> bool {
    matches!(
        key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
            | Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
            | Code::F21
            | Code::F22
            | Code::F23
            | Code::F24
    )
}

/// How the push-to-talk keys are taken on this desktop.
enum Way {
    /// The app registers the keys itself, with the Tauri plugin.
    Plugin,
    /// The desktop's GlobalShortcuts portal holds the keys (Wayland).
    #[cfg(target_os = "linux")]
    Portal(super::portal::PortalKeys),
}

/// Held for a change of any global key of the app, those of push-to-talk and
/// those of the commands, from its check to its registration. The two check
/// each other's keys and take over what the other gave up, so one change runs
/// at a time.
pub(crate) static KEY_CHANGE_TURN: LazyLock<futures::lock::Mutex<()>> =
    LazyLock::new(Default::default);

/// Do this on the thread that runs what the keys do, in the order they came.
/// The plugin calls on the thread that also takes and lets go of keys. When a
/// key waited there for the main thread, to ask whether a window shows, while
/// the main thread waits for a key to be let go, neither would go on.
fn do_soon(work: impl FnOnce() + Send + 'static) {
    type Work = Box<dyn FnOnce() + Send>;
    static WORK: LazyLock<mpsc::Sender<Work>> = LazyLock::new(|| {
        let (sender, work) = mpsc::channel::<Work>();
        std::thread::spawn(move || {
            for work in work {
                work();
            }
        });
        sender
    });
    let _ = WORK.send(Box::new(work));
}

/// Whether one of the two is pressed on the way to the other: the same main key,
/// and the modifiers of one are all part of the other's. They are not the same.
pub(crate) fn share_a_chord(one: &Shortcut, other: &Shortcut) -> bool {
    one.key == other.key
        && one.mods != other.mods
        && (one.mods.contains(other.mods) || other.mods.contains(one.mods))
}

/// The keys the plugin holds for one owner: push-to-talk, or the commands. An
/// owner lets go of exactly what it took, whatever the settings say by then.
#[derive(Default)]
pub(crate) struct KeyGrabs(Mutex<Vec<Shortcut>>);

impl KeyGrabs {
    fn held(&self) -> MutexGuard<'_, Vec<Shortcut>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Take the key. One that another program has, or a system that does not
    /// allow global keys, is an error.
    pub fn take(
        &self,
        app: &AppHandle,
        shortcut: Shortcut,
        on_key: impl Fn(&AppHandle, ShortcutState) + Send + Sync + 'static,
    ) -> Result<(), String> {
        let on_key = Arc::new(on_key);
        app.global_shortcut()
            .on_shortcut(shortcut, move |app, _shortcut, event| {
                let (app, on_key) = (app.clone(), on_key.clone());
                do_soon(move || on_key(&app, event.state));
            })
            .map_err(|error| error.to_string())?;
        self.held().push(shortcut);
        Ok(())
    }

    /// Let go of every key. One that could not be let go stays on the list, so
    /// the next change tries it again.
    pub fn release_all(&self, app: &AppHandle) {
        // No lock is held meanwhile: the plugin waits for the main thread.
        let held = std::mem::take(&mut *self.held());
        for shortcut in held {
            self.let_go(app, shortcut);
        }
    }

    /// Whether this key is held.
    #[cfg(target_os = "linux")]
    pub fn holds(&self, shortcut: &Shortcut) -> bool {
        self.held().contains(shortcut)
    }

    /// Let go of this key, if it is held. One that could not be let go stays on
    /// the list.
    #[cfg(target_os = "linux")]
    pub fn release(&self, app: &AppHandle, shortcut: &Shortcut) {
        let held = {
            let mut held = self.held();
            let place = held.iter().position(|key| key == shortcut);
            place.map(|place| held.remove(place))
        };
        if let Some(shortcut) = held {
            self.let_go(app, shortcut);
        }
    }

    /// The key is off the list already, and no lock is held.
    fn let_go(&self, app: &AppHandle, shortcut: Shortcut) {
        let keys = app.global_shortcut();
        let released = keys.unregister(shortcut);
        // On X11 the plugin leaves its request to let go in a buffer until its
        // next request that waits for an answer. Until then the X server still
        // gives the key to this app. Asked again, the plugin first makes such a
        // request.
        #[cfg(target_os = "linux")]
        let released = released.and_then(|()| keys.unregister(shortcut));
        if let Err(error) = released {
            eprintln!("heem: could not let go of the key {shortcut}: {error}");
            self.held().push(shortcut);
        }
    }
}

/// The push-to-talk keys of this desktop and how they are taken. Start-up,
/// Save and retry take turns ([`KEY_CHANGE_TURN`]): one runs from the new
/// generation to the published outcome before the next begins.
pub struct PushToTalkKeys {
    way: Way,
    grabs: KeyGrabs,
}

impl PushToTalkKeys {
    /// The way for this session: the portal on Wayland, the plugin elsewhere.
    pub fn choose() -> Self {
        #[cfg(target_os = "linux")]
        let way = if super::portal::is_wayland_session(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        ) {
            Way::Portal(super::portal::PortalKeys::default())
        } else {
            Way::Plugin
        };
        #[cfg(not(target_os = "linux"))]
        let way = Way::Plugin;
        Self {
            way,
            grabs: KeyGrabs::default(),
        }
    }

    /// Who picks the keys: the app, or the desktop's own dialog.
    pub fn key_choice(&self) -> KeyChoice {
        match self.way {
            Way::Plugin => KeyChoice::InApp,
            #[cfg(target_os = "linux")]
            Way::Portal(_) => KeyChoice::SystemDialog,
        }
    }

    /// Take the stored keys at start-up. A key that cannot be taken is logged
    /// and shows in the status. The portal may wait for the person, so it runs
    /// in the background, in turn with Save and retry.
    pub fn start(&self, app: &AppHandle, control: &ListeningControl) {
        let keys = control.setting().push_to_talk_keys;
        let generation = control.begin_registration();
        match self.way {
            // Nothing else changes a key yet: the pages are not there.
            Way::Plugin => self.register_all(app, control, generation, &keys),
            #[cfg(target_os = "linux")]
            Way::Portal(_) => {
                // A desktop reports a talk key as up when one of its modifiers
                // is, while its main key still repeats.
                control
                    .talk_keys()
                    .set_quiet_after_release(super::talk_keys::QUIET_AFTER_RELEASE);
                // The command keys wait for this bind (see `BindGate`).
                // The guard opens the gate when the task ends, however it ends.
                let gate_guard = (!keys.is_empty()).then(|| super::portal::STARTUP_BIND.begin());
                let (app, control) = (app.clone(), control.clone());
                tauri::async_runtime::spawn(async move {
                    let _gate_guard = gate_guard;
                    let shortcuts = tauri::Manager::state::<PushToTalkKeys>(&app);
                    let _turn = KEY_CHANGE_TURN.lock().await;
                    // A Save that came first has made this registration old.
                    if control.generation() == generation {
                        shortcuts
                            .bind_portal(&app, &control, generation, &keys)
                            .await;
                    }
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    async fn bind_portal(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        generation: u64,
        keys: &[String],
    ) {
        let Way::Portal(portal) = &self.way else {
            return;
        };
        // A key that has a command already keeps it (decision 1580).
        let (taken, free): (Vec<String>, Vec<String>) = keys.iter().cloned().partition(|key| {
            checked_key_combination(key).is_ok_and(|key| command_keys::has_command(app, &key))
        });
        match portal.bind(control, generation, &free).await {
            Ok(Some(outcome)) => control.set_registration(
                generation,
                taken.into_iter().chain(outcome.unregistered).collect(),
                SystemKeyReport::Reported(outcome.system_keys),
            ),
            // A newer registration took over.
            Ok(None) => {}
            Err(error) => {
                eprintln!("heem: could not set the push-to-talk keys: {error}");
                control.set_registration(generation, keys.to_vec(), SystemKeyReport::Nothing);
            }
        }
    }

    /// Change the push-to-talk keys (an empty list clears them). Every key is
    /// checked first: one that does not parse is an error and nothing
    /// changes. Then the old keys are dropped and the new ones registered. The
    /// list is kept whole, also the keys that could not be registered: those
    /// show in the status.
    pub async fn set(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        keys: Vec<String>,
    ) -> Result<(), String> {
        let mut unique: Vec<String> = Vec::new();
        for key in keys {
            checked_key_combination(&key)?;
            if !unique.contains(&key) {
                unique.push(key);
            }
        }
        // The portal has to be able to write every key too, before anything
        // changes: the old session stays when one cannot.
        #[cfg(target_os = "linux")]
        if matches!(self.way, Way::Portal(_)) {
            for key in &unique {
                super::portal::xdg_trigger(key)?;
            }
        }
        let _turn = KEY_CHANGE_TURN.lock().await;
        if let Some(mute_key) = command_keys::mute_key(app) {
            for key in &unique {
                if share_a_chord(&checked_key_combination(key)?, &mute_key) {
                    return Err(command_keys::SHARED_CHORD.to_owned());
                }
            }
        }
        self.replace(app, control, &unique).await
    }

    /// Register the keys that are kept again. They are read in turn, so a Save
    /// that came just before is not undone.
    pub async fn try_again(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
    ) -> Result<(), String> {
        let _turn = KEY_CHANGE_TURN.lock().await;
        let keys = control.setting().push_to_talk_keys;
        self.replace(app, control, &keys).await
    }

    /// Keep and register these keys in place of the old ones. The caller holds
    /// [`KEY_CHANGE_TURN`], up to the published outcome.
    async fn replace(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        keys: &[String],
    ) -> Result<(), String> {
        // From here on the callbacks of the old registration are ignored.
        let generation = control
            .keep_push_to_talk_keys(keys)
            .map_err(|error| error.to_string())?;
        match self.way {
            Way::Plugin => {
                self.grabs.release_all(app);
                self.register_all(app, control, generation, keys);
            }
            #[cfg(target_os = "linux")]
            Way::Portal(_) => self.bind_portal(app, control, generation, keys).await,
        }
        Ok(())
    }

    /// Register every key with the plugin; the ones that fail are logged and go
    /// into the status.
    fn register_all(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        generation: u64,
        keys: &[String],
    ) {
        let mut failed = Vec::new();
        for key in keys {
            if let Err(error) = self.register(app, control, generation, key) {
                eprintln!("heem: could not set the push-to-talk key {key}: {error}");
                failed.push(key.clone());
            }
        }
        // The app takes these keys itself: the system reports none.
        control.set_registration(generation, failed, SystemKeyReport::AppTakesKeys);
    }

    /// Make the key hold the microphone open while it is pressed.
    fn register(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        generation: u64,
        key: &str,
    ) -> Result<(), String> {
        let shortcut = checked_key_combination(key)?;
        if command_keys::has_command(app, &shortcut) {
            return Err("this key has a command already".to_owned());
        }
        let control = control.clone();
        let key = key.to_owned();
        self.grabs.take(app, shortcut, move |_app, state| {
            control.push_to_talk(generation, &key, state == ShortcutState::Pressed);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_with_a_modifier_is_accepted() {
        assert!(checked_key_combination("Control+Shift+Space").is_ok());
    }

    #[test]
    fn a_single_key_is_refused() {
        assert!(checked_key_combination("A").is_err());
        assert!(checked_key_combination("Space").is_err());
    }

    #[test]
    fn a_function_key_alone_is_accepted() {
        assert!(checked_key_combination("F9").is_ok());
        assert!(checked_key_combination("F24").is_ok());
        #[cfg(target_os = "linux")]
        assert_eq!(super::super::portal::xdg_trigger("F9").unwrap(), "F9");
    }

    #[test]
    fn a_chord_is_shared_when_one_is_pressed_on_the_way_to_the_other() {
        let shares = |one: &str, other: &str| {
            let key = |text| checked_key_combination(text).unwrap();
            share_a_chord(&key(one), &key(other)) && share_a_chord(&key(other), &key(one))
        };
        assert!(shares("Control+KeyM", "Control+Shift+KeyM"));
        assert!(shares("F9", "Control+F9"));
        assert!(!shares("Control+KeyM", "Alt+KeyM"));
        assert!(!shares("Control+KeyM", "Control+Shift+Space"));
        assert!(!shares("Control+KeyM", "Control+KeyM"), "the very same");
    }

    #[test]
    fn what_the_keys_do_runs_elsewhere_and_in_order() {
        let (done, order) = mpsc::channel();
        for number in 0..20 {
            let done = done.clone();
            do_soon(move || {
                let _ = done.send((number, std::thread::current().id()));
            });
        }
        for expected in 0..20 {
            let (number, thread) = order
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            assert_eq!(number, expected);
            assert_ne!(thread, std::thread::current().id());
        }
    }

    #[test]
    fn text_that_is_not_a_key_is_refused() {
        assert!(checked_key_combination("Control+Banana").is_err());
    }
}
