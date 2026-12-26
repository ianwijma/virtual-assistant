//! The interface tools use to set and manage timers.

use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;

use crate::ports::permission::Actor;
use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

use super::model::{NewTimer, Timer, TimerId};

/// Sets and manages timers for tools. The server fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Timers: SendOutsideWasm + SyncOutsideWasm {
    /// Set a timer, alarm or reminder.
    async fn set(&self, actor: &Actor, new: NewTimer) -> Result<Timer, PortError>;
    /// The timers that are set, soonest first.
    async fn list(&self, actor: &Actor) -> Result<Vec<Timer>, PortError>;
    /// The household's calendar day of a moment, such as when a timer rings next.
    fn local_date(&self, at: Timestamp) -> CalendarDate;
    /// Cancel a timer.
    async fn cancel(&self, actor: &Actor, id: &TimerId) -> Result<(), PortError>;
}
