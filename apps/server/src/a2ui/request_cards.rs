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
    /// Note a card, and drop what has waited too long on any device.
    pub(super) fn add(&self, device: &DeviceId, card: RequestScreen) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let now = card.shown_monotonic_ms;
        waiting.retain(|_, cards| {
            cards.retain(|old| now.saturating_sub(old.shown_monotonic_ms) <= WAITING_MS);
            !cards.is_empty()
        });
        let cards = waiting.entry(device.clone()).or_default();
        if cards.len() >= WAITING_LIMIT {
            cards.remove(0);
        }
        cards.push(card);
    }

    /// The cards of one request. Those of other requests stay.
    pub(super) fn take(&self, device: &DeviceId, request_id: &str) -> Vec<RequestScreen> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(cards) = waiting.get_mut(device) else {
            return Vec::new();
        };
        let (taken, others): (Vec<_>, Vec<_>) = std::mem::take(cards)
            .into_iter()
            .partition(|card| card.request_id == request_id);
        if others.is_empty() {
            waiting.remove(device);
        } else {
            *cards = others;
        }
        taken
    }
}
