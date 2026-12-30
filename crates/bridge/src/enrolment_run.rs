//! The state of the enrolment recorder, for the desktop and the phone alike.
//!
//! A run lasts from the first start to a pause, cancel, finish or failure.
//! No sound captured during a run is streamed to the server, so the wake word,
//! which is found in the server's transcript, never hears it.
//!
//! The boundaries of a run are kept by one number, the capture generation.
//! It goes up by one at every run start and at every run end, so it is odd
//! while a run is on. Every microphone frame carries the generation it was
//! captured under, and [`EnrolmentRun::route`] decides on that number alone:
//! a frame of another generation than the current one overlaps a boundary and
//! is dropped; a frame of the current generation goes to the take while a run
//! is on, and to the server otherwise. So a frame captured during a run can
//! never be streamed after it ended, however late it arrives.
//!
//! Each start and end of a run is also a [`MicrophoneWanted`]: whether the
//! platform must keep the microphone open for the recorder, numbered by the
//! generation it belongs to. A platform that applies them on another thread
//! keeps the one with the highest number and ignores older ones, so the order
//! in which they are delivered does not matter.
//!
//! The take logic is [`crate::enrolment_take`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::audio::AudioFrame;

use crate::enrolment_take::{TakeKind, TakeRecorder};

/// What the screens ask of the recorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnrolmentCommand {
    /// Start one take: wait for speech, end by itself. Starts the run when
    /// none is on.
    Start(TakeKind),
    /// End the run. The wake word listens again, and a microphone opened only
    /// for the recorder closes. The next start opens it again.
    Pause,
    /// As `Pause`.
    Cancel,
    /// The run is over. As `Pause`.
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

/// The capture generation, shared with what stamps the microphone frames.
/// Only [`EnrolmentRun`] changes it; the capture side only reads it.
pub type CaptureGeneration = Arc<AtomicU64>;

/// A run started (`wanted`) or ended: whether the recorder needs the
/// microphone, as of `generation`. The newest generation wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MicrophoneWanted {
    pub generation: u64,
    pub wanted: bool,
}

/// How many runs are on in this program.
static RUNS_ON: AtomicUsize = AtomicUsize::new(0);

/// Whether a voice is being recorded: the relay then does not renew its
/// connection by itself.
pub(crate) fn is_recording_a_voice() -> bool {
    RUNS_ON.load(Ordering::Acquire) > 0
}

/// The recorder's state: the run, its take and the capture generation.
pub struct EnrolmentRun {
    events: EnrolmentEvents,
    take: Option<TakeRecorder>,
    generation: CaptureGeneration,
}

impl EnrolmentRun {
    /// A recorder with its own capture generation, starting at 0 (no run).
    pub fn new(events: EnrolmentEvents) -> Self {
        Self::with_capture_generation(events, Arc::new(AtomicU64::new(0)))
    }

    /// A recorder that keeps `generation`, which the capture side was given
    /// before the recorder was made. It must be even (no run on).
    pub fn with_capture_generation(events: EnrolmentEvents, generation: CaptureGeneration) -> Self {
        debug_assert!(generation.load(Ordering::Acquire).is_multiple_of(2));
        Self {
            events,
            take: None,
            generation,
        }
    }

    /// The capture generation, for the side that stamps the frames.
    pub fn capture_generation(&self) -> CaptureGeneration {
        self.generation.clone()
    }

    /// The current capture generation.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// A run is on: no frame is streamed to the server.
    pub fn muted(&self) -> bool {
        !self.generation().is_multiple_of(2)
    }

    /// The next generation: a run starts or ends.
    fn bump(&mut self) -> MicrophoneWanted {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let wanted = !generation.is_multiple_of(2);
        if wanted {
            RUNS_ON.fetch_add(1, Ordering::AcqRel);
        } else {
            RUNS_ON.fetch_sub(1, Ordering::AcqRel);
        }
        MicrophoneWanted { generation, wanted }
    }

    /// Start a take. When no run is on, the run starts too, and the platform
    /// must open the microphone: that is returned.
    pub fn start(&mut self, kind: TakeKind) -> Option<MicrophoneWanted> {
        self.take = Some(TakeRecorder::new(kind));
        (!self.muted()).then(|| self.bump())
    }

