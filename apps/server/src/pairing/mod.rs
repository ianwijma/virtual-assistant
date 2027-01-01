//! Pairing: how a device finds the server and becomes one of its devices.

pub mod addresses;
pub mod announce;
pub mod announcer;
pub mod codes;
pub mod household_address;
pub mod invites;
pub mod limits;
pub mod waiting;

pub use announcer::Announcer;
pub use codes::SignInCodes;
pub use invites::DeviceInvites;
pub use limits::{Place, SignInLimits};
pub(crate) use waiting::return_invite_use;
pub use waiting::{Approval, LiveConnection, NewRequest, WaitingDevices, WaitingRequest};
