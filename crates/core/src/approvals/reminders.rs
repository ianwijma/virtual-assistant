//! Reminders while a person keeps talking with an assistant that waits for an approval.
//!
//! The server stores the counters. Reminding stops when the conversation stops.

/// An answer end that reminds: every third one. The number is settled while building.
pub const REMIND_EVERY_ANSWERS: u32 = 3;

/// Silence that reminds, in milliseconds. The number is settled while building.
pub const REMIND_AFTER_SILENCE_MS: u64 = 30_000;

/// What a reminder says when an approval is waiting.
pub const APPROVAL_REMINDER_SENTENCE: &str =
    "Hey, I'm still waiting for approval or denial of this request.";

/// What a reminder says when only a question is waiting.
pub const QUESTION_REMINDER_SENTENCE: &str =
    "Hey, I'm still waiting for your answer to my question.";

/// Which reminders are on. Both are set per person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReminderOptions {
    /// Remind at the end of every third answer.
    pub after_answers: bool,
    /// Remind after a while of silence.
    pub on_silence: bool,
}

impl Default for ReminderOptions {
    fn default() -> Self {
        Self {
            after_answers: true,
            on_silence: true,
        }
    }
}

/// Counts answers and silence and says when to remind.
///
/// Times are monotonic milliseconds. When either reminder fires, both counters
/// start again.
#[derive(Clone, Debug)]
pub struct ReminderTracker {
    options: ReminderOptions,
    answers_since_reminder: u32,
    last_activity_ms: u64,
}

impl ReminderTracker {
    /// A tracker that starts counting now.
    pub fn new(options: ReminderOptions, now_ms: u64) -> Self {
        Self {
            options,
            answers_since_reminder: 0,
            last_activity_ms: now_ms,
        }
    }

    /// A tracker that goes on from counts that were stored.
    pub fn from_counts(
        options: ReminderOptions,
        answers_since_reminder: u32,
        last_activity_ms: u64,
    ) -> Self {
        Self {
            options,
            answers_since_reminder,
            last_activity_ms,
        }
    }

    /// Answers of the assistant since the last reminder.
    pub fn answers_since_reminder(&self) -> u32 {
        self.answers_since_reminder
    }

    /// When the last answer end, person's message or reminder was, in milliseconds.
    pub fn last_activity_ms(&self) -> u64 {
        self.last_activity_ms
    }

    /// An answer of the assistant has ended. True when it should remind.
    pub fn answer_ended(&mut self, now_ms: u64) -> bool {
        self.answers_since_reminder += 1;
        self.last_activity_ms = now_ms;
        if self.options.after_answers && self.answers_since_reminder >= REMIND_EVERY_ANSWERS {
            self.restart(now_ms);
            return true;
        }
        false
    }

    /// Time has passed. True when the silence is long enough to remind.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        let silent_for = now_ms.saturating_sub(self.last_activity_ms);
        if self.options.on_silence && silent_for >= REMIND_AFTER_SILENCE_MS {
            self.restart(now_ms);
            return true;
        }
        false
    }

    /// The person spoke. The silence starts again.
    pub fn person_spoke(&mut self, now_ms: u64) {
        self.last_activity_ms = now_ms;
    }

    fn restart(&mut self, now_ms: u64) {
        self.answers_since_reminder = 0;
        self.last_activity_ms = now_ms;
    }
}
