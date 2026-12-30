//! The bridge interface built for the browser (WebAssembly).
//!
//! No logic here: it only gives the bridge to JavaScript.

// Native builds only need to compile. The browser glue is for wasm32.
#[cfg(not(target_arch = "wasm32"))]
use {
    async_trait as _, futures as _, futures_timer as _, heem_bridge as _, heem_core as _,
    heem_protocol as _, js_sys as _, wasm_bindgen as _, wasm_bindgen_futures as _, web_sys as _,
};

#[cfg(all(feature = "saved-copy", not(target_arch = "wasm32")))]
use {heem_device_copy as _, heem_device_store as _};

#[cfg(target_arch = "wasm32")]
pub use browser::WasmBridge;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod browser_host;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod figures;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod home_fetch;

#[cfg(any(test, target_arch = "wasm32"))]
mod keep_alive;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod log_lines;

#[cfg(any(test, all(feature = "saved-copy", target_arch = "wasm32")))]
mod microphone_way;

#[cfg(target_arch = "wasm32")]
mod network;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod saved_copy;

#[cfg(any(test, all(feature = "saved-copy", target_arch = "wasm32")))]
mod speech_player;

#[cfg(target_arch = "wasm32")]
mod storage;

#[cfg(all(feature = "saved-copy", target_arch = "wasm32"))]
mod voice;

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::sync::Arc;

    use heem_bridge::relay::RelayCore;
    use heem_bridge::{Bridge, Core, Ui};
    use heem_protocol::session::Capabilities;

    use crate::network::BrowserNetwork;
    use crate::storage::TabStorage;
    use wasm_bindgen::prelude::*;

    /// The bridge for the page.
    #[wasm_bindgen]
    pub struct WasmBridge {
        bridge: Bridge,
        /// Only the web app has a voice.
        #[cfg(feature = "saved-copy")]
        pub(crate) voice: Option<Arc<crate::voice::BrowserVoice>>,
    }

    impl WasmBridge {
        /// A bridge in front of `core`. Not for JavaScript: the package that
        /// brings the real core calls this from the constructor.
        pub fn with_core(core: Arc<dyn Core>, on_message: js_sys::Function) -> WasmBridge {
            let bridge = Bridge::new(core);
            bridge.subscribe(move |text| {
                // A listener that throws must not break the bridge.
                let _ = on_message.call1(&JsValue::NULL, &JsValue::from_str(text));
            });
            WasmBridge {
                bridge,
                #[cfg(feature = "saved-copy")]
                voice: None,
            }
        }

        /// The way to the UI, for a core that sends messages of its own.
        pub(crate) fn ui(&self) -> Ui {
            self.bridge.ui()
        }
    }

    /// The server of this page, as host and port.
    pub(crate) fn page_host() -> String {
        // The page or the worker the code runs in: both have a `location`.
        js_sys::Reflect::get(&js_sys::global(), &"location".into())
            .and_then(|location| js_sys::Reflect::get(&location, &"host".into()))
            .ok()
            .and_then(|host| host.as_string())
            .unwrap_or_default()
    }

    /// Where the server of this page takes connections.
    pub(crate) fn connection_address() -> String {
        format!("wss://{}/connection", page_host())
    }

    #[wasm_bindgen]
    impl WasmBridge {
        /// The core of the admin panel, which keeps its state only for the tab.
        /// `on_message` is called with the JSON text of every message for the UI.
        /// `tab_text` is the text the page kept for the tab (or none), and
        /// `save_tab` is called with the new text after every change.
        #[wasm_bindgen(constructor)]
        pub fn new(
            on_message: js_sys::Function,
            tab_text: Option<String>,
            save_tab: js_sys::Function,
        ) -> WasmBridge {
            // The browser has no threads, so `Send` and `Sync` do not matter.
            #[allow(clippy::arc_with_non_send_sync)]
            let tab = Arc::new(TabStorage::new(tab_text, save_tab));
            #[allow(clippy::arc_with_non_send_sync)]
            let relay = Arc::new(
                RelayCore::new(Arc::new(BrowserNetwork), connection_address())
                    .with_capabilities(Capabilities {
                        screen: true,
                        text_input: true,
                        admin_panel: true,
                        ..Capabilities::default()
                    })
                    .with_stores(tab.clone(), tab)
                    .retrying_start_address(),
            );
            let bridge = WasmBridge::with_core(relay.clone(), on_message);
            let ui = bridge.ui();
            wasm_bindgen_futures::spawn_local(async move { relay.run(ui).await });
            bridge
        }

        /// One message from the UI, as JSON text. Rejects with a string on bad input.
        pub async fn send(&self, text: String) -> Result<(), JsValue> {
            let bridge = self.bridge.clone();
            bridge
                .send(&text)
                .await
                .map_err(|e| JsValue::from_str(&e.to_string()))
        }
    }
}
