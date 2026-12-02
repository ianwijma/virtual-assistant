//! The bridge interface built for the browser (WebAssembly).
//!
//! No logic here: it only gives the bridge to JavaScript.

// Native builds only need to compile. The browser glue is for wasm32.
#[cfg(not(target_arch = "wasm32"))]
use {heem_bridge as _, js_sys as _, wasm_bindgen as _, wasm_bindgen_futures as _};

#[cfg(target_arch = "wasm32")]
pub use browser::WasmBridge;

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::sync::Arc;

    use heem_bridge::{Bridge, Core, PingCore};
    use wasm_bindgen::prelude::*;

    /// The bridge for the page.
    #[wasm_bindgen]
    pub struct WasmBridge {
        bridge: Bridge,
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
            WasmBridge { bridge }
        }
    }

    #[wasm_bindgen]
    impl WasmBridge {
        /// `on_message` is called with the JSON text of every message for the UI.
        #[wasm_bindgen(constructor)]
        pub fn new(on_message: js_sys::Function) -> WasmBridge {
            WasmBridge::with_core(Arc::new(PingCore), on_message)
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
