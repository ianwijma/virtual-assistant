//! The wait after a wake word with nothing after it: when it ends and when it does not.
//!
//! One state under one lock. The link passes the time in, so the rules are plain and need
//! no clock. Every event says what the link does next; the link acts on it after the lock
//! is released.

use std::time::Duration;

use heem_voice::stream::LONGEST_SPEECH;

/// What the link does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WaitAction {
    /// Nothing to do.
    Nothing,
    /// Nothing was said: the wake is false. The link ends it, if the summoner still listens.
    EndLoneWake,
    /// Speech is still going on after the window: look again at this time (milliseconds).
    CheckCapAt(u64),
}

/// The wait of one lone wake word, or of one talk-over that nothing followed.
///
/// The window is the assistant's listening time. A request begun within that time is heard
/// to its end: the wait ends at the window or after the longest speech, whichever is later.
#[derive(Debug)]
pub(super) struct LoneWakeWait {
    /// Counts the starts, so a timer knows whether it is still the one that waits.
    generation: u64,
    /// A wait is running: no request has been taken and the wait has not ended.
    active: bool,
    /// When speech began, while no words have come from it yet.
    speech_since_ms: Option<u64>,
    /// The window ran out.
    window_over: bool,
    /// The longest a speech is held, from when it began, in milliseconds.
    longest_speech_ms: u64,
}

impl LoneWakeWait {
    pub(super) fn new() -> Self {
        Self {
            generation: 0,
            active: false,
            speech_since_ms: None,
            window_over: false,
            // The voice loop hands over longer speech, and needs a moment for its text.
            longest_speech_ms: LONGEST_SPEECH.as_millis() as u64 + 15_000,
        }
    }

    /// Tests shorten the longest speech, as they run on real time.
    #[cfg(test)]
    pub(super) fn set_longest_speech(&mut self, longest: Duration) {
        self.longest_speech_ms = longest.as_millis() as u64;
    }

    /// A new wait begins: a wake word alone, or a talk-over that nothing followed yet.
    /// Gives the generation of the timer that belongs to it.
    pub(super) fn start(&mut self) -> u64 {
        self.generation += 1;
        self.active = true;
        self.speech_since_ms = None;
        self.window_over = false;
        self.generation
    }

    /// The wait is over for another reason: a request was taken, a call started or ended,
    /// or the session closed.
    pub(super) fn stop(&mut self) {
        self.active = false;
        self.speech_since_ms = None;
        self.window_over = false;
    }

    /// The recogniser heard speech start. Speech that begins after the window is too late.
    pub(super) fn speech_started(&mut self, now_ms: u64) {
        if self.active && !self.window_over && self.speech_since_ms.is_none() {
            self.speech_since_ms = Some(now_ms);
        }
    }

    /// A turn ended with no request: no words, or a stop word that the device cannot take
    /// while it listens. When the window is over already, the wake is false now.
    pub(super) fn turn_ended_without_request(&mut self) -> WaitAction {
        self.speech_since_ms = None;
        if self.active && self.window_over {
            self.end()
        } else {
            WaitAction::Nothing
        }
    }

    /// The window ran out.
    pub(super) fn window_over(&mut self, generation: u64, now_ms: u64) -> WaitAction {
        if !self.active || generation != self.generation {
            return WaitAction::Nothing;
        }
        let Some(since) = self.speech_since_ms else {
            return self.end();
        };
        self.window_over = true;
        let cap = since + self.longest_speech_ms;
        if now_ms >= cap {
            self.end()
        } else {
            WaitAction::CheckCapAt(cap)
        }
    }

    /// The time asked for by `CheckCapAt` came.
    pub(super) fn cap_over(&mut self, generation: u64, now_ms: u64) -> WaitAction {
        if !self.active || generation != self.generation || !self.window_over {
            return WaitAction::Nothing;
        }
        match self.speech_since_ms {
            None => self.end(),
            Some(since) if now_ms >= since + self.longest_speech_ms => self.end(),
            Some(_) => WaitAction::Nothing,
        }
    }

    /// Whether a wait is running.
    #[cfg(test)]
    pub(super) fn is_active(&self) -> bool {
        self.active
    }

    fn end(&mut self) -> WaitAction {
        self.active = false;
        self.speech_since_ms = None;
        self.window_over = false;
        WaitAction::EndLoneWake
    }
}

