//! The enrolment recorder on the desktop: records the takes of the voice
//! enrolment screens from the same microphone frames as the wake word.
//!
//! The screens send `enrolment_recorder_start`, `_pause`, `_cancel` and
//! `_finish`. While a run is on (from the first start to cancel or finish) the
//! frames do not go to the server, so the wake word does not hear them. The
//! take logic is `heem_voice::vad::TakeRecorder`, shared with the phone. The
//! screens hear of it with the events `heem-enrolment:level`, `:take` and
//! `:failed`.

use std::sync::Arc;

use futures::channel::mpsc::UnboundedSender;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::audio::AudioFrame;
use heem_voice::stream::SpeechGate;
use heem_voice::vad::{TakeKind, TakeRecorder, TakeSettings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::Incoming;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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

/// A speech detector for each take.
pub type GateFactory = Arc<dyn Fn() -> Box<dyn SpeechGate> + Send + Sync>;

/// Gives the voice the screens' commands.
#[derive(Clone)]
pub struct EnrolmentControl {
    pub(super) incoming: UnboundedSender<Incoming>,
}

impl EnrolmentControl {
    pub fn send(&self, command: EnrolmentCommand) {
        let _ = self.incoming.unbounded_send(Incoming::Enrolment(command));
    }
}

/// The recorder's state inside the voice loop.
pub(super) struct EnrolmentRun {
    gate: GateFactory,
    events: EnrolmentEvents,
    settings: TakeSettings,
    /// A run is on: the wake word is muted.
    active: bool,
    take: Option<TakeRecorder>,
}

impl EnrolmentRun {
    pub(super) fn new(gate: GateFactory, events: EnrolmentEvents) -> Self {
        Self {
            gate,
            events,
            settings: TakeSettings::default(),
            active: false,
            take: None,
        }
    }

    /// The wake word does not hear the microphone.
    pub(super) fn muted(&self) -> bool {
        self.active
    }

    pub(super) fn start(&mut self, kind: TakeKind) {
        self.active = true;
        self.take = Some(TakeRecorder::new(kind, (self.gate)(), self.settings));
    }

    /// Drop the take, stay muted.
    pub(super) fn pause(&mut self) {
        self.take = None;
    }

    /// Drop the take and stop muting.
    pub(super) fn end(&mut self) {
        self.take = None;
        self.active = false;
    }

    /// The microphone could not be opened or went away.
    pub(super) fn fail(&mut self, reason: FailedReason) {
        self.end();
        (self.events)(EnrolmentEvent::Failed { reason });
    }

    /// Feed a microphone frame to the running take.
    pub(super) fn feed(&mut self, frame: &AudioFrame) {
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
    #[cfg(test)]
    pub(super) fn taking(&self) -> bool {
        self.take.is_some()
    }
}

#[derive(Serialize, Clone)]
struct LevelPayload {
    level_dbfs: f32,
}

#[derive(Serialize, Clone)]
struct TakePayload {
    frames: Vec<AudioFrame>,
    very_quiet: bool,
    cut_at_limit: bool,
}

#[derive(Serialize, Clone)]
struct FailedPayload {
    reason: FailedReason,
}

/// Sends the recorder's events to the pages as `heem-enrolment:*`.
pub fn emit_events(app: AppHandle) -> EnrolmentEvents {
    Arc::new(move |event| {
        let _ = match event {
            EnrolmentEvent::Level { level_dbfs } => {
                app.emit("heem-enrolment:level", LevelPayload { level_dbfs })
            }
            EnrolmentEvent::Take {
                frames,
                very_quiet,
                cut_at_limit,
            } => app.emit(
                "heem-enrolment:take",
                TakePayload {
                    frames,
                    very_quiet,
                    cut_at_limit,
                },
            ),
            EnrolmentEvent::Failed { reason } => {
                app.emit("heem-enrolment:failed", FailedPayload { reason })
            }
        };
    })
}

/// Hand a command to the voice. Without a voice (no speaker) there is no
/// microphone loop either, so the screens hear "not found".
fn send(app: &AppHandle, command: EnrolmentCommand) {
    match app.try_state::<EnrolmentControl>() {
        Some(control) => control.send(command),
        None => {
            let _ = app.emit(
                "heem-enrolment:failed",
                FailedPayload {
                    reason: FailedReason::MicrophoneNotFound,
                },
            );
        }
    }
}

/// Start one take.
#[tauri::command(rename_all = "snake_case")]
pub fn enrolment_recorder_start(app: AppHandle, take_kind: TakeKind) {
    send(&app, EnrolmentCommand::Start(take_kind));
}

/// Drop the running take; the wake word stays muted.
#[tauri::command]
pub fn enrolment_recorder_pause(app: AppHandle) {
    send(&app, EnrolmentCommand::Pause);
}

/// Drop the running take; the wake word listens again.
#[tauri::command]
pub fn enrolment_recorder_cancel(app: AppHandle) {
    send(&app, EnrolmentCommand::Cancel);
}

/// The run is over.
#[tauri::command]
pub fn enrolment_recorder_finish(app: AppHandle) {
    send(&app, EnrolmentCommand::Finish);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use heem_voice::stream::LoudnessGate;

    use super::*;

    fn run_with_events() -> (EnrolmentRun, Arc<Mutex<Vec<EnrolmentEvent>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let run = EnrolmentRun::new(
            Arc::new(|| Box::new(LoudnessGate)),
            Arc::new(move |event| sink.lock().unwrap().push(event)),
        );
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
