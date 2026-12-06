//! The log of every decision to wake or to ignore.

use std::sync::Mutex;

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::state::{FollowUpReason, SummoningState};

/// Why a device changed state, or why an event was ignored.
#[derive(Clone, Debug, PartialEq)]
pub enum SummoningReason {
    /// A wake word was heard.
    WakeWordHeard { score: f32 },
    /// This device heard the wake word best.
    PickedHeardBest { score: f32 },
    /// Another device was picked.
    AnotherDeviceAnswered { answering_device: DeviceId },
    /// A wake word came while the device was busy.
    WakeIgnoredBusy,
    /// The voice is a known person.
    SpeakerRecognised,
    /// The voice is unrecognised and carries on as a guest.
    UnrecognisedAsGuest,
    /// The voice is unrecognised and is refused.
    UnrecognisedRefused,
    /// The refusal was spoken.
    RefusalSpoken,
    /// The request was heard.
    RequestHeard,
    /// Listening ended with nothing said.
    FalseWake,
    /// The request was typed.
    Typed,
    /// The answer is ready.
    AnswerReady,
    /// The answer failed.
    AnswerFailed,
    /// The answer was spoken to the end.
    SpeakingDone,
    /// A follow-up window opened.
    FollowUpOpened(FollowUpReason),
    /// Someone spoke in the follow-up window.
    FollowUpSpoken,
    /// The follow-up window ran out.
    FollowUpTimedOut,
    /// "Stop" was said.
    StopWord,
    /// The person talked over the answer.
    TalkedOver,
    /// A timer or an alarm started to ring.
    RingStarted,
    /// "Snooze" was said.
    Snoozed,
    /// A word was said outside its situation.
    WordIgnored,
}

impl SummoningReason {
    /// A short English text for the admin panel.
    pub fn describe(&self) -> String {
        match self {
            Self::WakeWordHeard { score } => format!("wake word heard (score {score:.2})"),
            Self::PickedHeardBest { score } => {
                format!("heard it best (score {score:.2})")
            }
            Self::AnotherDeviceAnswered { .. } => "another device answered".to_string(),
            Self::WakeIgnoredBusy => "wake word ignored, device busy".to_string(),
            Self::SpeakerRecognised => "speaker recognised".to_string(),
            Self::UnrecognisedAsGuest => "unrecognised voice, carries on as guest".to_string(),
            Self::UnrecognisedRefused => "unrecognised voice, refused".to_string(),
            Self::RefusalSpoken => "refusal spoken".to_string(),
            Self::RequestHeard => "request heard".to_string(),
            Self::FalseWake => "false wake, nothing said".to_string(),
            Self::Typed => "request typed".to_string(),
            Self::AnswerReady => "answer ready".to_string(),
            Self::AnswerFailed => "answer failed".to_string(),
            Self::SpeakingDone => "finished speaking".to_string(),
            Self::FollowUpOpened(FollowUpReason::KeepListening) => {
                "follow-up opened, keep listening".to_string()
            }
            Self::FollowUpOpened(FollowUpReason::NotificationSpoken) => {
                "follow-up opened, notification spoken".to_string()
            }
            Self::FollowUpSpoken => "spoken in follow-up".to_string(),
            Self::FollowUpTimedOut => "follow-up timed out".to_string(),
            Self::StopWord => "stop word".to_string(),
            Self::TalkedOver => "talked over the answer".to_string(),
            Self::RingStarted => "ringing".to_string(),
            Self::Snoozed => "snoozed".to_string(),
            Self::WordIgnored => "word ignored, not its situation".to_string(),
        }
    }
}

/// One change of state, or one ignored event (then `from_state == to_state`).
#[derive(Clone, Debug, PartialEq)]
pub struct SummoningLogEntry {
    /// When it happened.
    pub at: Timestamp,
    /// The device.
    pub device: DeviceId,
    /// The assistant, if known.
    pub assistant: Option<AssistantId>,
    /// The person, if known.
    pub person: Option<PersonId>,
    /// The state before.
    pub from_state: SummoningState,
    /// The state after.
    pub to_state: SummoningState,
    /// Why.
    pub reason: SummoningReason,
}

/// Where the decisions are written.
pub trait SummoningLog: Send + Sync {
    /// Write one entry.
    fn record(&self, entry: SummoningLogEntry);
}

/// A log kept in memory.
#[derive(Default)]
pub struct MemorySummoningLog {
    entries: Mutex<Vec<SummoningLogEntry>>,
}

impl MemorySummoningLog {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Everything recorded so far.
    pub fn entries(&self) -> Vec<SummoningLogEntry> {
        self.entries.lock().unwrap().clone()
    }
}

impl SummoningLog for MemorySummoningLog {
    fn record(&self, entry: SummoningLogEntry) {
        tracing::info!(
            device = %entry.device.0,
            from = ?entry.from_state,
            to = ?entry.to_state,
            reason = %entry.reason.describe(),
            "summoning"
        );
        self.entries.lock().unwrap().push(entry);
    }
}
