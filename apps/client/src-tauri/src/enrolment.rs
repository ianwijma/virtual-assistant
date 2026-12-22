//! The enrolment recorder, for the desktop and the phone alike: records the
//! takes of the voice enrolment screens from the same microphone frames as the
//! wake word.
//!
//! The screens send `enrolment_recorder_start`, `_pause`, `_cancel` and
//! `_finish`. While a run is on (from the first start to cancel or finish) the
//! frames are not streamed to the server, so the wake word, which is found in
//! the server's transcript, does not hear them. The take logic is
//! `heem_bridge::enrolment_take`. The screens hear of it with the events
//! `heem-enrolment:level`, `:take` and `:failed`.
//!
//! What opens the microphone and hands over its frames is the platform's:
//! the desktop's voice loop or the phone's voice service. Each registers an
//! [`EnrolmentLink`] that carries the screens' commands to it.

use std::sync::Arc;

use heem_bridge::enrolment_take::{TakeKind, TakeRecorder};
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::audio::AudioFrame;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

/// What the screens ask of the recorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnrolmentCommand {
    /// Start one take: wait for speech, end by itself.
    Start(TakeKind),
    /// Drop the running take. The wake word listens again, and a microphone
    /// opened only for the recorder closes. The next start opens it again.
    Pause,
    /// As `Pause`.
    Cancel,
    /// The run is over. As `Pause`.
    Finish,
}

/// The kind of a take, as the screens name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakeKindName {
    Sentence,
    WakeWord,
}

impl From<TakeKindName> for TakeKind {
    fn from(name: TakeKindName) -> Self {
        match name {
            TakeKindName::Sentence => TakeKind::Sentence,
            TakeKindName::WakeWord => TakeKind::WakeWord,
        }
    }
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

/// Carries a command of the screens to the platform's microphone. Kept in the
/// app's state.
#[derive(Clone)]
pub struct EnrolmentLink(pub Arc<dyn Fn(EnrolmentCommand) + Send + Sync>);

/// The recorder's state: the run and its take. The platform feeds it the
/// microphone frames and sends the screens' commands to it.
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

    /// Drop the take and stop muting. Pause, cancel and finish all end the run.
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
    #[cfg(test)]
    pub fn taking(&self) -> bool {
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

/// The page that owns the run (its webview label). The run ends when that page
/// goes away: a reload or a closed window does not call cancel.
#[derive(Default)]
pub struct EnrolmentOwner(std::sync::Mutex<Option<String>>);

impl EnrolmentOwner {
    fn set(&self, label: Option<String>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = label;
    }

    fn take_if(&self, label: &str) -> bool {
        let mut owner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if owner.as_deref() == Some(label) {
            *owner = None;
            return true;
        }
        false
    }
}

/// A page is loading again or its window was destroyed: when it owned the run,
/// the run ends.
pub fn page_gone(app: &AppHandle, label: &str) {
    if let Some(owner) = app.try_state::<EnrolmentOwner>()
        && owner.take_if(label)
    {
        send(app, EnrolmentCommand::Cancel);
    }
}

fn send_from(app: &AppHandle, webview: &tauri::Webview, command: EnrolmentCommand) {
    if let Some(owner) = app.try_state::<EnrolmentOwner>() {
        owner.set(match command {
            EnrolmentCommand::Start(_) => Some(webview.label().to_owned()),
            _ => None,
        });
    }
    send(app, command);
}

/// Hand a command to the platform. Without a microphone loop the screens hear
/// "not found".
fn send(app: &AppHandle, command: EnrolmentCommand) {
    match app.try_state::<EnrolmentLink>() {
        Some(link) => (link.0)(command),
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
pub fn enrolment_recorder_start(app: AppHandle, webview: tauri::Webview, take_kind: TakeKindName) {
    send_from(&app, &webview, EnrolmentCommand::Start(take_kind.into()));
}

/// Drop the running take; the wake word listens again.
#[tauri::command]
pub fn enrolment_recorder_pause(app: AppHandle, webview: tauri::Webview) {
    send_from(&app, &webview, EnrolmentCommand::Pause);
}

/// Drop the running take; the wake word listens again.
#[tauri::command]
pub fn enrolment_recorder_cancel(app: AppHandle, webview: tauri::Webview) {
    send_from(&app, &webview, EnrolmentCommand::Cancel);
}

/// The run is over.
#[tauri::command]
pub fn enrolment_recorder_finish(app: AppHandle, webview: tauri::Webview) {
    send_from(&app, &webview, EnrolmentCommand::Finish);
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
    fn only_the_owning_page_going_away_ends_the_run() {
        let owner = EnrolmentOwner::default();
        owner.set(Some("main".to_owned()));
        assert!(!owner.take_if("launcher"));
        assert!(owner.take_if("main"));
        assert!(!owner.take_if("main"));
    }

    #[test]
    fn ending_a_run_drops_the_take_and_the_mute() {
        let (mut run, _seen) = run_with_events();
        run.start(TakeKind::WakeWord);
        run.end();
        assert!(!run.taking());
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
