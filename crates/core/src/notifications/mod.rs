//! Notifications and routing: the rules and the state machine, with no input or output.
//!
//! The server holds one [`NotificationHub`], feeds it what happens and
//! sends the [`Outgoing`] messages it returns. The caller turns a timestamp
//! into household local time ([`LocalTime`]) where routing or quiet hours matter.

pub mod directory;
pub mod hub;
pub mod port;
pub mod records;
pub mod routing;
pub mod schedule;
pub mod spoken;

pub use directory::{Directory, MemoryDirectory, device_meant, means_the_speaker, person_meant};
pub use hub::{
    DEFAULT_MORNING_MINUTE, HubState, NewNotification, NotificationError, NotificationHub,
    Outgoing, OutgoingMessage, ToSpeak,
};
pub use port::{NotificationSender, SendRequest, SendTarget};
pub use records::{
    AnswerRecord, DeliveryRecord, HubRecords, NotificationRecord, QueuedMessage, QueuedRecord,
    SourceRequestRecord, UnconfirmedMessage, UnconfirmedRecord,
};
pub use routing::{RoutingRule, RuleTarget, RuleWhat, RuleWhen, route};
pub use schedule::{
    FixedOffsetCalendar, LocalCalendar, LocalTime, Weekday, WeeklySchedule, WeeklyWindow,
};
pub use spoken::{SPOKEN_WITHIN_MS, SpokenDetail, spoken_text, who_it_is_for};
