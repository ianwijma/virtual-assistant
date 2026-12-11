//! In-memory fakes of the ports, for tests and the browser mock.
//!
//! They live in the library, not behind `cfg(test)`, so other crates can use them.

mod clock;
mod device_timers;
mod event_log;
mod last_page;
mod list_tool;
mod lists;
mod network;
mod outbox;
mod permission;
mod pose;
mod read_positions;
mod reference;
mod saved_events;
mod scripted_ai;
mod server;
mod sign_in;
mod sound;
mod speaker_match;
mod speech_to_text;
mod text_to_speech;
mod tool;
mod wake_word;

use std::sync::Arc;

use crate::ports::storage::SyncStores;

/// The three memory stores the sync client works on. For tests only.
pub fn memory_sync_stores() -> SyncStores {
    SyncStores {
        outbox: Arc::new(MemoryOutbox::new()),
        read_positions: Arc::new(MemoryReadPositions::new()),
        saved_events: Arc::new(MemorySavedEvents::new()),
    }
}

pub use clock::FakeClock;
pub use device_timers::MemoryDeviceTimerStore;
pub use event_log::MemoryEventLog;
pub use last_page::MemoryLastPage;
pub use list_tool::ListTool;
pub use lists::FakeLists;
pub use network::{FakeConnection, FakeNetwork, ServerEnd};
pub use outbox::MemoryOutbox;
pub use permission::FakePermissionCheck;
pub use pose::idle_pose;
pub use read_positions::MemoryReadPositions;
pub use reference::{ReferenceRun, reference_conversation};
pub use saved_events::MemorySavedEvents;
pub use scripted_ai::ScriptedAiProvider;
pub use server::FakeServer;
pub use sign_in::MemorySignIn;
pub use sound::{FakeSoundIn, FakeSoundOut};
pub use speaker_match::FakeSpeakerMatcher;
pub use speech_to_text::FakeSpeechToText;
pub use text_to_speech::FakeTextToSpeech;
pub use tool::FakeTool;
pub use wake_word::FakeWakeWord;