    /// End the run and drop its take. Returns the change for the microphone,
    /// None when no run was on.
    pub fn end(&mut self) -> Option<MicrophoneWanted> {
        self.take = None;
        self.muted().then(|| self.bump())
    }

    /// The microphone could not be opened or went away: the run ends and the
    /// screens are told, also when no run was on (a refused start).
    pub fn fail(&mut self, reason: FailedReason) -> Option<MicrophoneWanted> {
        let ended = self.end();
        (self.events)(EnrolmentEvent::Failed { reason });
        ended
    }

    /// A failure the platform reports for the run of `generation`. Ignored
    /// (None) when that run is no longer the current one.
    pub fn fail_run(&mut self, generation: u64, reason: FailedReason) -> Option<MicrophoneWanted> {
        if generation != self.generation() || !self.muted() {
            return None;
        }
        self.fail(reason)
    }

    /// A microphone frame captured under `captured_in`. Returns whether it may
    /// be streamed to the server: only when it was captured under the current
    /// generation and no run is on. During a run a frame of the current
    /// generation goes to the take instead. A frame of an older generation
    /// overlaps a run boundary and goes nowhere.
    pub fn route(&mut self, captured_in: u64, frame: &AudioFrame) -> bool {
        if captured_in != self.generation() {
            return false;
        }
        if !self.muted() {
            return true;
        }
        self.feed(frame);
        false
    }

    /// Feed a frame of the run to the running take.
    fn feed(&mut self, frame: &AudioFrame) {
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

/// A recorder that goes while its run is on ends it.
impl Drop for EnrolmentRun {
    fn drop(&mut self) {
        self.end();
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
        let generation = run.generation();
        for amplitude in [0; 10].into_iter().chain([8000; 25]).chain([0; 40]) {
            assert!(!run.route(generation, &frame(amplitude)));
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
    fn a_frame_that_overlaps_a_run_is_never_streamed() {
        let (mut run, _seen) = run_with_events();
        let before = run.generation();
        assert!(run.route(before, &frame(100)));
        let started = run.start(TakeKind::Sentence).expect("the run starts");
        assert_eq!(started.generation, before + 1);
        assert!(started.wanted);
        // Captured before the start but arriving during the run: dropped.
        assert!(!run.route(before, &frame(100)));
        // Captured during the run: to the take, not the server.
        assert!(!run.route(started.generation, &frame(100)));
        // A second take in the same run keeps the generation.
        assert_eq!(run.start(TakeKind::WakeWord), None);
        let ended = run.end().expect("the run ends");
        assert_eq!(ended.generation, started.generation + 1);
        assert!(!ended.wanted);
        // Captured during the run but arriving after it ended: dropped.
        assert!(!run.route(started.generation, &frame(100)));
        // Captured after the end: streamed again.
        assert!(run.route(ended.generation, &frame(100)));
        // Ending again changes nothing.
        assert_eq!(run.end(), None);
    }

    #[test]
    fn a_failure_of_an_older_run_is_ignored() {
        let (mut run, seen) = run_with_events();
        let first = run.start(TakeKind::Sentence).unwrap().generation;
        run.end();
        let second = run.start(TakeKind::Sentence).unwrap().generation;
        assert_eq!(run.fail_run(first, FailedReason::MicrophoneNotFound), None);
        assert!(run.muted());
        assert!(seen.lock().unwrap().is_empty());
        let ended = run
            .fail_run(second, FailedReason::MicrophoneNotAllowed)
            .expect("the current run ends");
        assert!(!ended.wanted);
        assert_eq!(
            seen.lock().unwrap().last(),
            Some(&EnrolmentEvent::Failed {
                reason: FailedReason::MicrophoneNotAllowed
            })
        );
        // Told once: a second report of the same run is ignored too.
        assert_eq!(run.fail_run(second, FailedReason::MicrophoneNotFound), None);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_missing_microphone_is_told_and_ends_the_run() {
        let (mut run, seen) = run_with_events();
        run.start(TakeKind::Sentence);
        run.fail(FailedReason::of_error(&PortError::not_found(
            "no microphone",
        )));
        assert!(!run.muted());
        assert!(!run.taking());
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
