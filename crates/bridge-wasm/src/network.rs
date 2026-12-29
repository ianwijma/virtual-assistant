//! The browser's `Network`: one `WebSocket` to the server.
//!
//! The browser does TLS and trusts the server's certificate itself.

use std::cell::RefCell;

use futures::StreamExt;
use futures::channel::mpsc;
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{PortError, Stream, boxed};
use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{BinaryType, Event, MessageEvent, WebSocket};

/// With this many bytes still to be sent, a frame of the microphone is dropped.
/// They are the only binary messages of a browser. It is one second of sound, and
/// the silence of 0.8 s that may come at once.
const SOUND_WAITING_MAX: u32 = 60_000;

/// Opens a `WebSocket` for the address it is given.
pub struct BrowserNetwork;

#[async_trait::async_trait(?Send)]
impl Network for BrowserNetwork {
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
        let socket = WebSocket::new(address)
            .map_err(|e| PortError::unavailable(format!("cannot open {address}: {e:?}")))?;
        socket.set_binary_type(BinaryType::Arraybuffer);

        let (frames_in, frames_out) = mpsc::unbounded::<Frame>();
        let (opened_in, mut opened_out) = mpsc::unbounded::<bool>();

        let on_open = {
            let opened = opened_in.clone();
            Closure::<dyn FnMut(Event)>::new(move |_| {
                let _ = opened.unbounded_send(true);
            })
        };
        let on_message = {
            let frames = frames_in.clone();
            Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let data = event.data();
                let frame = if let Some(text) = data.as_string() {
                    Frame::Text(text)
                } else {
                    Frame::Binary(Uint8Array::new(&data).to_vec())
                };
                let _ = frames.unbounded_send(frame);
            })
        };
        let on_end = Closure::<dyn FnMut(Event)>::new(move |_| {
            // Before the open this is a failed connect. After it, the end.
            let _ = opened_in.unbounded_send(false);
            frames_in.close_channel();
        });
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_end.as_ref().unchecked_ref()));
        socket.set_onerror(Some(on_end.as_ref().unchecked_ref()));
        // From here on, also when this future is dropped while it dials.
        let socket = HandledSocket {
            socket,
            _handlers: (on_open, on_message, on_end),
        };

        if opened_out.next().await != Some(true) {
            return Err(PortError::unavailable(format!(
                "cannot connect to {address}"
            )));
        }
        Ok(Box::new(BrowserConnection {
            socket,
            frames: RefCell::new(Some(frames_out)),
        }))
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
}

#[async_trait::async_trait(?Send)]
impl Connection for BrowserConnection {
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        let socket = &self.socket.socket;
        match frame {
            Frame::Text(text) => socket.send_with_str(&text),
            // The line is slower than the microphone: old sound helps nobody.
            Frame::Binary(_) if socket.buffered_amount() > SOUND_WAITING_MAX => return Ok(()),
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
