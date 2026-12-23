//! The cards shown in the voice requests that are running, until the request's
//! timeline is kept and takes them.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use heem_protocol::ids::DeviceId;

use crate::voice::RequestScreen;

/// How many cards of one device wait for a timeline. A request that keeps no
/// timeline leaves its cards, and the oldest go.
const WAITING_LIMIT: usize = 32;

#[derive(Default)]
pub(super) struct RequestCards {
    waiting: Mutex<HashMap<DeviceId, Vec<RequestScreen>>>,
}

impl RequestCards {
    pub(super) fn add(&self, device: &DeviceId, card: RequestScreen) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let cards = waiting.entry(device.clone()).or_default();
        if cards.len() >= WAITING_LIMIT {
            cards.remove(0);
        }
        cards.push(card);
    }

    /// The cards shown between two times. Older ones are dropped, newer ones
    /// wait for their own request.
    pub(super) fn take(&self, device: &DeviceId, from_ms: u64, to_ms: u64) -> Vec<RequestScreen> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(cards) = waiting.get_mut(device) else {
            return Vec::new();
        };
        let taken = cards
            .iter()
            .filter(|card| (from_ms..=to_ms).contains(&card.shown_monotonic_ms))
            .copied()
            .collect();
        cards.retain(|card| card.shown_monotonic_ms > to_ms);
        taken
    }
}
