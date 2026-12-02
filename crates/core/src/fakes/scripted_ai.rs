use std::collections::VecDeque;
use std::sync::Mutex;

use crate::ports::ai::{AiEvent, AiProvider, AiRequest};
use crate::ports::{PortError, Stream, boxed};

/// An [`AiProvider`] that streams scripted turns in order and records the requests it got.
pub struct ScriptedAiProvider {
    turns: Mutex<VecDeque<Vec<AiEvent>>>,
    requests: Mutex<Vec<AiRequest>>,
}

impl ScriptedAiProvider {
    /// A provider that answers its n-th request with the n-th turn.
    pub fn new(turns: Vec<Vec<AiEvent>>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// Every request received so far.
    pub fn requests(&self) -> Vec<AiRequest> {
        self.requests.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl AiProvider for ScriptedAiProvider {
    async fn stream(&self, request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError> {
        self.requests.lock().unwrap().push(request);
        let turn = self
            .turns
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| PortError::other("no scripted turn left"))?;
        Ok(boxed(futures::stream::iter(turn)))
    }
}
