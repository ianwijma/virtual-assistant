//! The log of every decision to wake or to ignore.

use std::collections::VecDeque;
use std::sync::Mutex;

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::state::{FollowUpReason, RingKind, SummoningState};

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
    RingStarted(RingKind),
    /// "Snooze" was said.
    Snoozed,
    /// A word was said outside its situation.
    WordIgnored,
    /// The answer is ready but the speaker is not known yet.
    AnswerWaitsForSpeaker,
    /// A typed request came while the device was busy.
    TypedIgnoredBusy,
    /// A speaker result came when it was not needed.
    SpeakerResultIgnored,
    /// Speech came in the follow-up state after its window.
    FollowUpSpeechTooLate,
    /// Speech came on an idle device, without the wake word.
    SpeechWithoutWakeWord,
    /// An event came in a state it does not belong to.
    EventIgnored { event: &'static str },
    /// The conversation is about to close.
    WindingDown,
    /// The conversation closed after a time without speech.
    ConversationClosed,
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
            Self::RingStarted(RingKind::Timer) => "timer ringing".to_string(),
            Self::RingStarted(RingKind::Alarm) => "alarm ringing".to_string(),
            Self::Snoozed => "snoozed".to_string(),
            Self::WordIgnored => "word ignored, not its situation".to_string(),
            Self::AnswerWaitsForSpeaker => "answer ready, waits for the speaker".to_string(),
            Self::TypedIgnoredBusy => "typed request ignored, device busy".to_string(),
            Self::SpeakerResultIgnored => "speaker result ignored".to_string(),
            Self::FollowUpSpeechTooLate => "speech ignored, follow-up window over".to_string(),
            Self::SpeechWithoutWakeWord => "speech ignored, no wake word".to_string(),
            Self::EventIgnored { event } => format!("{event} ignored, not its state"),
            Self::WindingDown => "conversation winding down".to_string(),
            Self::ConversationClosed => "conversation closed after silence".to_string(),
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

/// A log kept in memory. When full, the oldest entry is dropped.
pub struct MemorySummoningLog {
    capacity: usize,
    entries: Mutex<VecDeque<SummoningLogEntry>>,
}

impl MemorySummoningLog {
    /// An empty log that keeps at most `capacity` entries.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Mutex::new(VecDeque::new()),
        }
    }

    /// Everything still kept, oldest first.
    pub fn entries(&self) -> Vec<SummoningLogEntry> {
        self.entries.lock().unwrap().iter().cloned().collect()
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
        let mut entries = self.entries.lock().unwrap();
        if entries.len() >= self.capacity {
            entries.pop_front();
        }
        if self.capacity > 0 {
            entries.push_back(entry);
        }
    }
}
