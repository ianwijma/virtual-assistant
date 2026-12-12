//! The commands for the settings screen: read the listening setting, switch
//! listening always on or off, and set or clear the push-to-talk key. Errors
//! come back as text.

use tauri::{AppHandle, State};

use super::shortcut::PushToTalkKeys;
use super::{ListeningControl, ListeningSetting};

/// The setting as it is now.
#[tauri::command]
pub fn listening_setting(control: State<'_, ListeningControl>) -> ListeningSetting {
    control.setting()
}

/// Switch listening always on or off.
#[tauri::command]
pub fn listening_set_always(control: State<'_, ListeningControl>, on: bool) -> Result<(), String> {
    control
        .set_always_listening(on)
        .map_err(|error| error.to_string())
}

/// Set the push-to-talk key, or clear it with none.
#[tauri::command]
pub async fn listening_set_push_to_talk_key(
    app: AppHandle,
    control: State<'_, ListeningControl>,
    keys: State<'_, PushToTalkKeys>,
    key: Option<String>,
) -> Result<(), String> {
    keys.set(&app, &control, key).await
}
