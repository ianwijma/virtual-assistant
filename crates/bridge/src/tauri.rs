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
//! core has one subscription, started by the main page; each message is
//! emitted to every page that called `bridge_ready`, by its webview label,
//! except an answer (`re`), which goes only to the page that sent the message
//! it answers. The core is unsubscribed only when no page is left.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard};

use ::tauri::plugin::{Builder, TauriPlugin};
use ::tauri::webview::PageLoadEvent;
use ::tauri::{AppHandle, Emitter, Manager, Runtime, State, Webview};

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// The label of the main window. Its page starts the core's subscription, so
/// that it gets the messages that wait from the start.
const MAIN_WINDOW: &str = "main";

/// The pages being served.
#[derive(Default)]
struct Served {
    /// The labels of the webviews that called `bridge_ready` and did not leave.
    labels: BTreeSet<String>,
    /// Whether the core's subscription is running.
    subscribed: bool,
    /// The id of each message a page sent, with the label of that page.
    asked: HashMap<u32, String>,
}

/// The pages that called `bridge_ready` and did not leave.
#[derive(Default)]
pub struct ServedPages(Mutex<Served>);

impl ServedPages {
    fn served(&self) -> MutexGuard<'_, Served> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Note which page sent the message, so its answer goes back to that page.
    fn note_sender(&self, label: &str, message: &str) {
        if let Some(id) = envelope_number(message, "id") {
            self.served().asked.insert(id, label.to_owned());
        }
    }

    /// The labels a message goes to: the page that asked, for an answer to a
    /// recorded message; every page otherwise.
    fn receivers(&self, message: &str) -> Vec<String> {
        let mut served = self.served();
        if let Some(re) = envelope_number(message, "re")
            && let Some(label) = served.asked.remove(&re)
        {
            return vec![label];
        }
        served.labels.iter().cloned().collect()
    }
}

/// A number field of the envelope's JSON text, such as `id` or `re`.
fn envelope_number(message: &str, field: &str) -> Option<u32> {
    let envelope: serde_json::Value = serde_json::from_str(message).ok()?;
    u32::try_from(envelope.get(field)?.as_u64()?).ok()
}

/// Put the bridge in the app's state. Messages are held until the page calls `bridge_ready`.
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    app.manage(bridge);
}

/// Take one page off the list; the core is unsubscribed when none is left.
fn release_page(pages: &ServedPages, bridge: &Bridge, label: &str) {
    let mut served = pages.served();
    served.labels.remove(label);
    served.asked.retain(|_, asker| asker != label);
    if served.labels.is_empty() {
        served.subscribed = false;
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
pub async fn bridge_send<R: Runtime>(
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
    message: String,
) -> Result<(), String> {
    pages.note_sender(webview.label(), &message);
    bridge.send(&message).await.map_err(|e| e.to_string())
}

/// The command the page calls once it listens: `invoke("bridge_ready")`.
/// It hands over the waiting messages, then every new one, as the event [`EVENT`].
/// The calling page is added to the pages that get the messages; the main
/// page starts the core's subscription (another page is only recorded).
#[::tauri::command]
pub fn bridge_ready<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
) {
    {
        let mut served = pages.served();
        served.labels.insert(webview.label().to_owned());
        if webview.label() != MAIN_WINDOW || served.subscribed {
            return;
        }
        served.subscribed = true;
    }
    bridge.subscribe(move |text| {
        let Some(pages) = app.try_state::<ServedPages>() else {
            return;
        };
        for label in pages.receivers(text) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_goes_only_to_the_page_that_asked() {
        let pages = ServedPages::default();
        pages.served().labels.extend(["main".into(), "launcher".into()]);
        pages.note_sender("launcher", r#"{"type":"a","id":7,"body":{}}"#);
        assert_eq!(
            pages.receivers(r#"{"type":"b","id":1,"re":7,"body":{}}"#),
            vec!["launcher".to_owned()]
        );
        // The entry is used up; other messages go to every page.
        assert_eq!(
            pages.receivers(r#"{"type":"b","id":2,"re":7,"body":{}}"#),
            vec!["launcher".to_owned(), "main".to_owned()]
        );
        assert_eq!(pages.receivers(r#"{"type":"c","id":3,"body":{}}"#).len(), 2);
    }
}
