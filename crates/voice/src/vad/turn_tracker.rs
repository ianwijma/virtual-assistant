//! The turn tracker: per-frame speech or no speech in, turn events out.

use heem_protocol::audio::FRAME_MS;

/// What the tracker reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnEvent {
    /// Someone started to speak.
    SpeechStarted,
    /// A short pause: the turn may be over.
    EarlyEndOfTurn,
    /// Speech again after an early end.
    TurnResumed,
    /// The pause was long enough: the turn is over.
    EndOfTurn,
}

/// Follows one stream of frames. Pure: it needs no model.
#[derive(Clone, Debug)]
pub struct TurnTracker {
    early_end_ms: u32,
    end_ms: u32,
    in_turn: bool,
    early_end_sent: bool,
    silence_ms: u32,
}

impl TurnTracker {
    /// A tracker with the two pause lengths, in milliseconds.
    pub fn new(early_end_ms: u32, end_ms: u32) -> Self {
        Self {
            early_end_ms,
            end_ms,
            in_turn: false,
            early_end_sent: false,
            silence_ms: 0,
        }
    }

    /// Whether a turn is going on (speech has started and not yet ended).
    pub fn in_turn(&self) -> bool {
        self.in_turn
    }

    /// Feed one frame. Returns the event it causes, if any.
    pub fn push(&mut self, is_speech: bool) -> Option<TurnEvent> {
        if is_speech {
            self.silence_ms = 0;
            if !self.in_turn {
                self.in_turn = true;
                return Some(TurnEvent::SpeechStarted);
            }
            if self.early_end_sent {
                self.early_end_sent = false;
                return Some(TurnEvent::TurnResumed);
            }
            return None;
        }
        if !self.in_turn {
            return None;
        }
        self.silence_ms += FRAME_MS;
        if self.silence_ms >= self.end_ms {
            self.finish();
            return Some(TurnEvent::EndOfTurn);
        }
        if !self.early_end_sent && self.silence_ms >= self.early_end_ms {
            self.early_end_sent = true;
            return Some(TurnEvent::EarlyEndOfTurn);
        }
        None
    }

    /// The audio ended. Ends a turn that is still going.
    pub fn finish(&mut self) -> Option<TurnEvent> {
        let was_in_turn = self.in_turn;
        self.in_turn = false;
        self.early_end_sent = false;
        self.silence_ms = 0;
        was_in_turn.then_some(TurnEvent::EndOfTurn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed `frames` frames of speech (true) or silence (false).
    fn feed(tracker: &mut TurnTracker, is_speech: bool, frames: u32) -> Vec<TurnEvent> {
        (0..frames)
            .filter_map(|_| tracker.push(is_speech))
            .collect()
    }

    #[test]
    fn a_turn_with_a_pause_and_an_end() {
        let mut tracker = TurnTracker::new(200, 600);
        assert!(feed(&mut tracker, false, 10).is_empty());
        assert_eq!(feed(&mut tracker, true, 5), [TurnEvent::SpeechStarted]);
        // 200 ms of silence is 10 frames.
        assert_eq!(feed(&mut tracker, false, 10), [TurnEvent::EarlyEndOfTurn]);
        assert_eq!(feed(&mut tracker, true, 2), [TurnEvent::TurnResumed]);
        assert_eq!(
            feed(&mut tracker, false, 30),
            [TurnEvent::EarlyEndOfTurn, TurnEvent::EndOfTurn]
        );
        assert!(!tracker.in_turn());
        assert!(feed(&mut tracker, false, 10).is_empty());
        assert_eq!(feed(&mut tracker, true, 1), [TurnEvent::SpeechStarted]);
    }

    #[test]
    fn a_short_gap_reports_nothing() {
        let mut tracker = TurnTracker::new(200, 600);
        feed(&mut tracker, true, 5);
        assert!(feed(&mut tracker, false, 5).is_empty());
        assert!(feed(&mut tracker, true, 5).is_empty());
    }

    #[test]
    fn equal_pauses_give_only_the_end() {
        let mut tracker = TurnTracker::new(400, 400);
        feed(&mut tracker, true, 1);
        assert_eq!(feed(&mut tracker, false, 20), [TurnEvent::EndOfTurn]);
    }

    #[test]
    fn finish_ends_a_turn_still_going() {
        let mut tracker = TurnTracker::new(200, 600);
        feed(&mut tracker, true, 3);
        assert_eq!(tracker.finish(), Some(TurnEvent::EndOfTurn));
        assert_eq!(tracker.finish(), None);
    }
}
