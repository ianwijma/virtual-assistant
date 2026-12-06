//! The timings of the last requests the server answered, over all connections.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use heem_voice::stream::RequestTimeline;

/// How many finished requests' timelines are kept.
const KEPT_TIMELINES: usize = 50;

/// The last timelines of the whole server. Cloning gives another handle to
/// the same store, so a timeline outlives the connection it came from.
#[derive(Clone, Debug, Default)]
pub struct VoiceTimelines {
    kept: Arc<Mutex<VecDeque<RequestTimeline>>>,
}

impl VoiceTimelines {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep a finished request's timeline. The oldest goes when the store is full.
    pub fn push(&self, timeline: RequestTimeline) {
        let mut kept = self.kept.lock().unwrap();
        if kept.len() == KEPT_TIMELINES {
            kept.pop_front();
        }
        kept.push_back(timeline);
    }

    /// The kept timelines, oldest first.
    pub fn recent(&self) -> Vec<RequestTimeline> {
        self.kept.lock().unwrap().iter().cloned().collect()
    }
}
