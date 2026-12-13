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
//!
//! More than one page may be served (the main window and the launcher). The
//! core has one subscription; each message is emitted to every page that
//! called `bridge_ready`, by its webview label. The core is unsubscribed
//! only when no page is left.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

use ::tauri::plugin::{Builder, TauriPlugin};
use ::tauri::webview::PageLoadEvent;
use ::tauri::{AppHandle, Emitter, Manager, Runtime, State, Webview};

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// The labels of the webviews that called `bridge_ready` and did not leave.
#[derive(Default)]
pub struct ServedPages(Mutex<BTreeSet<String>>);

impl ServedPages {
    fn labels(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Put the bridge in the app's state. Messages are held until the page calls `bridge_ready`.
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    app.manage(bridge);
}

/// Take one page off the list; the core is unsubscribed when none is left.
fn release_page(pages: &ServedPages, bridge: &Bridge, label: &str) {
    let mut labels = pages.labels();
    labels.remove(label);
    if labels.is_empty() {
        bridge.unsubscribe();
    }
}

/// The plugin that stops forwarding to a page that starts loading. It has no commands.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("heem-bridge")
        .setup(|app, _api| {
            app.manage(ServedPages::default());
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(bridge) = webview.try_state::<Bridge>()
                && let Some(pages) = webview.try_state::<ServedPages>()
            {
                release_page(&pages, &bridge, webview.label());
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
/// The calling page is added to the pages that get the messages; the first
/// page to call it starts the core's subscription.
#[::tauri::command]
pub fn bridge_ready<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
) {
    let first = {
        let mut labels = pages.labels();
        let first = labels.is_empty();
        labels.insert(webview.label().to_owned());
        first
    };
    if !first {
        return;
    }
    bridge.subscribe(move |text| {
        let Some(pages) = app.try_state::<ServedPages>() else {
            return;
        };
        let labels: Vec<String> = pages.labels().iter().cloned().collect();
        for label in labels {
            // The window may be gone while the app shuts down. Nothing to do then.
            let _ = app.emit_to(label, EVENT, text);
        }
    });
}

/// The command the page calls when it closes its bridge: `invoke("bridge_closed")`.
/// Messages wait again once no page is left, until the next `bridge_ready`.
#[::tauri::command]
pub fn bridge_closed<R: Runtime>(
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
) {
    release_page(&pages, &bridge, webview.label());
}
