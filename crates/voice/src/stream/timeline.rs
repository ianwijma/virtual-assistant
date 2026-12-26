/// A step of one request, from speech to the end of the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineStep {
    /// The person started to speak.
    SpeechStarted,
    /// The turn ended.
    SpeechStopped,
    /// The assistant was asked.
    AssistantAsked,
    /// The first answer text came.
    AssistantFirstText,
    /// The voice was asked for the first clause.
    VoiceAsked,
    /// The first speech audio came back.
    VoiceFirstAudio,
    /// The first speech frame was sent out.
    FirstSoundSent,
    /// The first speech frame was reported as played.
    FirstSoundPlayed,
    /// The voice was paused by the person's speech.
    Paused,
    /// The pause was false and the voice went on.
    Resumed,
    /// The answer was cut.
    Interrupted,
    /// The answer was spoken to the end.
    Finished,
    /// A turn that was kept while the assistant thought was dropped: too many were kept, it
    /// was said too long ago, or a held key replaced it.
    KeptTurnDropped,
}

/// One step and when it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineMark {
    /// The step.
    pub step: TimelineStep,
    /// Milliseconds since the first mark.
    pub at_ms: u64,
}

/// The times of one request. Timings only, no text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestTimeline {
    /// The marks, in the order they happened.
    pub marks: Vec<TimelineMark>,
    /// The id the answer gave the request, if it gave one.
    pub request_id: Option<String>,
    first_monotonic_ms: Option<u64>,
}

impl RequestTimeline {
    /// An empty timeline.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a step, with the time from `Clock::monotonic_ms`.
    pub fn push(&mut self, step: TimelineStep, monotonic_ms: u64) {
        let first = *self.first_monotonic_ms.get_or_insert(monotonic_ms);
        self.marks.push(TimelineMark {
            step,
            at_ms: monotonic_ms.saturating_sub(first),
        });
    }

    /// When the first step was, on the monotonic clock.
    pub fn first_monotonic_ms(&self) -> Option<u64> {
        self.first_monotonic_ms
    }

    /// The step has been marked.
    pub fn contains(&self, step: TimelineStep) -> bool {
        self.marks.iter().any(|mark| mark.step == step)
    }

    /// The steps, in order.
    pub fn steps(&self) -> Vec<TimelineStep> {
        self.marks.iter().map(|mark| mark.step).collect()
    }
}
