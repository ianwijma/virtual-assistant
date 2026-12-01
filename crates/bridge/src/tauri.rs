//! The glue for the Tauri desktop app.
//!
//! The app registers `tauri::generate_handler![heem_bridge::tauri::bridge_send]`
//! and calls [`attach`] in `setup`.

use ::tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// Put the bridge in the app's state and forward every message for the UI as the event [`EVENT`].
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    let handle = app.clone();
    bridge.subscribe(move |text| {
        // The window may be gone while the app shuts down. Nothing to do then.
        let _ = handle.emit(EVENT, text);
    });
    app.manage(bridge);
}

/// The command the page calls: `invoke("bridge_send", { message })`.
#[::tauri::command]
pub async fn bridge_send(bridge: State<'_, Bridge>, message: String) -> Result<(), String> {
    bridge.send(&message).await.map_err(|e| e.to_string())
}
