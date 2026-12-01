//! The glue for the Tauri desktop app.
//!
//! The app does three things:
//!
//! 1. Registers the plugin: `.plugin(heem_bridge::tauri::plugin())`. It stops
//!    forwarding when a page starts loading again (a reload).
//! 2. Calls [`attach`] in `setup`.
//! 3. Registers the three commands:
//!    `tauri::generate_handler![heem_bridge::tauri::bridge_send,
//!    heem_bridge::tauri::bridge_ready, heem_bridge::tauri::bridge_closed]`.
//!
//! The page calls `bridge_ready` once it listens for [`EVENT`]; only then are
//! messages emitted. When the page closes its bridge (`bridge_closed`) or
//! reloads, forwarding stops and messages wait until the next `bridge_ready`.

use ::tauri::plugin::{Builder, TauriPlugin};
use ::tauri::webview::PageLoadEvent;
use ::tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// Put the bridge in the app's state. Messages are held until the page calls `bridge_ready`.
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    app.manage(bridge);
}

/// The plugin that stops forwarding when a page starts loading. It has no commands.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("heem-bridge")
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(bridge) = webview.try_state::<Bridge>()
            {
                bridge.unsubscribe();
            }
        })
        .build()
}

/// The command the page calls: `invoke("bridge_send", { message })`.
#[::tauri::command]
pub async fn bridge_send(bridge: State<'_, Bridge>, message: String) -> Result<(), String> {
    bridge.send(&message).await.map_err(|e| e.to_string())
}

/// The command the page calls once it listens: `invoke("bridge_ready")`.
/// It hands over the waiting messages, then every new one, as the event [`EVENT`].
/// A second call replaces the listener.
#[::tauri::command]
pub fn bridge_ready<R: Runtime>(app: AppHandle<R>, bridge: State<'_, Bridge>) {
    bridge.subscribe(move |text| {
        // The window may be gone while the app shuts down. Nothing to do then.
        let _ = app.emit(EVENT, text);
    });
}

/// The command the page calls when it closes its bridge: `invoke("bridge_closed")`.
/// Messages wait again until the next `bridge_ready`.
#[::tauri::command]
pub fn bridge_closed(bridge: State<'_, Bridge>) {
    bridge.unsubscribe();
}