/// How long to wait from `now_ms` until `at_ms`.
pub(super) fn until(at_ms: u64, now_ms: u64) -> Duration {
    Duration::from_millis(at_ms.saturating_sub(now_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: u64 = 8_000;
    const CAP: u64 = 135_000;

    #[derive(Clone, Copy, Debug)]
    enum Event {
        SpeechStarted,
        TurnWithoutRequest,
        Request,
        Window,
        Cap,
        /// The window of an older wait, which a newer start replaced.
        StaleWindow,
    }

    /// A case: its name, the events, and how the wait ends.
    type Case = (&'static str, Vec<(u64, Event)>, Outcome);

    #[derive(Debug, PartialEq, Eq)]
    enum Outcome {
        /// The wake word was ended as false, at this time.
        Ended(u64),
        /// A request was taken.
        Stopped,
    }

    /// Run a wait: the user events at their times, the window at `WINDOW`, and the cap
    /// when the wait asks for it. Gives how it ended. After the run no wait is active.
    fn run(events: &[(u64, Event)]) -> Outcome {
        let mut wait = LoneWakeWait::new();
        let old_generation = wait.start();
        let generation = wait.start();
        assert_ne!(old_generation, generation);
        let mut queue: Vec<(u64, Event)> = events.to_vec();
        queue.push((WINDOW, Event::Window));
        // Stable: events at the same time keep their order, the window after them.
        queue.sort_by_key(|(at, _)| *at);
        let mut outcome = None;
        while !queue.is_empty() {
            let (now, event) = queue.remove(0);
            let action = match event {
                Event::SpeechStarted => {
                    wait.speech_started(now);
                    WaitAction::Nothing
                }
                Event::TurnWithoutRequest => wait.turn_ended_without_request(),
                Event::Request => {
                    wait.stop();
                    outcome.get_or_insert(Outcome::Stopped);
                    WaitAction::Nothing
                }
                Event::Window => wait.window_over(generation, now),
                Event::Cap => wait.cap_over(generation, now),
                Event::StaleWindow => wait.window_over(old_generation, now),
            };
            match action {
                WaitAction::Nothing => {}
                WaitAction::EndLoneWake => {
                    outcome.get_or_insert(Outcome::Ended(now));
                }
                WaitAction::CheckCapAt(at) => {
                    queue.push((at, Event::Cap));
                    queue.sort_by_key(|(at, _)| *at);
                }
            }
        }
        // The invariant: the wait ended, or a request stopped it. It never goes on.
        assert!(!wait.is_active(), "the wait never ended: {events:?}");
        outcome.expect("the wait ended or was stopped")
    }

    #[test]
    fn a_lone_wake_ends_or_is_stopped_in_every_order() {
        use Event::*;
        let table: Vec<Case> = vec![
            (
                "nothing said ends at the window",
                vec![],
                Outcome::Ended(WINDOW),
            ),
            (
                "speech in time and a request taken never ends",
                vec![(1_000, SpeechStarted), (9_000, Request)],
                Outcome::Stopped,
            ),
            (
                "speech in time, an empty turn after the window ends",
                vec![(1_000, SpeechStarted), (10_000, TurnWithoutRequest)],
                Outcome::Ended(10_000),
            ),
            (
                "an empty turn before the window, then the window",
                vec![(1_000, SpeechStarted), (2_000, TurnWithoutRequest)],
                Outcome::Ended(WINDOW),
            ),
            (
                "endless speech ends at its start plus the cap",
                vec![(1_000, SpeechStarted)],
                Outcome::Ended(1_000 + CAP),
            ),
            (
                "speech after the window is too late",
                vec![(9_000, SpeechStarted)],
                Outcome::Ended(WINDOW),
            ),
            (
                "a stale window is ignored",
                vec![(1_000, StaleWindow)],
                Outcome::Ended(WINDOW),
            ),
            (
                "a request before the window stops the wait",
                vec![(1_000, Request)],
                Outcome::Stopped,
            ),
            (
                "speech that began late in the window may run to the cap",
                vec![(7_900, SpeechStarted)],
                Outcome::Ended(7_900 + CAP),
            ),
        ];
        for (name, events, expected) in table {
            assert_eq!(run(&events), expected, "{name}");
        }
    }

    #[test]
    fn a_stopped_wait_ignores_the_window() {
        let mut wait = LoneWakeWait::new();
        let generation = wait.start();
        wait.stop();
        assert_eq!(wait.window_over(generation, WINDOW), WaitAction::Nothing);
        assert_eq!(wait.cap_over(generation, WINDOW), WaitAction::Nothing);
    }

    #[test]
    fn a_new_start_makes_the_old_timer_stale() {
        let mut wait = LoneWakeWait::new();
        let old = wait.start();
        let new = wait.start();
        assert_eq!(wait.window_over(old, WINDOW), WaitAction::Nothing);
        assert!(wait.is_active());
        assert_eq!(wait.window_over(new, WINDOW), WaitAction::EndLoneWake);
    }

    #[test]
    fn the_cap_check_waits_for_the_cap() {
        let mut wait = LoneWakeWait::new();
        let generation = wait.start();
        wait.speech_started(1_000);
        assert_eq!(
            wait.window_over(generation, WINDOW),
            WaitAction::CheckCapAt(1_000 + CAP)
        );
        assert_eq!(wait.cap_over(generation, 20_000), WaitAction::Nothing);
        assert_eq!(
            wait.cap_over(generation, 1_000 + CAP),
            WaitAction::EndLoneWake
        );
    }
}
