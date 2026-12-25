//! The microphone during a call. The relay core knows when a call of the main
//! window starts and every way it ends, so the microphone follows the relay
//! and not the page: a page that is gone cannot leave it open.

use std::sync::Arc;

use heem_bridge::relay::RelayCore;
use tauri::{AppHandle, Manager};

use super::ListeningControl;

/// The window that shows the call.
const CALL_WINDOW: &str = "main";

/// The relay core, kept in the app's state to end a call whose page is gone.
struct CallRelay(Arc<RelayCore>);

/// Open the microphone of `control` for the calls of `relay`.
pub fn follow_calls(relay: &RelayCore, control: ListeningControl) {
    relay.on_call(move |on| control.set_call(on));
}

/// Follow the calls in the app.
pub fn follow_in_app(app: &AppHandle, relay: &Arc<RelayCore>, control: ListeningControl) {
    follow_calls(relay, control);
    app.manage(CallRelay(relay.clone()));
}

/// The page of the window `label` went away (closed or loaded again). The new
/// page knows of no call, so a call it had is ended.
pub fn page_gone(app: &AppHandle, label: &str) {
    if label != CALL_WINDOW {
        return;
    }
    if let Some(relay) = app.try_state::<CallRelay>() {
        let relay = relay.0.clone();
        tauri::async_runtime::spawn(async move { relay.end_call().await });
    }
}
