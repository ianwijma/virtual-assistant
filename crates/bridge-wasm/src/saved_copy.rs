//! The core of the web app: it keeps the saved copy in this browser, with the
//! device store of the installed app and the same logic around it.

use std::sync::Arc;

use heem_bridge::relay::RelayCore;
use heem_core::sync::SyncClient;
use heem_device_copy::{DeviceCopy, tell_page_of_changes};
use heem_device_store::{BrowserOpenError, DeviceStore};
use heem_protocol::device_copy::{DeviceCopySaveFailed, DeviceCopySaveFailure};
use heem_protocol::session::Capabilities;
use wasm_bindgen::prelude::*;

use crate::browser::{WasmBridge, connection_address};
use crate::browser_host::BrowserHost;
use crate::network::BrowserNetwork;

/// A JavaScript `Error` with the kind of failure in its field `reason`, as in
/// `device_copy.save_failed`.
fn open_failed(reason: DeviceCopySaveFailure, message: &str) -> JsValue {
    let error = js_sys::Error::new(message);
    if let Ok(serde_json::Value::String(reason)) = serde_json::to_value(reason) {
        // Setting a field of a new object cannot fail.
        let _ = js_sys::Reflect::set(&error, &"reason".into(), &reason.into());
    }
    error.into()
}

/// The relay on `store`, which answers the page from the device's copy. It is
/// wired as in the installed app (`relay_core_with_finder`).
// The browser has no threads, so `Send` and `Sync` do not matter.
#[allow(clippy::arc_with_non_send_sync)]
fn relay_with_copy(
    store: &Arc<DeviceStore>,
    capabilities: Capabilities,
) -> (Arc<RelayCore>, Arc<DeviceCopy>) {
    let host = Arc::new(BrowserHost::new((**store).clone()));
    let copy = Arc::new(DeviceCopy::new(store.clone(), host));
    let relay = RelayCore::new(Arc::new(BrowserNetwork), connection_address())
        .with_capabilities(capabilities)
        .with_sync(SyncClient::new(store.sync_stores()))
        .with_stores(store.clone(), store.clone())
        .with_device_copy(copy.clone())
        .with_server_message_observer({
            let copy = copy.clone();
            // The copy confirms a notification itself, once it is stored.
            move |text| {
                copy.on_server_text(text);
            }
        })
        .with_session_observer({
            let copy = copy.clone();
            move |event| copy.on_session_event(&event)
        })
        .retrying_start_address();
    (Arc::new(relay), copy)
}

#[wasm_bindgen]
impl WasmBridge {
    /// A bridge whose core keeps its state in the database `database_name` of
    /// this browser. It takes that database from an older tab. `on_message` is
    /// called with the JSON text of every message for the UI, and
    /// `capabilities_json` is what the device tells the server it can do.
    ///
    /// When the database cannot be opened it rejects with an `Error` that has
    /// the field `reason`: `full`, `no_storage`, `place_taken` or `other`.
    #[wasm_bindgen(js_name = openSavedCopy)]
    pub async fn open_saved_copy(
        on_message: js_sys::Function,
        database_name: String,
        capabilities_json: String,
    ) -> Result<WasmBridge, JsValue> {
        crate::log_lines::start();
        let capabilities: Capabilities =
            serde_json::from_str(&capabilities_json).map_err(|error| {
                let message = format!("the capabilities cannot be read: {error}");
                open_failed(DeviceCopySaveFailure::Other, &message)
            })?;
        let store = DeviceStore::open_in_browser(&database_name)
            .await
            .map_err(|BrowserOpenError { reason, message }| open_failed(reason, &message))?;
        // The browser has no threads, so `Send` and `Sync` do not matter.
        #[allow(clippy::arc_with_non_send_sync)]
        let store = Arc::new(store);
        let (relay, copy) = relay_with_copy(&store, capabilities);
        let bridge = WasmBridge::with_core(relay.clone(), on_message);
        let ui = bridge.ui();
        store.observe_save_failures({
            let relay = relay.clone();
            let ui = ui.clone();
            let copy = copy.clone();
            move |reason| {
                relay.tell_ui(&ui, &DeviceCopySaveFailed { reason });
                copy.tell_to_read_again();
            }
        });
        tell_page_of_changes(&relay, &ui, &copy);
        // Before the relay runs: a sync takes the timers in too, and the two
        // must not run at the same time.
        copy.fold_saved_timers().await;
        wasm_bindgen_futures::spawn_local(async move {
            copy.keep_up_to_date_time_each_minute().await;
        });
        wasm_bindgen_futures::spawn_local(async move { relay.run(ui).await });
        Ok(bridge)
    }
}
