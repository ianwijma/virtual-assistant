use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use crate::ports::network::{Connection, Frame, Network};
use crate::ports::{PortError, Stream, boxed};

/// The two senders of one link. Dropping them ends both streams.
struct Link {
    to_device: Option<UnboundedSender<Frame>>,
    to_server: Option<UnboundedSender<Frame>>,
}

type SharedLink = Arc<Mutex<Link>>;

fn cut_link(link: &SharedLink) {
    let mut link = link.lock().unwrap();
    link.to_device = None;
    link.to_server = None;
}

/// A [`Network`] whose server end is held by the test.
///
/// Each `connect` makes a new link. The test takes the server end with
/// [`FakeNetwork::take_server_end`] and can cut the link with [`FakeNetwork::cut`].
#[derive(Default)]
pub struct FakeNetwork {
    latest: Mutex<Option<ServerEnd>>,
    current: Mutex<Option<SharedLink>>,
}

impl FakeNetwork {
    /// A network with no connection yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The server end of the latest connection, if the test has not taken it yet.
    pub fn take_server_end(&self) -> Option<ServerEnd> {
        self.latest.lock().unwrap().take()
    }

    /// Cut the current link. Both ends see the stream end. Connect again to get a new one.
    pub fn cut(&self) {
        if let Some(link) = self.current.lock().unwrap().as_ref() {
            cut_link(link);
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Network for FakeNetwork {
    async fn connect(&self, _address: &str) -> Result<Box<dyn Connection>, PortError> {
        let (to_device, from_server) = unbounded();
        let (to_server, from_device) = unbounded();
        let link = Arc::new(Mutex::new(Link {
            to_device: Some(to_device),
            to_server: Some(to_server),
        }));
        *self.latest.lock().unwrap() = Some(ServerEnd {
            link: link.clone(),
            from_device,
        });
        *self.current.lock().unwrap() = Some(link.clone());
        Ok(Box::new(FakeConnection {
            link,
            from_server: Mutex::new(Some(from_server)),
        }))
    }
}

/// The device end of a [`FakeNetwork`] link.
pub struct FakeConnection {
    link: SharedLink,
    from_server: Mutex<Option<UnboundedReceiver<Frame>>>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Connection for FakeConnection {
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        match &self.link.lock().unwrap().to_server {
            Some(tx) => tx
                .unbounded_send(frame)
                .map_err(|_| PortError::unavailable("link is cut")),
            None => Err(PortError::unavailable("link is cut")),
        }
    }

    fn incoming(&self) -> Stream<'static, Frame> {
        match self.from_server.lock().unwrap().take() {
            Some(rx) => boxed(rx),
            None => boxed(futures::stream::empty()),
        }
    }

    async fn close(&self) {
        cut_link(&self.link);
    }
}

/// The server end of a link. The test holds it.
pub struct ServerEnd {
    link: SharedLink,
    from_device: UnboundedReceiver<Frame>,
}

impl ServerEnd {
    /// Send a frame to the device. Fails when the link is cut.
    pub fn send(&self, frame: Frame) -> Result<(), PortError> {
        match &self.link.lock().unwrap().to_device {
            Some(tx) => tx
                .unbounded_send(frame)
                .map_err(|_| PortError::unavailable("link is cut")),
            None => Err(PortError::unavailable("link is cut")),
        }
    }

    /// The next frame from the device, if one is waiting. Never waits.
    pub fn try_recv(&mut self) -> Option<Frame> {
        self.from_device.try_recv().ok()
    }

    /// Wait for the next frame from the device. `None` when the link is cut.
    pub async fn recv(&mut self) -> Option<Frame> {
        self.from_device.next().await
    }
}
