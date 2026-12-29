//! Finds out that home went away without closing the connection.
//!
//! A browser gives a page no WebSocket ping, so this one is a message of the
//! protocol, which the server answers.

use std::time::Duration;

use heem_protocol::health::{Ping, Pong};
use heem_protocol::{Envelope, MessageId};

/// A ping is sent this often.
pub const PING_EVERY: Duration = Duration::from_secs(15);

/// This many pings without an answer, one `PING_EVERY` apart, and the connection
/// is lost: 30 seconds after the first of them.
const UNANSWERED_PINGS: u32 = 2;

/// The id of every ping. The core counts its own ids up from 1.
const PING_ID: MessageId = MessageId(u32::MAX);

/// What to do now.
#[derive(Debug, PartialEq)]
pub enum Beat {
    Ping,
    Lost,
}

/// What was heard since the last beat.
pub struct KeepAlive {
    beat_at_ms: f64,
    heard: bool,
    unanswered_pings: u32,
    waiting_bytes: u32,
}

impl KeepAlive {
    pub fn new(now_ms: f64) -> Self {
        Self {
            beat_at_ms: now_ms,
            heard: false,
            unanswered_pings: 0,
            waiting_bytes: 0,
        }
    }

    /// The server sent something.
    pub fn hear(&mut self) {
        self.heard = true;
    }

    /// Called every `PING_EVERY`. `waiting_bytes` is what the browser still has to
    /// send: a large message that is on its way holds the ping up.
    pub fn beat(&mut self, now_ms: f64, waiting_bytes: u32) -> Beat {
        // The browser held this page still. An answer may wait to be read.
        let was_paused = now_ms - self.beat_at_ms > 2.0 * PING_EVERY.as_millis() as f64;
        let is_uploading = waiting_bytes < self.waiting_bytes;
        if self.heard || was_paused || is_uploading {
            self.unanswered_pings = 0;
        }
        self.beat_at_ms = now_ms;
        self.heard = false;
        self.waiting_bytes = waiting_bytes;
        if self.unanswered_pings >= UNANSWERED_PINGS {
            return Beat::Lost;
        }
        self.unanswered_pings += 1;
        Beat::Ping
    }
}

/// The ping as text for the connection.
pub fn ping() -> Option<String> {
    Envelope::new(PING_ID, &Ping {}).ok()?.to_json().ok()
}

/// Whether this is the answer to a ping of ours, which the core did not ask for.
pub fn is_own_pong(text: &str) -> bool {
    // Looked at first, so that a large message is not read twice.
    text.len() < 200
        && Envelope::from_json(text)
            .is_ok_and(|message| message.is::<Pong>() && message.re == Some(PING_ID))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_MS: f64 = 15_000.0;

    /// The beats at these times, with nothing heard in between.
    fn beats(alive: &mut KeepAlive, from: u32, waiting_bytes: &[u32]) -> Vec<Beat> {
        (from..)
            .zip(waiting_bytes)
            .map(|(beat, waiting)| alive.beat(f64::from(beat) * EVERY_MS, *waiting))
            .collect()
    }

    #[test]
    fn a_silent_server_is_lost_30_seconds_after_the_first_ping() {
        let mut alive = KeepAlive::new(0.0);
        assert_eq!(
            beats(&mut alive, 1, &[0, 0, 0]),
            [Beat::Ping, Beat::Ping, Beat::Lost]
        );
    }

    #[test]
    fn anything_heard_starts_the_count_again() {
        let mut alive = KeepAlive::new(0.0);
        beats(&mut alive, 1, &[0, 0]);
        alive.hear();
        assert_eq!(
            beats(&mut alive, 3, &[0, 0, 0]),
            [Beat::Ping, Beat::Ping, Beat::Lost]
        );
    }

    #[test]
    fn a_page_that_was_held_still_asks_again_first() {
        let mut alive = KeepAlive::new(0.0);
        beats(&mut alive, 1, &[0, 0]);
        assert_eq!(beats(&mut alive, 40, &[0]), [Beat::Ping]);
    }

    #[test]
    fn a_large_message_on_its_way_is_not_silence() {
        let mut alive = KeepAlive::new(0.0);
        let sending = beats(&mut alive, 1, &[900, 600, 300, 100]);
        assert!(sending.iter().all(|beat| *beat == Beat::Ping));
        // Nothing leaves any more.
        assert_eq!(beats(&mut alive, 5, &[100, 150]), [Beat::Ping, Beat::Lost]);
    }

    #[test]
    fn only_the_answer_to_our_own_ping_is_kept_from_the_core() {
        let sent = Envelope::from_json(&ping().unwrap()).unwrap();
        let answer = |re| {
            Envelope::reply(MessageId(4), re, &Pong {})
                .unwrap()
                .to_json()
                .unwrap()
        };
        assert!(is_own_pong(&answer(sent.id)));
        assert!(!is_own_pong(&answer(MessageId(7))));
        assert!(!is_own_pong("not a message"));
    }
}
