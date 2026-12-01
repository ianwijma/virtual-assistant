//! In-memory fakes of the ports, for tests and the browser mock.
//!
//! They live in the library, not behind `cfg(test)`, so other crates can use them.

mod clock;
mod event_log;
mod lists;
mod network;
mod permission;
mod pose;
mod scripted_ai;
mod sound;
mod speaker_match;
mod speech_to_text;
mod storage;
mod text_to_speech;
mod tool;
mod wake_word;

pub use clock::FakeClock;
pub use event_log::MemoryEventLog;
pub use lists::FakeLists;
pub use network::{FakeConnection, FakeNetwork, ServerEnd};
pub use permission::FakePermissionCheck;
pub use pose::idle_pose;
pub use scripted_ai::ScriptedAiProvider;
pub use sound::{FakeSoundIn, FakeSoundOut};
pub use speaker_match::FakeSpeakerMatcher;
pub use speech_to_text::FakeSpeechToText;
pub use storage::MemoryStorage;
pub use text_to_speech::FakeTextToSpeech;
pub use tool::FakeTool;
pub use wake_word::FakeWakeWord;
