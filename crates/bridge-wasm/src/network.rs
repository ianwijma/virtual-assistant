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

        if opened_out.next().await != Some(true) {
            return Err(PortError::unavailable(format!(
                "cannot connect to {address}"
            )));
        }
        Ok(Box::new(BrowserConnection {
            socket,
            frames: RefCell::new(Some(frames_out)),
            _closures: vec![Box::new(on_open), Box::new(on_message), Box::new(on_end)],
        }))
    }
}

/// An open `WebSocket`. It keeps its event handlers alive.
struct BrowserConnection {
    socket: WebSocket,
    frames: RefCell<Option<mpsc::UnboundedReceiver<Frame>>>,
    _closures: Vec<Box<dyn std::any::Any>>,
}

#[async_trait::async_trait(?Send)]
impl Connection for BrowserConnection {
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        match frame {
            Frame::Text(text) => self.socket.send_with_str(&text),
            Frame::Binary(bytes) => self.socket.send_with_u8_array(&bytes),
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
        let _ = self.socket.close();
    }
}
