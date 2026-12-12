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
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use super::{KeyChoice, ListeningControl};

/// The shortcut a text names. Two or more keys together are needed, never a
/// single letter, so typing cannot open the microphone.
fn checked_key_combination(text: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(text).map_err(|error| error.to_string())?;
    if shortcut.mods == Modifiers::empty() {
        return Err("a push-to-talk key needs a modifier, such as Control or Shift".to_owned());
    }
    Ok(shortcut)
}

/// How the push-to-talk keys are taken on this desktop.
pub enum PushToTalkKeys {
    /// The app registers the keys itself, with the Tauri plugin.
    Plugin,
    /// The desktop's GlobalShortcuts portal holds the keys (Wayland).
    #[cfg(target_os = "linux")]
    Portal(super::portal::PortalKeys),
}

impl PushToTalkKeys {
    /// The way for this session: the portal on Wayland, the plugin elsewhere.
    pub fn choose() -> Self {
        #[cfg(target_os = "linux")]
        if super::portal::is_wayland_session(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        ) {
            return Self::Portal(super::portal::PortalKeys::default());
        }
        Self::Plugin
    }

    /// Who picks the keys: the app, or the desktop's own dialog.
    pub fn key_choice(&self) -> KeyChoice {
        match self {
            Self::Plugin => KeyChoice::InApp,
            #[cfg(target_os = "linux")]
            Self::Portal(_) => KeyChoice::SystemDialog,
        }
    }

    /// Take the stored keys at start-up. A key that cannot be taken is logged
    /// and shows in the status. The portal may wait for the person, so it runs
    /// in the background.
    pub fn start(&self, app: &AppHandle, control: &ListeningControl) {
        let keys = control.setting().push_to_talk_keys;
        match self {
            Self::Plugin => register_all(app, control, &keys),
            #[cfg(target_os = "linux")]
            Self::Portal(_) => {
                let (app, control) = (app.clone(), control.clone());
                tauri::async_runtime::spawn(async move {
                    let shortcuts = tauri::Manager::state::<PushToTalkKeys>(&app);
                    shortcuts.bind_portal(&control, &keys).await;
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    async fn bind_portal(&self, control: &ListeningControl, keys: &[String]) {
        let Self::Portal(portal) = self else {
            return;
        };
        let failed = match portal.bind(control, keys).await {
            Ok(()) => Vec::new(),
            Err(error) => {
                eprintln!("heem: could not set the push-to-talk keys: {error}");
                keys.to_vec()
            }
        };
        control.set_unregistered_keys(failed);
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
        let old_keys = control.setting().push_to_talk_keys;
        control
            .keep_push_to_talk_keys(&unique)
            .map_err(|error| error.to_string())?;
        match self {
            Self::Plugin => {
                for old_key in &old_keys {
                    if let Ok(shortcut) = checked_key_combination(old_key) {
                        // An old key that is already gone is no error.
                        let _ = app.global_shortcut().unregister(shortcut);
                    }
                }
                register_all(app, control, &unique);
            }
            #[cfg(target_os = "linux")]
            Self::Portal(_) => self.bind_portal(control, &unique).await,
        }
        Ok(())
    }
}

/// Register every key with the plugin; the ones that fail are logged and go
/// into the status.
fn register_all(app: &AppHandle, control: &ListeningControl, keys: &[String]) {
    let mut failed = Vec::new();
    for key in keys {
        if let Err(error) = register_push_to_talk(app, control, key) {
            eprintln!("heem: could not set the push-to-talk key {key}: {error}");
            failed.push(key.clone());
        }
    }
    control.set_unregistered_keys(failed);
}

/// Make the key hold the microphone open while it is pressed. A key that
/// another app has taken, or a system that does not allow global keys, is
/// an error.
fn register_push_to_talk(
    app: &AppHandle,
    control: &ListeningControl,
    key: &str,
) -> Result<(), String> {
    let shortcut = checked_key_combination(key)?;
    let control = control.clone();
    let key = key.to_owned();
    app.global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            control.push_to_talk(&key, event.state == ShortcutState::Pressed);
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
    fn text_that_is_not_a_key_is_refused() {
        assert!(checked_key_combination("Control+Banana").is_err());
    }
}
