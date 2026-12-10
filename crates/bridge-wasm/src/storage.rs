//! The tab's temporary storage, for a core that runs in a Web Worker.
//!
//! A worker cannot reach `sessionStorage`, so the page holds it. The page gives
//! the core the kept text at the start, and the core hands the whole text back
//! to the page after every write.
//!
//! It backs two typed stores: the kept sign-in (key `sign_in`, JSON of
//! [`KeptSignIn`]) and the last page location (key `page_location`, plain text).

use std::cell::RefCell;
use std::collections::BTreeMap;

use heem_core::ports::PortError;
use heem_core::ports::storage::{KeptSignIn, LastPageStore, SignInStore};
use js_sys::{Array, Function, JSON, Object, Reflect};
use wasm_bindgen::JsValue;

/// Key of the kept sign-in: JSON `{address, pin, credential}`.
const SIGN_IN_KEY: &str = "sign_in";
/// Key of the kept page location: plain text.
const PAGE_LOCATION_KEY: &str = "page_location";

/// An in-memory map, saved as JSON text through a JS callback on every write.
/// The text is a JSON object of keys to strings.
pub struct TabStorage {
    entries: RefCell<BTreeMap<String, String>>,
    save: Function,
}

impl TabStorage {
    /// Start with the text the page kept (none or bad text: empty). `save` is
    /// called with the new JSON text after every write.
    pub fn new(initial: Option<String>, save: Function) -> Self {
        let mut entries = BTreeMap::new();
        if let Some(text) = initial
            && let Ok(parsed) = JSON::parse(&text)
            && parsed.is_object()
        {
            for entry in Object::entries(&Object::from(parsed)).iter() {
                let pair = Array::from(&entry);
                if let (Some(key), Some(value)) = (pair.get(0).as_string(), pair.get(1).as_string())
                {
                    entries.insert(key, value);
                }
            }
        }
        Self {
            entries: RefCell::new(entries),
            save,
        }
    }

    fn text(entries: &BTreeMap<String, String>) -> Option<String> {
        let object = Object::new();
        for (key, value) in entries {
            Reflect::set(&object, &JsValue::from_str(key), &JsValue::from_str(value)).ok()?;
        }
        JSON::stringify(&object).ok()?.as_string()
    }

    fn read(&self, key: &str) -> Option<String> {
        self.entries.borrow().get(key).cloned()
    }

    /// Write or remove one key, then hand the whole text to the page.
    fn write(&self, key: &str, value: Option<String>) {
        let text = {
            let mut entries = self.entries.borrow_mut();
            match value {
                Some(value) => entries.insert(key.to_owned(), value),
                None => entries.remove(key),
            };
            Self::text(&entries)
        };
        if let Some(text) = text {
            // A callback that throws must not fail the write.
            let _ = self.save.call1(&JsValue::NULL, &JsValue::from_str(&text));
        }
    }
}

#[async_trait::async_trait(?Send)]
impl SignInStore for TabStorage {
    async fn kept(&self) -> Result<Option<KeptSignIn>, PortError> {
        Ok(self
            .read(SIGN_IN_KEY)
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError> {
        let text =
            serde_json::to_string(&sign_in).map_err(|error| PortError::other(error.to_string()))?;
        self.write(SIGN_IN_KEY, Some(text));
        Ok(())
    }

    async fn forget(&self) -> Result<(), PortError> {
        self.write(SIGN_IN_KEY, None);
        Ok(())
    }
}

#[async_trait::async_trait(?Send)]
impl LastPageStore for TabStorage {
    async fn kept(&self) -> Result<Option<String>, PortError> {
        Ok(self.read(PAGE_LOCATION_KEY))
    }

    async fn keep(&self, location: String) -> Result<(), PortError> {
        self.write(PAGE_LOCATION_KEY, Some(location));
        Ok(())
    }

    async fn forget(&self) -> Result<(), PortError> {
        self.write(PAGE_LOCATION_KEY, None);
        Ok(())
    }
}
