//! Sound on the device's connection: binary messages in and out of the voice loop, and
//! the voices that run in the cloud.

mod cloud_speech;
mod cloud_voices;
mod frames;
mod session;
mod timelines;

#[cfg(test)]
mod tests;

pub use cloud_speech::{
    CloudSpeech, CloudVoiceTest, MakeCloudEngine, OwnVoice, real_cloud_engines,
};
pub use cloud_voices::{AskForVoices, CloudCompany, CloudVoices};
pub use frames::{FrameError, MICROPHONE_FRAME_BYTES, decode_microphone, encode_speech};
pub use session::{VoiceParts, VoiceSession, VoiceSink};
pub use timelines::{
    RequestDetails, RequestDetailsSource, RequestScreen, RequestScreens, RequestToolCall,
    VoiceTimelines, WordsPlace,
};
