//! The state of the enrolment recorder, for the desktop and the phone alike.
//!
//! A run lasts from the first start to a cancel or a finish. While it is on,
//! the microphone frames are not streamed to the server, so the wake word,
//! which is found in the server's transcript, does not hear them. The platform
//! opens the microphone, feeds each frame to [`EnrolmentRun::feed`] and sends
//! it on to the server only while [`EnrolmentRun::muted`] is false. The take
//! logic is [`crate::enrolment_take`].

use std::sync::Arc;

use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::audio::AudioFrame;

use crate::enrolment_take::{TakeKind, TakeRecorder};

/// What the screens ask of the recorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnrolmentCommand {
    /// Start one take: wait for speech, end by itself.
    Start(TakeKind),
    /// Drop the running take. The wake word stays muted until the next start.
    Pause,
    /// Drop the running take. The wake word listens again.
    Cancel,
    /// The run is over. The wake word listens again.
    Finish,
}

/// Why a take cannot be recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailedReason {
    MicrophoneNotAllowed,
    MicrophoneNotFound,
}

impl FailedReason {
    /// A refused microphone is not allowed; any other failure to open it is a
    /// microphone that is not there.
    pub fn of_error(error: &PortError) -> Self {
        match error.kind {
            PortErrorKind::Refused => Self::MicrophoneNotAllowed,
            _ => Self::MicrophoneNotFound,
        }
    }

    /// The name the screens get.
    pub fn name(self) -> &'static str {
        match self {
            Self::MicrophoneNotAllowed => "microphone_not_allowed",
            Self::MicrophoneNotFound => "microphone_not_found",
        }
    }
}

/// What the recorder tells the screens.
#[derive(Clone, Debug, PartialEq)]
pub enum EnrolmentEvent {
    Level {
        level_dbfs: f32,
    },
    Take {
        frames: Vec<AudioFrame>,
        very_quiet: bool,
        cut_at_limit: bool,
    },
    Failed {
        reason: FailedReason,
    },
}

/// Where the recorder's events go.
pub type EnrolmentEvents = Arc<dyn Fn(EnrolmentEvent) + Send + Sync>;

/// The recorder's state: the run and its take.
pub struct EnrolmentRun {
    events: EnrolmentEvents,
    /// A run is on: the frames are not streamed to the server.
    active: bool,
    take: Option<TakeRecorder>,
}

impl EnrolmentRun {
    pub fn new(events: EnrolmentEvents) -> Self {
        Self {
            events,
            active: false,
            take: None,
        }
    }

    /// The wake word does not hear the microphone.
    pub fn muted(&self) -> bool {
        self.active
    }

    pub fn start(&mut self, kind: TakeKind) {
        self.active = true;
        self.take = Some(TakeRecorder::new(kind));
    }

    /// Drop the take, stay muted.
    pub fn pause(&mut self) {
        self.take = None;
    }

    /// Drop the take and stop muting.
    pub fn end(&mut self) {
        self.take = None;
        self.active = false;
    }

    /// The microphone could not be opened or went away.
    pub fn fail(&mut self, reason: FailedReason) {
        self.end();
        (self.events)(EnrolmentEvent::Failed { reason });
    }

    /// Feed a microphone frame to the running take.
    pub fn feed(&mut self, frame: &AudioFrame) {
        let Some(take) = self.take.as_mut() else {
            return;
        };
        let step = take.push(frame);
        if let Some(level_dbfs) = step.level_dbfs {
            (self.events)(EnrolmentEvent::Level { level_dbfs });
        }
        if let Some(finished) = step.take {
            self.take = None;
            (self.events)(EnrolmentEvent::Take {
                frames: finished.frames,
                very_quiet: finished.very_quiet,
                cut_at_limit: finished.cut_at_limit,
            });
        }
    }

    /// Whether a take is waiting for speech or recording.
    pub fn taking(&self) -> bool {
        self.take.is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn run_with_events() -> (EnrolmentRun, Arc<Mutex<Vec<EnrolmentEvent>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let run = EnrolmentRun::new(Arc::new(move |event| sink.lock().unwrap().push(event)));
        (run, seen)
    }

    fn frame(amplitude: i16) -> AudioFrame {
        AudioFrame {
            samples: vec![amplitude; 320],
        }
    }

    #[test]
    fn a_take_ends_and_the_run_stays_muted_until_finish() {
        let (mut run, seen) = run_with_events();
        assert!(!run.muted());
        run.start(TakeKind::Sentence);
        assert!(run.muted());
        for _ in 0..10 {
            run.feed(&frame(0));
        }
        for _ in 0..25 {
            run.feed(&frame(8000));
        }
        for _ in 0..40 {
            run.feed(&frame(0));
        }
        assert!(!run.taking());
        assert!(run.muted());
        let events = seen.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|event| matches!(event, EnrolmentEvent::Level { .. }))
        );
        assert!(events.iter().any(|event| matches!(
            event,
            EnrolmentEvent::Take {
                very_quiet: false,
                cut_at_limit: false,
                ..
            }
        )));
        drop(events);
        run.end();
        assert!(!run.muted());
    }

    #[test]
    fn pause_keeps_the_mute_and_cancel_ends_it() {
        let (mut run, _seen) = run_with_events();
        run.start(TakeKind::WakeWord);
        run.pause();
        assert!(!run.taking());
        assert!(run.muted());
        run.start(TakeKind::WakeWord);
        run.end();
        assert!(!run.muted());
    }

    #[test]
    fn a_missing_microphone_is_told_and_ends_the_run() {
        let (mut run, seen) = run_with_events();
        run.start(TakeKind::Sentence);
        run.fail(FailedReason::of_error(&PortError::not_found(
            "no microphone",
        )));
        assert!(!run.muted());
        assert_eq!(
            seen.lock().unwrap().last(),
            Some(&EnrolmentEvent::Failed {
                reason: FailedReason::MicrophoneNotFound
            })
        );
        assert_eq!(
            FailedReason::of_error(&PortError::refused("denied")),
            FailedReason::MicrophoneNotAllowed
        );
    }
}
