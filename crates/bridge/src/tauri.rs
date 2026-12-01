//! The glue for the Tauri desktop app.
//!
//! The app registers
//! `tauri::generate_handler![heem_bridge::tauri::bridge_send, heem_bridge::tauri::bridge_ready]`
//! and calls [`attach`] in `setup`. The page calls `bridge_ready` once it
//! listens for [`EVENT`]; only then are messages emitted, so none is lost.

use ::tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// Put the bridge in the app's state. Messages are held until the page calls `bridge_ready`.
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    app.manage(bridge);
}

/// The command the page calls: `invoke("bridge_send", { message })`.
#[::tauri::command]
pub async fn bridge_send(bridge: State<'_, Bridge>, message: String) -> Result<(), String> {
    bridge.send(&message).await.map_err(|e| e.to_string())
}

/// The command the page calls once it listens: `invoke("bridge_ready")`.
/// It hands over the waiting messages, then every new one, as the event [`EVENT`].
/// A second call (a page reload) replaces the listener.
#[::tauri::command]
pub fn bridge_ready<R: Runtime>(app: AppHandle<R>, bridge: State<'_, Bridge>) {
    bridge.subscribe(move |text| {
        // The window may be gone while the app shuts down. Nothing to do then.
        let _ = app.emit(EVENT, text);
    });
}
