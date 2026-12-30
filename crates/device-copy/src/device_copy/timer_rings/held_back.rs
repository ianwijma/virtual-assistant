//! What is due and is not told yet, because another device may have rung it.
//!
//! A program that stood still, such as in a laptop that slept, finds a ring that
//! fell due meanwhile. Home may have rung it elsewhere, and somebody may have
//! stopped it. So it is held back until home answers a question that was asked
//! after that: a `health.ping`. Home handles the messages of a connection in
//! order, and this one goes after the `sync.follow`. So the events home had then
//! are here, and folded, before its answer is.
//!
//! Without an answer it is told after [`GRACE_MS`]: a ring too many is better than
//! none, and home may be away for good.

use heem_bridge::relay::SessionId;
use heem_protocol::MessageId;
use heem_protocol::device_copy::DeviceTimerRings;
use heem_protocol::ids::Timestamp;

/// A ring seen this long after it was due fell due while nobody looked. It is more
/// than the longest wait between two looks, and less than home waits before it
/// rings another device.
pub(super) const SEEN_LATE_MS: i64 = 5_000;

/// How long a ring is held back at most. After a wake-up the network needs a few
/// seconds. A connection that is dead takes [`ANSWER_WAIT_MS`] to find out, and
/// the relay then tries after 1, 2 and 4 seconds.
pub(super) const GRACE_MS: i64 = 15_000;

/// A home that has not answered by then is not there, though the connection looks
/// open: it is ended, so that the relay makes a new one.
pub(super) const ANSWER_WAIT_MS: i64 = 5_000;

/// A browser that slows a page down lets it look once a minute. A longer pause is
/// a sleep.
const SLOWED_DOWN_MS: i64 = 90_000;

/// A ring that is due and was not heard, as it was seen before.
struct SeenRing {
    timer_id: String,
    due_at: Timestamp,
    due_since: Timestamp,
    /// Since when it is held back, and the question home has to answer first.
    held: Option<(Timestamp, u64)>,
}

/// The last question to home.
struct Asked {
    question: u64,
    session: SessionId,
    ping: MessageId,
    at: Timestamp,
    /// Its connection was ended for want of an answer.
    gave_up: bool,
}

#[derive(Default)]
pub(super) struct HeldBack {
    seen: Vec<SeenRing>,
    /// When the rings were looked at last, and whether home was connected.
    last_look: Option<(Timestamp, bool)>,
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
        let (answered, next_question) = (self.answered, self.question + 1);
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
                // question is open a short pause does not begin the grace anew:
                // it would never end in a page that is slowed down.
                Some(at) => {
                    let held = self.seen[at].held;
                    let is_open = held.is_some_and(|(_, question)| question > answered);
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
                seen.held = Some((now, next_question));
                has_question = true;
            }
            // A clock that was set back does not make it longer.
            if let Some((since, _)) = &mut seen.held {
                *since = (*since).min(now);
            }
            !is_held(seen.held, answered, now)
        });
        if has_question {
            self.question = next_question;
        }
    }

    /// The question to ask on this connection now, if there is one. None before
    /// the follow went out on it.
    pub(super) fn to_ask(&self, session: SessionId) -> Option<u64> {
        let is_asked = self
            .asked
            .as_ref()
            .is_some_and(|asked| (asked.question, asked.session) == (self.question, session));
        let must_ask = self.question > self.answered && self.followed == Some(session) && !is_asked;
        must_ask.then_some(self.question)
    }

    pub(super) fn asked(
        &mut self,
        question: u64,
        session: SessionId,
        ping: MessageId,
        at: Timestamp,
    ) {
        self.asked = Some(Asked {
            question,
            session,
            ping,
            at,
            gave_up: false,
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

    /// Whether home has not answered on this connection in time. True once.
    pub(super) fn gives_up(&mut self, session: SessionId, now: Timestamp) -> bool {
        let answered = self.answered;
        let Some(asked) = self.asked.as_mut() else {
            return false;
        };
        let gives_up = asked.session == session
            && asked.question > answered
            && !asked.gave_up
            && now.0 - asked.at.0 >= ANSWER_WAIT_MS;
        asked.gave_up |= gives_up;
        gives_up
    }

    /// When a ring that is held back is told without an answer: the first one.
    pub(super) fn next_grace_ends_at(&self, now: Timestamp) -> Option<Timestamp> {
        self.seen
            .iter()
            .filter(|seen| is_held(seen.held, self.answered, now))
            .filter_map(|seen| Some(Timestamp(seen.held?.0.0 + GRACE_MS)))
            .min()
    }
}

fn is_held(held: Option<(Timestamp, u64)>, answered: u64, now: Timestamp) -> bool {
    held.is_some_and(|(since, question)| question > answered && now.0 - since.0 < GRACE_MS)
}
