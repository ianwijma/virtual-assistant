//! The tab's temporary storage, for a core that runs in a Web Worker.
//!
//! A worker cannot reach `sessionStorage`, so the page holds it. The page gives
//! the core the kept text at the start, and the core hands the whole text back
//! to the page after every write.

use std::cell::RefCell;
use std::collections::BTreeMap;

use heem_core::ports::PortError;
use heem_core::ports::storage::Storage;
use js_sys::{Array, Function, JSON, Object, Reflect};
use wasm_bindgen::JsValue;

/// An in-memory map, saved as JSON text through a JS callback on every write.
/// The text is a JSON object of keys to strings. Values are kept as UTF-8 text.
pub struct TabStorage {
    entries: RefCell<BTreeMap<String, Vec<u8>>>,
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
                    entries.insert(key, value.into_bytes());
                }
            }
        }
        Self {
            entries: RefCell::new(entries),
            save,
        }
    }

    fn text(entries: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let object = Object::new();
        for (key, value) in entries {
            let value = JsValue::from_str(&String::from_utf8_lossy(value));
            Reflect::set(&object, &JsValue::from_str(key), &value).ok()?;
        }
        JSON::stringify(&object).ok()?.as_string()
    }
}

#[async_trait::async_trait(?Send)]
impl Storage for TabStorage {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        Ok(self.entries.borrow().get(key).cloned())
    }

    async fn put(&self, writes: Vec<(String, Option<Vec<u8>>)>) -> Result<(), PortError> {
        let text = {
            let mut entries = self.entries.borrow_mut();
            for (key, value) in writes {
                match value {
                    Some(value) => entries.insert(key, value),
                    None => entries.remove(&key),
                };
            }
            Self::text(&entries)
        };
        if let Some(text) = text {
            // A callback that throws must not fail the write.
            let _ = self.save.call1(&JsValue::NULL, &JsValue::from_str(&text));
        }
        Ok(())
    }

    async fn scan(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>)>, PortError> {
        Ok(self
            .entries
            .borrow()
            .range(prefix.to_owned()..)
            .take_while(|(key, _)| key.starts_with(prefix))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect())
    }
}
