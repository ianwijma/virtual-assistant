//! The cards shown in voice requests, until each request's timeline is kept and
//! takes its own. Timelines are saved in tasks of their own, in any order.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use heem_protocol::ids::DeviceId;

use crate::voice::RequestScreen;

/// How many cards of one device wait for a timeline, the oldest going first,
/// and how long one waits. A request that never gets a timeline leaves its
/// cards to these.
const WAITING_LIMIT: usize = 32;
const WAITING_MS: u64 = 10 * 60 * 1000;

#[derive(Default)]
pub(super) struct RequestCards {
    waiting: Mutex<HashMap<DeviceId, Vec<RequestScreen>>>,
}

impl RequestCards {
    pub(super) fn add(&self, device: &DeviceId, card: RequestScreen) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let cards = waiting.entry(device.clone()).or_default();
        cards.retain(|old| card.shown_monotonic_ms - old.shown_monotonic_ms <= WAITING_MS);
        if cards.len() >= WAITING_LIMIT {
            cards.remove(0);
        }
        cards.push(card);
    }

    /// The cards of the request whose turn started between two times. Those of
    /// other requests stay.
    pub(super) fn take(&self, device: &DeviceId, from_ms: u64, to_ms: u64) -> Vec<RequestScreen> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(cards) = waiting.get_mut(device) else {
            return Vec::new();
        };
        let own = |card: &RequestScreen| (from_ms..=to_ms).contains(&card.turn_monotonic_ms);
        let taken = cards.iter().filter(|card| own(card)).copied().collect();
        cards.retain(|card| !own(card));
        taken
    }
}
