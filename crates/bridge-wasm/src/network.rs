//! The browser's `Network`: one `WebSocket` to the server.
//!
//! The browser does TLS and trusts the server's certificate itself.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc;
use futures::future::{AbortHandle, Either, abortable, select};
use futures_timer::Delay;
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{PortError, Stream, boxed};
use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{BinaryType, Event, MessageEvent, WebSocket};

use crate::keep_alive::{Beat, KeepAlive, PING_EVERY, is_own_pong, ping};

/// With this many bytes still to be sent, a frame of the microphone is dropped:
/// one second of sound. They are the only binary messages of a browser.
const SOUND_WAITING_MAX: u32 = 32_000;

/// So many frames of silence after a sound that went out are never dropped: 0.8 s,
/// which goes before a mute to end what was said.
const SILENCE_KEPT_FRAMES: u32 = 40;

/// How long each step of a dial may take.
const DIAL_STEP_TIMEOUT: Duration = Duration::from_secs(10);

/// One step of a dial, given up as home being away when it takes too long.
async fn within_dial_time<T>(
    what: &str,
    step: impl Future<Output = Result<T, PortError>>,
) -> Result<T, PortError> {
    let step = std::pin::pin!(step);
    // What loses is dropped, and a dropped fetch is ended.
    match select(step, Delay::new(DIAL_STEP_TIMEOUT)).await {
        Either::Left((done, _)) => done,
        Either::Right(_) => Err(PortError::unavailable(format!("{what} took too long"))),
    }
}

/// Opens a `WebSocket` for the address it is given.
pub struct BrowserNetwork;

#[async_trait::async_trait(?Send)]
impl Network for BrowserNetwork {
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
        // Only the web app can be a saved page, older or newer than its server.
        #[cfg(feature = "saved-copy")]
        within_dial_time(
            "the server's version",
            crate::home_fetch::refuse_older_server(),
        )
        .await?;
        let socket = WebSocket::new(address)
            .map_err(|e| PortError::unavailable(format!("cannot open {address}: {e:?}")))?;
        socket.set_binary_type(BinaryType::Arraybuffer);

        let (frames_in, frames_out) = mpsc::unbounded::<Frame>();
        let (opened_in, mut opened_out) = mpsc::unbounded::<bool>();
        let keep_alive = Rc::new(RefCell::new(KeepAlive::new(js_sys::Date::now())));

        let on_open = {
            let opened = opened_in.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| {
                let _ = opened.unbounded_send(true);
            })
        };
        let on_message = {
            let frames = frames_in.clone();
            let keep_alive = Rc::clone(&keep_alive);
            Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                keep_alive.borrow_mut().hear();
                let data = event.data();
                let frame = if let Some(text) = data.as_string() {
                    if is_own_pong(&text) {
                        return;
                    }
                    Frame::Text(text)
                } else {
                    Frame::Binary(Uint8Array::new(&data).to_vec())
                };
                let _ = frames.unbounded_send(frame);
            })
        };
        let on_end = {
            let frames = frames_in.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| {
                // Before the open this is a failed connect. After it, the end.
                let _ = opened_in.unbounded_send(false);
                frames.close_channel();
            })
        };
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_end.as_ref().unchecked_ref()));
        socket.set_onerror(Some(on_end.as_ref().unchecked_ref()));
        // From here on, also when this future is dropped while it dials.
        let socket = HandledSocket {
            socket,
            _handlers: (on_open, on_message, on_end),
        };

        // Given up, the socket is dropped and so closed.
        let is_open =
            within_dial_time(address, async { Ok(opened_out.next().await == Some(true)) }).await?;
        if !is_open {
            return Err(PortError::unavailable(format!(
                "cannot connect to {address}"
            )));
        }
        // Counted from the open: the dial may have taken long.
        *keep_alive.borrow_mut() = KeepAlive::new(js_sys::Date::now());
        let (pings, pinger) = abortable(send_pings(socket.socket.clone(), keep_alive, frames_in));
        wasm_bindgen_futures::spawn_local(async move {
            let _ = pings.await;
        });
        Ok(Box::new(BrowserConnection {
            socket,
            frames: RefCell::new(Some(frames_out)),
            pinger,
            silent_frames: Cell::new(0),
        }))
    }
}

/// Pings the server until it no longer answers, and then ends the frames: the
/// browser itself may take minutes to say that the connection is gone.
async fn send_pings(
    socket: WebSocket,
    keep_alive: Rc<RefCell<KeepAlive>>,
    frames: mpsc::UnboundedSender<Frame>,
) {
    loop {
        Delay::new(PING_EVERY).await;
        let beat = keep_alive
            .borrow_mut()
            .beat(js_sys::Date::now(), socket.buffered_amount());
        match beat {
            Beat::Ping => {
                if let Some(ping) = ping() {
                    let _ = socket.send_with_str(&ping);
                }
            }
            Beat::Lost => {
                frames.close_channel();
                return;
            }
        }
    }
}

/// A `WebSocket` with its event handlers. They are taken off before they go: an
/// event that comes later, such as the `close` after an `error`, would call a
/// handler that is gone. That throws, and an uncaught error in the worker ends
/// the page's bridge.
struct HandledSocket {
    socket: WebSocket,
    _handlers: (
        Closure<dyn FnMut(Event)>,
        Closure<dyn FnMut(MessageEvent)>,
        Closure<dyn FnMut(Event)>,
    ),
}

impl Drop for HandledSocket {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        self.socket.set_onerror(None);
        // Nobody can use it any more, also when it was still connecting.
        let _ = self.socket.close();
    }
}

/// An open `WebSocket`.
struct BrowserConnection {
    socket: HandledSocket,
    frames: RefCell<Option<mpsc::UnboundedReceiver<Frame>>>,
    pinger: AbortHandle,
    /// Frames of silence since the last sound that went out.
    silent_frames: Cell<u32>,
}

impl BrowserConnection {
    /// Whether the line is too slow for this sound: old sound helps nobody.
    fn is_too_late(&self, sound: &[u8]) -> bool {
        let is_late = self.socket.socket.buffered_amount() > SOUND_WAITING_MAX;
        if sound.iter().any(|byte| *byte != 0) {
            if !is_late {
                self.silent_frames.set(0);
            }
            return is_late;
        }
        let silent_frames = self.silent_frames.get().saturating_add(1);
        self.silent_frames.set(silent_frames);
        is_late && silent_frames > SILENCE_KEPT_FRAMES
    }
}

impl Drop for BrowserConnection {
    fn drop(&mut self) {
        self.pinger.abort();
    }
}

#[async_trait::async_trait(?Send)]
impl Connection for BrowserConnection {
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        let socket = &self.socket.socket;
        match frame {
            Frame::Text(text) => socket.send_with_str(&text),
            Frame::Binary(sound) if self.is_too_late(&sound) => return Ok(()),
            Frame::Binary(bytes) => socket.send_with_u8_array(&bytes),
        }
        .map_err(|e| PortError::unavailable(format!("send failed: {e:?}")))
    }

    fn incoming(&self) -> Stream<'static, Frame> {
        match self.frames.borrow_mut().take() {
            Some(frames) => boxed(frames),
            None => boxed(futures::stream::empty()),
        }
    }

    async fn close(&self) {
        let _ = self.socket.socket.close();
    }
}
