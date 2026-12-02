//! A small key-value store. The platform fills it in (SQLite in apps, memory in the admin panel).

use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// An async key-value store. Keys are `/`-separated paths.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Storage: SendOutsideWasm + SyncOutsideWasm {
    /// Read one value.
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, PortError>;
    /// Write several values at once, all or nothing. `None` deletes the key.
    async fn put(&self, writes: Vec<(String, Option<Vec<u8>>)>) -> Result<(), PortError>;
    /// All keys and values under a prefix, in key order.
    async fn scan(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>)>, PortError>;
}
