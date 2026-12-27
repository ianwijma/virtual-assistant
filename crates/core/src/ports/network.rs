//! The one connection to the server. The platform fills it in (WebSocket, TLS, key pinning).

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// One message on the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    /// A JSON text message.
    Text(String),
    /// A binary message, such as audio.
    Binary(Vec<u8>),
}

/// Opens the connection to the server.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Network: SendOutsideWasm + SyncOutsideWasm {
    /// Connect to a server address. The platform does TLS and key pinning. The
    /// kind of the error says what was wrong: `Unavailable` when nothing answers,
    /// `NotFound` when what answers is not a Heem server, `Refused` when its key
    /// is not the pinned one, and `Other` when the address is not one.
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError>;
}

/// An open connection to the server.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Connection: SendOutsideWasm + SyncOutsideWasm {
    /// Send one frame.
    async fn send(&self, frame: Frame) -> Result<(), PortError>;
    /// Incoming frames. The stream ends when the connection closes.
    fn incoming(&self) -> Stream<'static, Frame>;
    /// Close the connection.
    async fn close(&self);
}
