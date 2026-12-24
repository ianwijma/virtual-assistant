//! An admin confirms an action on a household device with a code sent by email.
//!
//! A household device uses these so an admin can confirm at the tablet: leaving
//! kiosk mode, removing this tablet, and saving this tablet's accent.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Device to server: mail a code to every admin of the household.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AdminConfirmationRequestCode {}

impl Message for AdminConfirmationRequestCode {
    const TYPE: &'static str = "admin_confirmation.request_code";
}

/// Server to device: the request for a code was taken. The answer is the same
/// when a code was mailed a moment ago and no new one is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AdminConfirmationCodeRequested {}

impl Message for AdminConfirmationCodeRequested {
    const TYPE: &'static str = "admin_confirmation.code_requested";
}

/// Device to server: check the code the admin typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminConfirmationCheckCode {
    /// The code.
    pub code: String,
}

impl Message for AdminConfirmationCheckCode {
    const TYPE: &'static str = "admin_confirmation.check_code";
}

/// Server to device: the code was right. This holds for this connection and
/// this device only, and does not sign the tablet in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminConfirmationAccepted {
    /// How long the confirmation holds, in seconds: this connection may remove
    /// its own device and save its own accent. A duration, since the tablet's
    /// clock may be off.
    pub valid_for_seconds: u32,
}

impl Message for AdminConfirmationAccepted {
    const TYPE: &'static str = "admin_confirmation.accepted";
}

/// Why a confirmation code was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AdminConfirmationRefusedReason {
    /// The code is wrong, expired or used.
    Wrong,
    /// The limit of wrong tries is reached.
    TooManyTries,
}

/// Server to device: the code was refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminConfirmationRefused {
    /// Why it was refused.
    pub reason: AdminConfirmationRefusedReason,
}

impl Message for AdminConfirmationRefused {
    const TYPE: &'static str = "admin_confirmation.refused";
}

/// Server to device: the answer to a `devices.revoke` with which a household
/// tablet removes itself, when no admin's confirmation holds on this
/// connection. Nothing was done; an admin has to confirm (again).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AdminConfirmationNeeded {}

impl Message for AdminConfirmationNeeded {
    const TYPE: &'static str = "admin_confirmation.needed";
}
