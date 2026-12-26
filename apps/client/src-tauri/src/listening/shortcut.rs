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

/// The push-to-talk keys of this desktop and how they are taken. Start-up,
/// Save and retry take turns: one runs from the new generation to the
/// published outcome before the next begins.
pub struct PushToTalkKeys {
    way: Way,
    registration: futures::lock::Mutex<()>,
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
            registration: futures::lock::Mutex::new(()),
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
            Way::Plugin => register_all(app, control, generation, &keys),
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
                    let _turn = shortcuts.registration.lock().await;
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
        // Held from the new generation to the published outcome.
        let _turn = self.registration.lock().await;
        let old_keys = control.setting().push_to_talk_keys;
        // From here on the callbacks of the old registration are ignored.
        let generation = control
            .keep_push_to_talk_keys(&unique)
            .map_err(|error| error.to_string())?;
        match self.way {
            Way::Plugin => {
                for old_key in &old_keys {
                    // A command's key was never taken by push-to-talk: it stays.
                    if let Ok(shortcut) = checked_key_combination(old_key)
                        && !command_keys::has_command(app, &shortcut)
                    {
                        // An old key that is already gone is no error.
                        let _ = app.global_shortcut().unregister(shortcut);
                    }
                }
                register_all(app, control, generation, &unique);
            }
            #[cfg(target_os = "linux")]
            Way::Portal(_) => self.bind_portal(app, control, generation, &unique).await,
        }
        Ok(())
    }
}

/// Register every key with the plugin; the ones that fail are logged and go
/// into the status.
fn register_all(app: &AppHandle, control: &ListeningControl, generation: u64, keys: &[String]) {
    let mut failed = Vec::new();
    for key in keys {
        if let Err(error) = register_push_to_talk(app, control, generation, key) {
            eprintln!("heem: could not set the push-to-talk key {key}: {error}");
            failed.push(key.clone());
        }
    }
    // The app takes these keys itself: the system reports none.
    control.set_registration(generation, failed, SystemKeyReport::AppTakesKeys);
}

/// Make the key hold the microphone open while it is pressed. A key that
/// another app has taken, or a system that does not allow global keys, is
/// an error.
fn register_push_to_talk(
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
    app.global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            control.push_to_talk(generation, &key, event.state == ShortcutState::Pressed);
        })
        .map_err(|error| error.to_string())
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
    fn text_that_is_not_a_key_is_refused() {
        assert!(checked_key_combination("Control+Banana").is_err());
    }
}
