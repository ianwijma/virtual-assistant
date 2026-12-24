//! An admin confirms an action on a household device with a code sent by email.
//!
//! A household device uses these so an admin can confirm at the tablet: leaving
//! kiosk mode, and removing this tablet.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Device to server: send a code to an admin's email address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminConfirmationRequestCode {
    /// The email address.
    pub email: String,
}

impl Message for AdminConfirmationRequestCode {
    const TYPE: &'static str = "admin_confirmation.request_code";
}

/// Server to device: the request for a code was taken. The answer is the same
/// whether or not the address is known or an admin's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AdminConfirmationCodeRequested {}

impl Message for AdminConfirmationCodeRequested {
    const TYPE: &'static str = "admin_confirmation.code_requested";
}

/// Device to server: check the code the admin typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminConfirmationCheckCode {
    /// The email address the code was sent to.
    pub email: String,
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
    /// How long this connection may remove its own device, in seconds. A
    /// duration, since the tablet's clock may be off.
    pub valid_for_seconds: u32,
}

impl Message for AdminConfirmationAccepted {
    const TYPE: &'static str = "admin_confirmation.accepted";
}

/// Why a confirmation code was refused. Neither reason tells whether the
/// address is known or an admin's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AdminConfirmationRefusedReason {
    /// The code is wrong, expired or used, or the address is unknown or of
    /// someone who is not an admin. These are never told apart.
    Wrong,
    /// The limit of wrong tries is reached. It counts the same for every
    /// address, also an unknown one.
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
/// tablet or phone removes itself, when no admin's confirmation holds on this
/// connection. Nothing was done; an admin has to confirm (again).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct AdminConfirmationNeeded {}

impl Message for AdminConfirmationNeeded {
    const TYPE: &'static str = "admin_confirmation.needed";
}
