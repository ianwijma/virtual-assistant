use std::sync::{Arc, Mutex};

use heem_protocol::audio::AudioFrame;

use crate::ports::clock::Clock;
use crate::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use crate::ports::{PortError, Stream, boxed};

/// A [`SoundIn`] that replays a fixed list of frames, then ends.
pub struct FakeSoundIn {
    frames: Vec<AudioFrame>,
}

impl FakeSoundIn {
    /// A microphone that gives these frames.
    pub fn new(frames: Vec<AudioFrame>) -> Self {
        Self { frames }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SoundIn for FakeSoundIn {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        Ok(boxed(futures::stream::iter(self.frames.clone())))
    }
}

struct Queue {
    frames: Vec<AudioFrame>,
    started_at: Option<u64>,
}

/// A [`SoundOut`] that records frames. Playback moves with the clock, 16 samples per millisecond.
pub struct FakeSoundOut {
    clock: Arc<dyn Clock>,
    queue: Mutex<Queue>,
}

impl FakeSoundOut {
    /// A speaker that follows this clock.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            queue: Mutex::new(Queue {
                frames: Vec::new(),
                started_at: None,
            }),
        }
    }

    /// The frames queued since the last stop.
    pub fn frames(&self) -> Vec<AudioFrame> {
        self.queue.lock().unwrap().frames.clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SoundOut for FakeSoundOut {
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError> {
        let mut queue = self.queue.lock().unwrap();
        if queue.started_at.is_none() {
            queue.started_at = Some(self.clock.monotonic_ms());
        }
        queue.frames.extend(frames);
        Ok(())
    }

    async fn stop(&self) {
        let mut queue = self.queue.lock().unwrap();
        queue.frames.clear();
        queue.started_at = None;
    }

    fn position(&self) -> PlaybackPosition {
        let queue = self.queue.lock().unwrap();
        let queued: u64 = queue.frames.iter().map(|f| f.samples.len() as u64).sum();
        let played = match queue.started_at {
            Some(start) => (self.clock.monotonic_ms().saturating_sub(start) * 16).min(queued),
            None => 0,
        };
        PlaybackPosition {
            samples_played: played,
            output_delay_ms: 0,
        }
    }
}
