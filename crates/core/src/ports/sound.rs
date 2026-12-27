//! Sound in and sound out. The platform fills them in (microphone and speaker).

use heem_protocol::audio::AudioFrame;

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// The microphone.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SoundIn: SendOutsideWasm + SyncOutsideWasm {
    /// Start the microphone. Frames arrive until the stream is dropped.
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError>;
    /// Wait until every stream that was dropped, and every opening that was
    /// given up, has let go of the device. One that lets go at once has
    /// nothing to wait for.
    async fn released(&self) {}
}

/// How far playback has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackPosition {
    /// Samples played since the last stop.
    pub samples_played: u64,
    /// The delay of the output in milliseconds.
    pub output_delay_ms: u32,
}

/// The speaker.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SoundOut: SendOutsideWasm + SyncOutsideWasm {
    /// Queue frames to play.
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError>;
    /// Drop everything queued and give the final position: every sample
    /// that will still be heard counts. Used when the person interrupts.
    async fn stop(&self) -> PlaybackPosition;
    /// How far playback has got.
    fn position(&self) -> PlaybackPosition;
}
