//! The one message interface the UI talks to.
//!
//! The UI and the core swap the same envelopes that the device and the
//! server use, as JSON text. The bridge holds no logic of its own. It
//! hands each message from the UI to the [`Core`], and each message for
//! the UI to the one listener.

pub mod enrolment_run;
pub mod enrolment_take;

#[cfg(all(feature = "tauri", not(target_arch = "wasm32")))]
pub mod tauri;

#[cfg(all(feature = "native-network", not(target_arch = "wasm32")))]
pub mod native_network;
pub mod playback;
pub mod relay;
pub mod spoken_loudness;

// The folder is `uniffi/`: a module of that name would clash with the crate.
#[cfg(all(feature = "android-voice", not(target_arch = "wasm32")))]
#[path = "uniffi/mod.rs"]
pub mod android_voice;

#[cfg(all(feature = "android-voice", not(target_arch = "wasm32")))]
uniffi::setup_scaffolding!();

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

/// The version of the apps: the workspace's.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What sits behind the bridge: it gets every message from the UI.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Core: SendOutsideWasm + SyncOutsideWasm {
    /// Handle one message from the UI. Messages for the UI go through `ui`. An
    /// error means that it was not done: a request of the UI is then rejected.
    async fn handle(&self, envelope: Envelope, ui: &Ui) -> Result<(), PortError>;
}

/// What went wrong in the bridge.
#[derive(Debug)]
pub enum BridgeError {
    /// The text is not an envelope.
    BadJson(serde_json::Error),
    /// A message could not be turned into JSON.
    Serialise(serde_json::Error),
    /// The core could not do what the message asks.
    NotDone(PortError),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadJson(e) => write!(f, "not a valid envelope: {e}"),
            Self::Serialise(e) => write!(f, "could not serialise the message: {e}"),
            Self::NotDone(e) => write!(f, "not done: {e}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BadJson(e) | Self::Serialise(e) => Some(e),
            Self::NotDone(e) => Some(e),
        }
    }
}

/// Gets every message for the UI, as JSON text.
pub trait Listener: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static> Listener for T {}

/// Everything the order of messages depends on, under one lock.
#[derive(Default)]
struct State {
    ids: MessageIds,
    /// Outgoing JSON text, oldest first.
    queue: VecDeque<String>,
    listener: Option<Arc<dyn Listener>>,
    /// Someone is handing the queue to the listener right now.
    draining: bool,
    /// Messages wait, as without a listener. See [`Ui::hold`].
    held: bool,
    /// Nothing is handed over any more, for good. See [`Ui::close`].
    closed: bool,
}

impl State {
    /// The next message to hand over now, and to whom.
    fn next(&mut self) -> Option<(String, Arc<dyn Listener>)> {
        if self.held {
            return None;
        }
        let listener = self.listener.clone()?;
        Some((self.queue.pop_front()?, listener))
    }

