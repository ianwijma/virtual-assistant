//! What happens when the microphone should be open and is not heard: when it is
//! opened again, and when somebody is told.
//!
//! It is told as missing by what a person notices, not by an error: no sound
//! came for [`MISSING_AFTER`]. So it is the same for a microphone that is
//! unplugged, one another application holds, and one that opens and stays
//! silent, as PipeWire does when there is none.

use std::sync::Arc;
use std::time::{Duration, Instant};

use heem_core::ports::PortError;

use super::TICK;

/// Told whether the microphone is missing: once it first works or is found to
/// be missing, and at each change.
pub type MicrophoneWatcher = Arc<dyn Fn(bool) + Send + Sync>;

/// Without sound for this long, the microphone is missing. A Bluetooth headset
/// that changes its profile when the microphone opens takes less.
const MISSING_AFTER: Duration = Duration::from_secs(2);

/// An open microphone that gives no sound for this long is opened again.
const STALLED_AFTER: Duration = Duration::from_secs(8);

/// So many frames in a row, 100 ms, and it works again.
const WORKS_AFTER_FRAMES: u32 = 5;

/// Both are counted in ticks of the voice loop and not by the clock, so a loop
/// that was busy for a while does not take that for silence.
const fn ticks(time: Duration) -> u32 {
    (time.as_millis() / TICK.as_millis()) as u32
}

/// When a lost microphone is opened again while listening is on. Every loss is
/// followed by a longer wait, up to `LONGEST_WAIT`. It never gives up, so one
/// that is plugged in is found without anybody pressing anything. A microphone
/// that lasted `STABLE` before it was lost starts the count again.
pub struct Recovery {
    losses_in_a_row: u32,
    last_attempt: Instant,
    retry_at: Option<Instant>,
    ticks_without_sound: u32,
    ticks_without_sound_while_open: u32,
    frames_in_a_row: u32,
    /// What was told last. None before anything was.
    missing: Option<bool>,
    watcher: Option<MicrophoneWatcher>,
}

impl Recovery {
    /// After so many losses in a row the log has no more lines about them.
    const LOGGED_LOSSES: u32 = 5;
    const FIRST_WAIT: Duration = Duration::from_millis(250);
    const LONGEST_WAIT: Duration = Duration::from_secs(8);
    const STABLE: Duration = Duration::from_secs(10);

    pub fn new(watcher: Option<MicrophoneWatcher>) -> Self {
        Self {
            losses_in_a_row: 0,
            last_attempt: Instant::now(),
            retry_at: None,
            ticks_without_sound: 0,
            ticks_without_sound_while_open: 0,
            frames_in_a_row: 0,
            missing: None,
            watcher,
        }
    }

    /// Start over: listening was switched on, or a microphone was chosen.
    pub fn reset(&mut self) {
        self.losses_in_a_row = 0;
        self.retry_at = None;
    }

    /// The microphone is being opened.
    pub fn attempt(&mut self) {
        self.last_attempt = Instant::now();
        self.retry_at = None;
        self.ticks_without_sound_while_open = 0;
    }

    /// The microphone was lost, or opening it failed: plan the next try.
    pub fn lost(&mut self) {
        if self.last_attempt.elapsed() >= Self::STABLE {
            self.losses_in_a_row = 0;
        }
        self.losses_in_a_row = self.losses_in_a_row.saturating_add(1);
        let doublings = (self.losses_in_a_row - 1).min(16);
        let wait = (Self::FIRST_WAIT * 2u32.pow(doublings)).min(Self::LONGEST_WAIT);
        self.retry_at = Some(Instant::now() + wait);
    }

    /// Opening the capture failed. While listening is on it is tried again
    /// after a wait, whatever asked for the capture (listening, a new choice,
    /// a run's start or end).
    pub fn open_failed(&mut self, error: &PortError, listening_on: bool) {
        if self.losses_in_a_row < Self::LOGGED_LOSSES {
            eprintln!("heem: could not open the microphone: {error}");
        }
        if listening_on {
            self.lost();
        }
    }

    pub fn due(&self) -> bool {
        self.retry_at.is_some_and(|at| Instant::now() >= at)
    }

    /// A frame of sound came.
    pub fn heard(&mut self) {
        self.ticks_without_sound = 0;
        self.ticks_without_sound_while_open = 0;
        self.frames_in_a_row = self.frames_in_a_row.saturating_add(1);
        if self.frames_in_a_row >= WORKS_AFTER_FRAMES {
            self.tell(false);
        }
    }

    /// A tick of the voice loop. `wanted`: listening is on. Gives true when an
    /// open microphone has been silent for so long that it must be opened again.
    pub fn on_tick(&mut self, wanted: bool, open: bool) -> bool {
        if !wanted {
            // The time without sound adds up over short presses of the talk
            // key. Only sound clears it.
            self.ticks_without_sound_while_open = 0;
            return false;
        }
        self.ticks_without_sound = self.ticks_without_sound.saturating_add(1);
        if self.ticks_without_sound >= ticks(MISSING_AFTER) {
            self.frames_in_a_row = 0;
            self.tell(true);
        }
        if open {
            self.ticks_without_sound_while_open += 1;
        }
        self.ticks_without_sound_while_open >= ticks(STALLED_AFTER)
    }

    fn tell(&mut self, missing: bool) {
        if self.missing == Some(missing) {
            return;
        }
        self.missing = Some(missing);
        if let Some(watcher) = &self.watcher {
            watcher(missing);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_silent_microphone_is_told_as_missing_until_it_is_heard_again() {
        let told: Arc<Mutex<Vec<bool>>> = Arc::default();
        let hears = told.clone();
        let mut recovery = Recovery::new(Some(Arc::new(move |missing| {
            hears.lock().unwrap().push(missing);
        })));
        // Nobody wants to be heard: that is no fault.
        for _ in 0..1000 {
            assert!(!recovery.on_tick(false, false));
        }
        assert!(told.lock().unwrap().is_empty());

        // Two short presses of the talk key, with a pause between them.
        for wanted in [true, false, true] {
            for _ in 0..ticks(MISSING_AFTER) / 2 {
                assert!(told.lock().unwrap().is_empty());
                assert!(!recovery.on_tick(wanted, false));
            }
        }
        assert_eq!(*told.lock().unwrap(), [true]);
        // One frame is not yet a microphone that works.
        recovery.heard();
        assert_eq!(*told.lock().unwrap(), [true]);
        for _ in 0..WORKS_AFTER_FRAMES {
            recovery.heard();
        }
        assert_eq!(*told.lock().unwrap(), [true, false]);

        // Open and silent: in the end it is opened again.
        let silent = (0..ticks(STALLED_AFTER)).filter(|_| recovery.on_tick(true, true));
        assert_eq!(silent.count(), 1);
        assert_eq!(*told.lock().unwrap(), [true, false, true]);
    }

    #[test]
    fn it_never_stops_trying() {
        let mut recovery = Recovery::new(None);
        for _ in 0..50 {
            recovery.lost();
            let wait = recovery.retry_at.unwrap() - Instant::now();
            assert!(wait <= Recovery::LONGEST_WAIT);
        }
    }
}
