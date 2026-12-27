//! The log of every decision to wake or to ignore.

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::state::{FollowUpReason, RingKind, SummoningState};

/// Why a device changed state, or why an event was ignored.
#[derive(Clone, Debug, PartialEq)]
pub enum SummoningReason {
    /// A wake word was heard.
    WakeWordHeard { score: f32 },
    /// Something was nearly the wake word, and the device did not wake.
    WakeWordNearlyHeard,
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
    /// The follow-up window ended with nothing said: in silence, or after
    /// sound that held no words.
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
    /// An event came in a state it does not belong to.
    EventIgnored { event: &'static str },
    /// The conversation closed after the long silence.
    ConversationClosed,
    /// The answer ended the conversation, for example after "goodbye".
    ConversationEnded,
    /// The conversation listened on, and only voices nobody recognises spoke for some turns.
    UnknownVoicesOnly,
    /// The speaker match took too long, so the voice counts as unrecognised.
    SpeakerMatchTimedOut,
    /// The device's connection closed.
    ConnectionClosed,
    /// The call was ended from the device.
    CallEnded,
    /// A call was started from the device.
    CallStarted,
    /// A call was started during an answer: the answer goes on, and the call listens
    /// after it.
    CallStartedDuringAnswer,
    /// A turn of a call ended: the call listens for the next request, with no wake word.
    CallListensAgain,
    /// The push-to-talk key went down: the device listens without the wake word.
    PushToTalkPressed,
    /// Words were heard while the key was held, so the device listens for them.
    PushToTalkListening,
    /// The key was let go with nothing said.
    PushToTalkNothingSaid,
    /// The key's microphone was closed for another reason: what was said is dropped.
    PushToTalkCancelled,
    /// The key was pressed during a call, which already listens.
    PushToTalkIgnoredInCall,
    /// The recognised person was reported as the wrong one.
    WrongMatchReported,
    /// The answer made for the wrong person was cut.
    AnswerWithdrawn,
    /// The person of the conversation was removed from the household.
    PersonRemoved,
}

impl SummoningReason {
    /// A short code in snake case, stored in the log for filtering.
    pub fn code(&self) -> &'static str {
        match self {
            Self::WakeWordHeard { .. } => "wake_word_heard",
            Self::WakeWordNearlyHeard => "wake_word_nearly_heard",
            Self::PickedHeardBest { .. } => "picked_heard_best",
            Self::AnotherDeviceAnswered { .. } => "another_device_answered",
            Self::WakeIgnoredBusy => "wake_ignored_busy",
            Self::SpeakerRecognised => "speaker_recognised",
            Self::UnrecognisedAsGuest => "unrecognised_as_guest",
            Self::UnrecognisedRefused => "unrecognised_refused",
            Self::RefusalSpoken => "refusal_spoken",
            Self::RequestHeard => "request_heard",
            Self::FalseWake => "false_wake",
            Self::Typed => "typed",
            Self::AnswerReady => "answer_ready",
            Self::AnswerFailed => "answer_failed",
            Self::SpeakingDone => "speaking_done",
            Self::FollowUpOpened(_) => "follow_up_opened",
            Self::FollowUpSpoken => "follow_up_spoken",
            Self::FollowUpTimedOut => "follow_up_timed_out",
            Self::StopWord => "stop_word",
            Self::TalkedOver => "talked_over",
            Self::RingStarted(_) => "ring_started",
            Self::Snoozed => "snoozed",
            Self::WordIgnored => "word_ignored",
            Self::AnswerWaitsForSpeaker => "answer_waits_for_speaker",
            Self::TypedIgnoredBusy => "typed_ignored_busy",
            Self::SpeakerResultIgnored => "speaker_result_ignored",
            Self::FollowUpSpeechTooLate => "follow_up_speech_too_late",
            Self::EventIgnored { .. } => "event_ignored",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationEnded => "conversation_ended",
            Self::UnknownVoicesOnly => "unknown_voices_only",
            Self::SpeakerMatchTimedOut => "speaker_match_timed_out",
            Self::ConnectionClosed => "connection_closed",
            Self::CallEnded => "call_ended",
            Self::CallStarted => "call_started",
            Self::CallStartedDuringAnswer => "call_started_during_answer",
            Self::CallListensAgain => "call_listens_again",
            Self::PushToTalkPressed => "push_to_talk_pressed",
            Self::PushToTalkListening => "push_to_talk_listening",
            Self::PushToTalkNothingSaid => "push_to_talk_nothing_said",
            Self::PushToTalkCancelled => "push_to_talk_cancelled",
            Self::PushToTalkIgnoredInCall => "push_to_talk_ignored_in_call",
            Self::WrongMatchReported => "wrong_match_reported",
            Self::AnswerWithdrawn => "answer_withdrawn",
            Self::PersonRemoved => "person_removed",
        }
    }

    /// A short English text for the admin panel.
    pub fn describe(&self) -> String {
        match self {
            Self::WakeWordHeard { score } => format!("wake word heard (score {score:.2})"),
            Self::WakeWordNearlyHeard => "nearly the wake word, did not wake".to_string(),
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
            Self::FollowUpOpened(FollowUpReason::SecondTry) => {
                "voice not recognised, asked to say it again".to_string()
            }
            Self::FollowUpOpened(FollowUpReason::Continuous) => {
                "the conversation listens on".to_string()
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
            Self::EventIgnored { event } => format!("{event} ignored, not its state"),
            Self::ConversationClosed => "conversation closed after silence".to_string(),
            Self::ConversationEnded => "the answer ended the conversation".to_string(),
            Self::UnknownVoicesOnly => {
                "conversation closed, only voices nobody recognises".to_string()
            }
            Self::SpeakerMatchTimedOut => {
                "speaker match took too long, counts as unrecognised".to_string()
            }
            Self::ConnectionClosed => "the device's connection closed".to_string(),
            Self::CallEnded => "the call was ended".to_string(),
            Self::CallStarted => "call started, listening".to_string(),
            Self::CallStartedDuringAnswer => "call started, listening after the answer".to_string(),
            Self::CallListensAgain => "the call listens for the next request".to_string(),
            Self::PushToTalkPressed => "push-to-talk key pressed, listening".to_string(),
            Self::PushToTalkListening => "push-to-talk key held, words heard".to_string(),
            Self::PushToTalkNothingSaid => "push-to-talk key let go, nothing said".to_string(),
            Self::PushToTalkCancelled => {
                "push-to-talk cancelled, what was said is dropped".to_string()
            }
            Self::PushToTalkIgnoredInCall => "push-to-talk key ignored, in a call".to_string(),
            Self::WrongMatchReported => {
                "wrong person reported, the conversation is a guest's".to_string()
            }
            Self::AnswerWithdrawn => "answer for the wrong person cut".to_string(),
            Self::PersonRemoved => "conversation closed, the person was removed".to_string(),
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
    /// How close it was, when the decision compared something.
    pub score: Option<DecisionScore>,
}

/// How close a wake word or a voice was, and how close it had to be.
#[derive(Clone, Debug, PartialEq)]
pub struct DecisionScore {
    /// How close it was, from 0 to 1.
    pub score: f32,
    /// The lowest score that is enough.
    pub needed: f32,
    /// The few words that were compared with the wake word. `None` for a voice.
    pub heard_words: Option<String>,
}

/// Where the decisions are written.
pub trait SummoningLog: Send + Sync {
    /// Write one entry.
    fn record(&self, entry: SummoningLogEntry);
}