    fn queue(&mut self, text: String) {
        if !self.closed {
            self.queue.push_back(text);
        }
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    /// Hand the queue to the listener, oldest first. One caller at a time does
    /// it, so messages never overtake each other. The lock is not held while
    /// the listener runs.
    fn drain(&self) {
        {
            let mut state = lock(&self.state);
            if state.listener.is_none() || state.draining {
                return;
            }
            state.draining = true;
        }
        // If the listener panics, clear the flag so the queue does not stall.
        struct Reset<'a>(&'a Shared);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    lock(&self.0.state).draining = false;
                }
            }
        }
        let _reset = Reset(self);
        loop {
            let (text, listener) = {
                let mut state = lock(&self.state);
                // Emptiness is checked and the flag cleared under one lock,
                // so a message pushed just now is not stranded. With no
                // listener left, nothing is popped: the message waits.
                match state.next() {
                    Some(next) => next,
                    None => {
                        state.draining = false;
                        return;
                    }
                }
            };
            listener(&text);
        }
    }

    /// Queue ready-made JSON text. No id is taken from the counter.
    fn push_text(&self, text: String) {
        lock(&self.state).queue(text);
        self.drain();
    }

    fn push(
        &self,
        make: impl FnOnce(MessageId) -> Result<Envelope, serde_json::Error>,
    ) -> Result<MessageId, BridgeError> {
        let id = {
            let mut state = lock(&self.state);
            let id = state.ids.next();
            let text = make(id)
                .and_then(|envelope| envelope.to_json())
                .map_err(BridgeError::Serialise)?;
            state.queue(text);
            id
        };
        self.drain();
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

    /// Pass an envelope on to the UI as it is, with its own `id` and `re`.
    pub fn forward(&self, envelope: &Envelope) -> Result<(), BridgeError> {
        let text = envelope.to_json().map_err(BridgeError::Serialise)?;
        self.shared.push_text(text);
        Ok(())
    }

    /// Queue an envelope for the UI without handing it over yet. A caller
    /// fixes the order under its own lock and calls [`Ui::flush`] after
    /// releasing it, so the listener never runs under that lock.
    pub(crate) fn enqueue(&self, envelope: &Envelope) {
        if let Ok(text) = envelope.to_json() {
            lock(&self.shared.state).queue(text);
        }
    }

    /// Keep every message back until [`release`](Self::release) hands them
    /// over in order, or [`close`](Self::close) drops them.
    pub(crate) fn hold(&self) {
        lock(&self.shared.state).held = true;
    }

    /// Hand over what was held, and what comes from now on.
    pub(crate) fn release(&self) {
        lock(&self.shared.state).held = false;
        self.shared.drain();
    }

    /// Hand over nothing more, for good: not what waits, and not an answer
    /// that is made later.
    pub(crate) fn close(&self) {
        let mut state = lock(&self.shared.state);
        state.closed = true;
        state.queue.clear();
    }

    /// Hand what is queued to the listener, in order.
    pub(crate) fn flush(&self) {
        self.shared.drain();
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
    /// Text that is not an envelope is an error, and so is a message the core
    /// could not do. An envelope the core does not know is ignored.
    pub async fn send(&self, text: &str) -> Result<(), BridgeError> {
        let envelope = Envelope::from_json(text).map_err(BridgeError::BadJson)?;
        self.core
            .handle(envelope, &self.ui())
            .await
            .map_err(BridgeError::NotDone)
    }

    /// Give every message for the UI, as JSON text, to `listener`.
    ///
    /// A new listener replaces the old one. Messages made before the first
    /// listener are handed over, in order, now.
    pub fn subscribe(&self, listener: impl Listener) {
        lock(&self.shared.state).listener = Some(Arc::new(listener));
        self.shared.drain();
    }

    /// Remove the listener. Later messages wait in the queue until the next
    /// [`subscribe`](Self::subscribe).
    pub fn unsubscribe(&self) {
        lock(&self.shared.state).listener = None;
    }

    /// Drop what waits for the UI, but for what `stays` says.
    #[cfg_attr(not(feature = "tauri"), allow(dead_code))]
    pub(crate) fn drop_waiting(&self, stays: impl Fn(&str) -> bool) {
        lock(&self.shared.state).queue.retain(|text| stays(text));
    }

    /// Whether messages are kept back from the UI now, or for good. For what a
    /// host hands to the UI beside this bridge.
    #[cfg_attr(not(feature = "tauri"), allow(dead_code))]
    pub(crate) fn is_quiet(&self) -> bool {
        let state = lock(&self.shared.state);
        state.held || state.closed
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
    async fn handle(&self, envelope: Envelope, ui: &Ui) -> Result<(), PortError> {
        if envelope.is::<Ping>() {
            // Serialising an empty body cannot fail.
            let _ = ui.reply(envelope.id, &Pong {});
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_sent_while_draining_waits_its_turn() {
        let bridge = Bridge::new(Arc::new(PingCore));
        let ui = bridge.ui();
        // A and B wait for the listener.
        ui.send(&Pong {}).unwrap();
        ui.send(&Pong {}).unwrap();

        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        let again = bridge.ui();
        bridge.subscribe(move |text| {
            let id = Envelope::from_json(text).unwrap().id;
            sink.lock().unwrap().push(id);
            if id == MessageId(1) {
                again.send(&Pong {}).unwrap();
            }
        });
        assert_eq!(
            *got.lock().unwrap(),
            [MessageId(1), MessageId(2), MessageId(3)]
        );
    }

    #[test]
    fn messages_wait_while_unsubscribed() {
        let bridge = Bridge::new(Arc::new(PingCore));
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        bridge.subscribe(move |text| sink.lock().unwrap().push(text.to_owned()));
        bridge.unsubscribe();
        let ui = bridge.ui();
        ui.send(&Pong {}).unwrap();
        ui.send(&Pong {}).unwrap();
        assert!(got.lock().unwrap().is_empty());

        let sink = Arc::clone(&got);
        bridge.subscribe(move |text| {
            sink.lock()
                .unwrap()
                .push(Envelope::from_json(text).unwrap().id.0.to_string());
        });
        assert_eq!(*got.lock().unwrap(), ["1", "2"]);
    }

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
