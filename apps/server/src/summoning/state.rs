//! The states of a device and the kinds that go with them.

use heem_protocol::ids::PersonId;

/// The one state a device is in. See `docs/design/technical/voice/summoning.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummoningState {
    /// Listens only for wake words.
    Idle,
    /// Waits a short moment for other devices that heard the same wake word.
    ChoosingDevice,
    /// Listens, and identifies the voice.
    Listening,
    /// Tells an unrecognised voice it cannot help.
    Refusing,
    /// The AI provider works.
    Thinking,
    /// The answer is spoken.
    Speaking,
    /// Listens without the wake word for a short time.
    FollowUp,
    /// A timer or an alarm rings.
    Ringing,
}

impl SummoningState {
    /// The name stored in the log, in snake case.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::ChoosingDevice => "choosing_device",
            Self::Listening => "listening",
            Self::Refusing => "refusing",
            Self::Thinking => "thinking",
            Self::Speaking => "speaking",
            Self::FollowUp => "follow_up",
            Self::Ringing => "ringing",
        }
    }
}

/// Whose permissions a turn runs with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speaker {
    /// A known person.
    Person(PersonId),
    /// An unrecognised voice, at guest level.
    Guest,
}

/// Why a follow-up window opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUpReason {
    /// The reply asked to keep listening.
    KeepListening,
    /// A household device just spoke a notification.
    NotificationSpoken,
    /// A voice that said the wake word was not recognised, and may say it once more.
    SecondTry,
    /// The conversation listens on after each turn, until the long silence.
    Continuous,
}

/// How a conversation goes on after an answer. A call always listens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationMode {
    /// The wake word is needed again, unless the reply asked to keep listening.
    AssistantDecides,
    /// The device listens on without the wake word, to anyone.
    Continuous,
}

/// How a conversation that is not a call goes on and ends on one device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationRules {
    /// How it goes on after an answer.
    pub mode: ConversationMode,
    /// The long silence that ends it.
    pub silence_ms: u64,
    /// The device can listen on, by the settings or because a person asks for it. Not on
    /// a device of one person whose voice cannot be told from others.
    pub may_listen_on: bool,
    /// It is a person's own computer. It also listens on after a turn with the push-to-talk
    /// key, as it opens its microphone again, and "stop" over an answer ends the listening.
    pub is_own_computer: bool,
}

impl Default for ConversationRules {
    /// The decided defaults (decisions 1499 and 1505).
    fn default() -> Self {
        Self {
            mode: ConversationMode::AssistantDecides,
            silence_ms: 30_000,
            may_listen_on: true,
            is_own_computer: false,
        }
    }
}

/// What is ringing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKind {
    /// A timer. It can be stopped, not snoozed.
    Timer,
    /// An alarm. It can be stopped or snoozed.
    Alarm,
}

/// The switches that decide whether an unrecognised voice may carry on as a guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestPolicy {
    /// The assistant is a guest assistant.
    pub guest_assistant: bool,
    /// Guests are allowed on this device.
    pub guests_allowed_on_device: bool,
    /// Guests are allowed in the household.
    pub guests_allowed_in_household: bool,
}

impl GuestPolicy {
    /// All three switches must be on.
    pub fn allows_guest(&self) -> bool {
        self.guest_assistant && self.guests_allowed_on_device && self.guests_allowed_in_household
    }
}
