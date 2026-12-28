use std::sync::{Arc, Mutex};

use heem_protocol::audio::{AudioFrame, SPEECH_SAMPLE_RATE};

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
    /// Samples of the frames that finished playing before the queue last ran empty.
    completed: u64,
    /// When the current run of playing began.
    started_at: Option<u64>,
}

impl Queue {
    fn queued(&self) -> u64 {
        self.frames.iter().map(|f| f.samples.len() as u64).sum()
    }
}

/// The samples of speech in a millisecond.
const SAMPLES_PER_MS: u64 = SPEECH_SAMPLE_RATE as u64 / 1000;

/// A [`SoundOut`] that records frames. Playback moves with the clock, at the rate of speech.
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
                completed: 0,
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
        let queued = queue.queued();
        if self.played(&queue) >= queued {
            // The queue is empty: everything so far is done, and time counts anew.
            queue.completed = queued;
            queue.started_at = Some(self.clock.monotonic_ms());
        }
        queue.frames.extend(frames);
        Ok(())
    }

    async fn stop(&self) -> PlaybackPosition {
        let mut queue = self.queue.lock().unwrap();
        let samples_played = self.played(&queue);
        queue.frames.clear();
        queue.completed = 0;
        queue.started_at = None;
        PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        }
    }

    fn position(&self) -> PlaybackPosition {
        let queue = self.queue.lock().unwrap();
        PlaybackPosition {
            samples_played: self.played(&queue),
            output_delay_ms: 0,
        }
    }
}

impl FakeSoundOut {
    fn played(&self, queue: &Queue) -> u64 {
        match queue.started_at {
            Some(start) => {
                let passed_ms = self.clock.monotonic_ms().saturating_sub(start);
                (queue.completed + passed_ms * SAMPLES_PER_MS).min(queue.queued())
            }
            None => 0,
        }
    }
}
