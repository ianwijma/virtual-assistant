//! Checking that the connection is alive.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Device to server: are you there?
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Ping {}

impl Message for Ping {
    const TYPE: &'static str = "health.ping";
}

/// Server to device: yes, I am here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Pong {}

impl Message for Pong {
    const TYPE: &'static str = "health.pong";
}
