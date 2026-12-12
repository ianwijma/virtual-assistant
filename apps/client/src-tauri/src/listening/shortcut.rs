//! Push-to-talk on a global shortcut: the microphone is open while the keys
//! are held. How the key is taken depends on the desktop, chosen once at
//! start-up:
//!
//! - Windows, macOS and Linux on X11: the app registers the key itself, with
//!   the Tauri plugin.
//! - Linux on Wayland: the GlobalShortcuts portal ([`super::portal`]).
//! - Other Linux desktops (a command bound in the desktop's own settings): not
//!   built yet.

use std::str::FromStr;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use super::ListeningControl;

/// The shortcut a text names. Two or more keys together are needed, never a
/// single letter, so typing cannot open the microphone.
fn checked_key_combination(text: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(text).map_err(|error| error.to_string())?;
    if shortcut.mods == Modifiers::empty() {
        return Err("a push-to-talk key needs a modifier, such as Control or Shift".to_owned());
    }
    Ok(shortcut)
}

/// How the push-to-talk key is taken on this desktop.
pub enum PushToTalkKeys {
    /// The app registers the key itself, with the Tauri plugin.
    Plugin,
    /// The desktop's GlobalShortcuts portal holds the key (Wayland).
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

    /// Take the stored key at start-up. A key that cannot be taken is logged
    /// and left. The portal may wait for the person, so it runs in the
    /// background.
    pub fn start(&self, app: &AppHandle, control: &ListeningControl, key: &str) {
        match self {
            Self::Plugin => {
                if let Err(error) = register_push_to_talk(app, control, key) {
                    eprintln!("heem: could not set the push-to-talk key {key}: {error}");
                }
            }
            #[cfg(target_os = "linux")]
            Self::Portal(_) => {
                let (app, control, key) = (app.clone(), control.clone(), key.to_owned());
                tauri::async_runtime::spawn(async move {
                    let keys = tauri::Manager::state::<PushToTalkKeys>(&app);
                    if let Err(error) = keys.bind_portal(&control, &key).await {
                        eprintln!("heem: could not set the push-to-talk key {key}: {error}");
                    }
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    async fn bind_portal(&self, control: &ListeningControl, key: &str) -> Result<(), String> {
        match self {
            Self::Portal(portal) => {
                checked_key_combination(key)?;
                portal.bind(control, key).await
            }
            Self::Plugin => Err("not a portal session".to_owned()),
        }
    }

    /// Change the push-to-talk key (None clears it). The new key is taken
    /// before it is kept; when it cannot be, the old key stays.
    pub async fn set(
        &self,
        app: &AppHandle,
        control: &ListeningControl,
        key: Option<String>,
    ) -> Result<(), String> {
        match self {
            Self::Plugin => set_push_to_talk_key(app, control, key),
            #[cfg(target_os = "linux")]
            Self::Portal(portal) => {
                match key.as_deref() {
                    Some(key) => {
                        checked_key_combination(key)?;
                        portal.bind(control, key).await?;
                    }
                    None => portal.clear(control).await,
                }
                control
                    .keep_push_to_talk_key(key.as_deref())
                    .map_err(|error| error.to_string())
            }
        }
    }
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
    app.global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            control.push_to_talk(event.state == ShortcutState::Pressed);
        })
        .map_err(|error| error.to_string())
}

/// Change the push-to-talk key (None clears it). The new key is registered
/// before it is kept; when it cannot be, the old key stays.
fn set_push_to_talk_key(
    app: &AppHandle,
    control: &ListeningControl,
    key: Option<String>,
) -> Result<(), String> {
    if let Some(key) = key.as_deref() {
        checked_key_combination(key)?;
    }
    let old_key = control.setting().push_to_talk_key;
    let old_shortcut = old_key
        .as_deref()
        .and_then(|text| checked_key_combination(text).ok());
    if let Some(old_shortcut) = old_shortcut {
        // An old key that is already gone is no error.
        let _ = app.global_shortcut().unregister(old_shortcut);
    }
    // A key held down at the change no longer counts.
    control.push_to_talk(false);
    if let Some(key) = key.as_deref()
        && let Err(error) = register_push_to_talk(app, control, key)
    {
        if let Some(old_key) = old_key.as_deref() {
            let _ = register_push_to_talk(app, control, old_key);
        }
        return Err(error);
    }
    control
        .keep_push_to_talk_key(key.as_deref())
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
