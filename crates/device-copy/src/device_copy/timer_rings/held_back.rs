//! What is due and is not told yet, because another device may have rung it.
//!
//! A program that stood still, such as in a laptop that slept, finds a ring that
//! fell due meanwhile. Home may have rung it elsewhere, and somebody may have
//! stopped it. So it is held back until home answers a question that was asked
//! after that: a `health.ping`. Home handles the messages of a connection in
//! order, and this one goes after the `sync.follow`. So the events home had then
//! are here, and folded, before its answer is.
//!
//! Without an answer it is told all the same: a ring too many is better than none.
//! That is [`GRACE_MS`] after home was connected last, so that a slow line has the
//! time to bring what home has, and never later than [`HELD_AT_MOST_MS`].
//!
//! No connection is ended here. One that is dead and looks open is ended by the
//! keep-alive of the browser, which knows a slow line from a silent one.

use heem_bridge::relay::SessionId;
use heem_protocol::MessageId;
use heem_protocol::device_copy::DeviceTimerRings;
use heem_protocol::ids::Timestamp;

/// A ring seen this long after it was due fell due while nobody looked. It is more
/// than the longest wait between two looks, and less than home waits before it
/// rings another device.
pub(super) const SEEN_LATE_MS: i64 = 5_000;

/// How long a ring is held back without a connection. After a wake-up the network
/// needs a few seconds, and the relay tries again at each look meanwhile.
pub(super) const GRACE_MS: i64 = 15_000;

/// How long a ring is held back at most. After a sleep the keep-alive needs up to
/// 45 seconds to end a connection that is dead, and then a new one is made. It is
/// also about a megabyte on the slowest line that is supported.
pub(super) const HELD_AT_MOST_MS: i64 = 60_000;

/// A browser that slows a page down lets it look once a minute. A longer pause is
/// a sleep.
const SLOWED_DOWN_MS: i64 = 90_000;

/// Why a ring is, or was, held back.
#[derive(Clone, Copy)]
struct Held {
    since: Timestamp,
    /// The question home has to answer first.
    question: u64,
    /// It was told: a home that comes later does not take it back.
    is_over: bool,
}

/// A ring that is due and was not heard, as it was seen before.
struct SeenRing {
    timer_id: String,
    due_at: Timestamp,
    due_since: Timestamp,
    held: Option<Held>,
}

/// The last question to home.
struct Asked {
    question: u64,
    session: SessionId,
    ping: MessageId,
}

#[derive(Default)]
pub(super) struct HeldBack {
    seen: Vec<SeenRing>,
    /// When the rings were looked at last, and whether home was connected.
    last_look: Option<(Timestamp, bool)>,
    /// The last look at which home was connected.
    connected_at: Option<Timestamp>,
    /// The number of the newest question that has to be answered.
    question: u64,
    /// The newest one home answered.
    answered: u64,
    asked: Option<Asked>,
    /// The connection on which the follow has gone out.
    followed: Option<SessionId>,
}

