//! Push-to-talk on a global shortcut: the microphone is open while the keys
//! are held.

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

/// Make the key hold the microphone open while it is pressed. A key that
/// another app has taken, or a system that does not allow global keys, is
/// an error.
pub fn register_push_to_talk(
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
pub fn set_push_to_talk_key(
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
