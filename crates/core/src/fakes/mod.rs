//! In-memory fakes of the ports, for tests and the browser mock.
//!
//! They live in the library, not behind `cfg(test)`, so other crates can use them.

mod clock;
mod event_log;
mod list_tool;
mod lists;
mod network;
mod permission;
mod pose;
mod reference;
mod scripted_ai;
mod server;
mod sound;
mod speaker_match;
mod speech_to_text;
mod storage;
mod text_to_speech;
mod tool;
mod wake_word;

pub use clock::FakeClock;
pub use event_log::MemoryEventLog;
pub use list_tool::ListTool;
pub use lists::FakeLists;
pub use network::{FakeConnection, FakeNetwork, ServerEnd};
pub use permission::FakePermissionCheck;
pub use pose::idle_pose;
pub use reference::{ReferenceRun, reference_conversation};
pub use scripted_ai::ScriptedAiProvider;
pub use server::FakeServer;
pub use sound::{FakeSoundIn, FakeSoundOut};
pub use speaker_match::FakeSpeakerMatcher;
pub use speech_to_text::FakeSpeechToText;
pub use storage::MemoryStorage;
pub use text_to_speech::FakeTextToSpeech;
pub use tool::FakeTool;
pub use wake_word::FakeWakeWord;
