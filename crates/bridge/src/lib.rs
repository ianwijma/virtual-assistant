//! The one message interface the UI talks to.
//!
//! The UI and the core swap the same envelopes that the device and the
//! server use, as JSON text. The bridge holds no logic of its own. It
//! hands each message from the UI to the [`Core`], and each message for
//! the UI to the one listener.

#[cfg(all(feature = "tauri", not(target_arch = "wasm32")))]
pub mod tauri;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_core::ports::{SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

/// What sits behind the bridge: it gets every message from the UI.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Core: SendOutsideWasm + SyncOutsideWasm {
    /// Handle one message from the UI. Messages for the UI go through `ui`.
    async fn handle(&self, envelope: Envelope, ui: &Ui);
}

/// What went wrong in the bridge.
#[derive(Debug)]
pub enum BridgeError {
    /// The text is not an envelope.
    BadJson(serde_json::Error),
    /// A message could not be turned into JSON.
    Serialise(serde_json::Error),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadJson(e) => write!(f, "not a valid envelope: {e}"),
            Self::Serialise(e) => write!(f, "could not serialise the message: {e}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BadJson(e) | Self::Serialise(e) => Some(e),
        }
    }
}

/// Gets every message for the UI, as JSON text.
pub trait Listener: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static> Listener for T {}

/// The listener, or the messages waiting for one.
#[derive(Default)]
struct Sink {
    listener: Option<Arc<dyn Listener>>,
    waiting: Vec<String>,
}

#[derive(Default)]
struct Shared {
    ids: Mutex<MessageIds>,
    sink: Mutex<Sink>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn deliver(&self, text: String) {
        let listener = {
            let mut sink = lock(&self.sink);
            match &sink.listener {
                Some(listener) => Arc::clone(listener),
                None => {
                    sink.waiting.push(text);
                    return;
                }
            }
        };
        listener(&text);
    }

    fn push(
        &self,
        make: impl FnOnce(MessageId) -> Result<Envelope, serde_json::Error>,
    ) -> Result<MessageId, BridgeError> {
        let id = lock(&self.ids).next();
        let text = make(id)
            .and_then(|envelope| envelope.to_json())
            .map_err(BridgeError::Serialise)?;
        self.deliver(text);
        Ok(id)
    }
}

/// The way to the UI. Cheap to clone; a core may keep one to push messages later.
#[derive(Clone)]
pub struct Ui {
    shared: Arc<Shared>,
}

impl Ui {
    /// Send a message to the UI.
    pub fn send<M: Message>(&self, message: &M) -> Result<MessageId, BridgeError> {
        self.shared.push(|id| Envelope::new(id, message))
    }

    /// Send a message to the UI that answers the UI's message `re`.
    pub fn reply<M: Message>(&self, re: MessageId, message: &M) -> Result<MessageId, BridgeError> {
        self.shared.push(|id| Envelope::reply(id, re, message))
    }
}

/// The bridge between the UI and the core.
#[derive(Clone)]
pub struct Bridge {
    core: Arc<dyn Core>,
    shared: Arc<Shared>,
}

impl Bridge {
    /// A bridge in front of `core`.
    pub fn new(core: Arc<dyn Core>) -> Self {
        Self {
            core,
            shared: Arc::default(),
        }
    }

    /// One message from the UI, as JSON text.
    ///
    /// Text that is not an envelope is an error. An envelope the core does
    /// not know is ignored.
    pub async fn send(&self, text: &str) -> Result<(), BridgeError> {
        let envelope = Envelope::from_json(text).map_err(BridgeError::BadJson)?;
        self.core.handle(envelope, &self.ui()).await;
        Ok(())
    }

    /// Give every message for the UI, as JSON text, to `listener`.
    ///
    /// A new listener replaces the old one. Messages made before the first
    /// listener are handed over, in order, now.
    pub fn subscribe(&self, listener: impl Listener) {
        let listener: Arc<dyn Listener> = Arc::new(listener);
        let waiting = {
            let mut sink = lock(&self.shared.sink);
            sink.listener = Some(Arc::clone(&listener));
            std::mem::take(&mut sink.waiting)
        };
        for text in waiting {
            listener(&text);
        }
    }

    /// The way to the UI.
    pub fn ui(&self) -> Ui {
        Ui {
            shared: Arc::clone(&self.shared),
        }
    }
}

/// A stand-in core: answers `health.ping` with `health.pong`, ignores the rest.
pub struct PingCore;

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Core for PingCore {
    async fn handle(&self, envelope: Envelope, ui: &Ui) {
        if envelope.is::<Ping>() {
            // Serialising an empty body cannot fail.
            let _ = ui.reply(envelope.id, &Pong {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_comes_back_as_pong() {
        let bridge = Bridge::new(Arc::new(PingCore));
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        bridge.subscribe(move |text| sink.lock().unwrap().push(text.to_owned()));

        let ping = r#"{"type":"health.ping","id":7,"body":{}}"#;
        futures::executor::block_on(bridge.send(ping)).unwrap();
        let unknown = r#"{"type":"future.thing","id":8,"body":{"a":1}}"#;
        futures::executor::block_on(bridge.send(unknown)).unwrap();
        assert!(futures::executor::block_on(bridge.send("nope")).is_err());

        let got = got.lock().unwrap();
        assert_eq!(got.len(), 1);
        let pong = Envelope::from_json(&got[0]).unwrap();
        assert!(pong.is::<Pong>());
        assert_eq!(pong.re, Some(MessageId(7)));
    }
}
