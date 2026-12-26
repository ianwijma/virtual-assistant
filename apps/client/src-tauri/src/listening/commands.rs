//! The commands for the settings screen: read the listening status, switch
//! listening always on or off, and set the push-to-talk keys. Errors come
//! back as text. The page hears of changes through the
//! `heem-listening:status` event.

use tauri::{AppHandle, State};

use super::shortcut::PushToTalkKeys;
use super::{ListeningControl, ListeningStatus};

/// The status as it is now.
#[tauri::command]
pub fn listening_setting(control: State<'_, ListeningControl>) -> ListeningStatus {
    control.status()
}

/// Mute or unmute the microphone.
#[tauri::command]
pub fn listening_set_muted(control: State<'_, ListeningControl>, muted: bool) {
    control.set_muted(muted);
}

/// Mute or unmute the open conversation, with its own button. The page sends
/// nothing to the server itself, so an older ask never comes after a newer one.
#[tauri::command]
pub fn listening_set_conversation_muted(control: State<'_, ListeningControl>, muted: bool) {
    control.set_conversation_muted(muted);
}

/// Switch listening always on or off.
#[tauri::command]
pub fn listening_set_always(control: State<'_, ListeningControl>, on: bool) -> Result<(), String> {
    control
        .set_always_listening(on)
        .map_err(|error| error.to_string())
}

/// Set the push-to-talk keys (an empty list clears them). A key that does not
/// parse is an error and nothing changes. A key the desktop does not register
/// is kept and shows in the status. Calling it again with the same list tries
/// again.
#[tauri::command]
pub async fn listening_set_push_to_talk_keys(
    app: AppHandle,
    control: State<'_, ListeningControl>,
    shortcuts: State<'_, PushToTalkKeys>,
    keys: Vec<String>,
) -> Result<(), String> {
    shortcuts.set(&app, &control, keys).await
}
