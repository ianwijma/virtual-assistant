//! The answer to a message the sender may not send.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Server to device: the sender may not send that message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PermissionDenied {
    /// One line that says why.
    pub reason: String,
}

impl Message for PermissionDenied {
    const TYPE: &'static str = "permission.denied";
}