impl HeldBack {
    /// Take the rings that are held back out of `rings`, the ones at `now`.
    pub(super) fn take_out(
        &mut self,
        rings: &mut DeviceTimerRings,
        now: Timestamp,
        is_connected: bool,
    ) {
        let (pause_ms, was_connected) =
            self.last_look.map_or((i64::MAX, false), |(at, connected)| {
                (now.0 - at.0, connected)
            });
        self.last_look = Some((now, is_connected));
        // A clock that was set back makes nothing longer, here and below.
        self.connected_at = if is_connected {
            Some(now)
        } else {
            self.connected_at.map(|at| at.min(now))
        };
        // Without home and only slowed down, it goes on as a page that runs
        // normally without home: that one rings at once too.
        let only_slowed_down = pause_ms <= SLOWED_DOWN_MS && !was_connected && !is_connected;

        self.seen.retain(|seen| {
            rings.rings.iter().any(|ring| {
                ring.rang_at.is_none()
                    && ring.timer_id.0 == seen.timer_id
                    && (ring.due_at, ring.due_since) == (seen.due_at, seen.due_since)
            })
        });
        let (answered, connected_at) = (self.answered, self.connected_at);
        let next_question = self.question + 1;
        let mut has_question = false;
        rings.rings.retain(|ring| {
            if ring.rang_at.is_some() {
                return true;
            }
            let known = self.seen.iter().position(|seen| {
                ring.timer_id.0 == seen.timer_id
                    && (ring.due_at, ring.due_since) == (seen.due_at, seen.due_since)
            });
            let must_ask = match known {
                None => now.0 - ring.due_since.0 > SEEN_LATE_MS && !only_slowed_down,
                // Another device may have rung it during the pause. While its
                // question is open a short pause does not begin the wait anew:
                // it would never end in a page that is slowed down.
                Some(at) => {
                    let held = self.seen[at].held;
                    let is_open = held.is_some_and(|held| held.question > answered);
                    pause_ms > SLOWED_DOWN_MS
                        || (pause_ms > SEEN_LATE_MS && is_connected && !is_open)
                }
            };
            let at = known.unwrap_or_else(|| {
                self.seen.push(SeenRing {
                    timer_id: ring.timer_id.0.clone(),
                    due_at: ring.due_at,
                    due_since: ring.due_since,
                    held: None,
                });
                self.seen.len() - 1
            });
            let seen = &mut self.seen[at];
            if must_ask {
                seen.held = Some(Held {
                    since: now,
                    question: next_question,
                    is_over: false,
                });
                has_question = true;
            }
            let Some(held) = &mut seen.held else {
                return true;
            };
            held.since = held.since.min(now);
            held.is_over |= !held.holds(answered, connected_at, now);
            held.is_over
        });
        if has_question {
            self.question = next_question;
        }
    }

    /// The rings that are held back at `now`.
    fn held(&self, now: Timestamp) -> impl Iterator<Item = Held> {
        self.seen
            .iter()
            .filter_map(|seen| seen.held)
            .filter(move |held| held.holds(self.answered, self.connected_at, now))
    }

    /// Whether a ring is held back at `now`.
    pub(super) fn holds_a_ring(&self, now: Timestamp) -> bool {
        self.held(now).next().is_some()
    }

    /// The question to ask on this connection now, while a ring is held back for
    /// it. None before the follow went out on it.
    pub(super) fn to_ask(&self, session: SessionId, now: Timestamp) -> Option<u64> {
        let is_asked = self
            .asked
            .as_ref()
            .is_some_and(|asked| (asked.question, asked.session) == (self.question, session));
        let must_ask = self.holds_a_ring(now) && self.followed == Some(session) && !is_asked;
        must_ask.then_some(self.question)
    }

    pub(super) fn asked(&mut self, question: u64, session: SessionId, ping: MessageId) {
        self.asked = Some(Asked {
            question,
            session,
            ping,
        });
    }

    pub(super) fn follow_sent(&mut self, session: SessionId) {
        self.followed = Some(session);
    }

    /// Home answered this message. True when it was the question.
    pub(super) fn answer(&mut self, ping: MessageId) -> bool {
        let question = self
            .asked
            .as_ref()
            .filter(|asked| asked.ping == ping)
            .map(|asked| asked.question);
        self.answered = self.answered.max(question.unwrap_or(0));
        question.is_some()
    }

    /// When a ring that is held back is told without an answer: the first one.
    pub(super) fn next_told_at(&self, now: Timestamp) -> Option<Timestamp> {
        self.held(now)
            .map(|held| held.ends_at(self.connected_at))
            .min()
    }
}

impl Held {
    /// When it ends without an answer, if home does not connect any more.
    fn ends_at(&self, connected_at: Option<Timestamp>) -> Timestamp {
        let without_home_since = connected_at.map_or(self.since, |at| at.max(self.since));
        Timestamp((without_home_since.0 + GRACE_MS).min(self.since.0 + HELD_AT_MOST_MS))
    }

    fn holds(&self, answered: u64, connected_at: Option<Timestamp>, now: Timestamp) -> bool {
        !self.is_over && self.question > answered && now < self.ends_at(connected_at)
    }
}
