//! The enrolment recorder's commands and events, the same on the desktop and
//! the phone.
//!
//! The screens send `enrolment_recorder_start`, `_pause`, `_cancel` and
//! `_finish`. They hear of the recorder with the events `heem-enrolment:level`,
//! `:take` and `:failed`. The run and the take logic are
//! `heem_bridge::enrolment_run` and `heem_bridge::enrolment_take`.
//!
//! What opens the microphone and hands over its frames is the platform's: the
//! desktop's voice loop or the phone's voice service. Each registers an
//! [`EnrolmentLink`] that carries the screens' commands to it.

use std::sync::Arc;

use heem_bridge::enrolment_run::{EnrolmentCommand, EnrolmentEvent, EnrolmentEvents, FailedReason};
use heem_bridge::enrolment_take::TakeKind;
use heem_protocol::audio::AudioFrame;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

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

/// Carries a command of the screens to the platform's microphone. Kept in the
/// app's state.
#[derive(Clone)]
pub struct EnrolmentLink(pub Arc<dyn Fn(EnrolmentCommand) + Send + Sync>);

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
    reason: &'static str,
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
            EnrolmentEvent::Failed { reason } => app.emit(
                "heem-enrolment:failed",
                FailedPayload {
                    reason: reason.name(),
                },
            ),
        };
    })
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
                    reason: FailedReason::MicrophoneNotFound.name(),
                },
            );
        }
    }
}

/// Start one take.
#[tauri::command(rename_all = "snake_case")]
pub fn enrolment_recorder_start(app: AppHandle, take_kind: TakeKindName) {
    send(&app, EnrolmentCommand::Start(take_kind.into()));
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
