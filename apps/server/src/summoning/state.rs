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
}

/// What is ringing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKind {
    /// A timer. It can be stopped, not snoozed.
    Timer,
    /// An alarm. It can be stopped or snoozed.
    Alarm,
}

/// The kind of a device. Only household devices close a conversation after silence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    /// A shared device, managed by admins.
    Household,
    /// A personal device.
    Personal,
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
