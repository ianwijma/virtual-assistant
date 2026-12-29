//! Signing a device in to the server.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{Credential, DeviceId, PersonId};
use crate::people::Role;
use crate::session::Capabilities;

/// Whether a device belongs to one person or to the household.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    /// A device of one person.
    Personal,
    /// A device of the household.
    Household,
}

/// What a device is: the form it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceForm {
    /// A phone.
    Phone,
    /// A tablet.
    Tablet,
    /// A desktop or laptop.
    Desktop,
    /// The web app: Heem in a browser, personal or household.
    WebApp,
    /// The admin panel.
    AdminPanel,
}

/// Device to server: start a personal sign-in with an email address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SignInEmail {
    /// The email address.
    pub email: String,
}

impl Message for SignInEmail {
    const TYPE: &'static str = "signin.email";
}

/// Server to device: a code was sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct CodeSent {}

impl Message for CodeSent {
    const TYPE: &'static str = "signin.code_sent";
}

/// Device to server: the six-digit code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SignInCode {
    /// The email address the code was sent for.
    pub email: String,
    /// The code.
    pub code: String,
}

impl Message for SignInCode {
    const TYPE: &'static str = "signin.code";
}

/// Server to device: the code or invite was right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SignInAccepted {}

impl Message for SignInAccepted {
    const TYPE: &'static str = "signin.accepted";
}

/// Device to server: an invite code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SignInInvite {
    /// The invite code.
    pub code: String,
}

impl Message for SignInInvite {
    const TYPE: &'static str = "signin.invite";
}

/// Device to server: the last step, with the device's name and room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Register {
    /// Whether the device is personal or household.
    pub kind: DeviceKind,
    /// What the device is.
    pub form: DeviceForm,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// The waiting token of an earlier `signin.waiting`, when a household device announces
    /// itself again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting_token: Option<String>,
}

impl Message for Register {
    const TYPE: &'static str = "signin.register";
}

/// Server to device: waiting for an admin to approve the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WaitingForApproval {
    /// The secret the device keeps and sends with `signin.register` when it announces itself
    /// again, to take over its own request. A device that takes over its request gets the
    /// same token back.
    pub waiting_token: String,
}

impl Message for WaitingForApproval {
    const TYPE: &'static str = "signin.waiting";
}

/// Device to server: take back the request that waits with this token, as "Start over"
/// does. It may be sent before the sign-in, and is answered by `signin.withdrawn`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Withdraw {
    /// The waiting token of the request, from `signin.waiting`.
    pub waiting_token: String,
}

impl Message for Withdraw {
    const TYPE: &'static str = "signin.withdraw";
}

/// Server to device: no request waits with that token any more. A token the server does
/// not know gets the same answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Withdrawn {}

impl Message for Withdrawn {
    const TYPE: &'static str = "signin.withdrawn";
}

/// Server to device: the device is signed in and gets its own credential.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Granted {
    /// The credential to keep in secure storage.
    pub credential: Credential,
    /// The id of the device.
    pub device: DeviceId,
    /// The person the device belongs to. Absent on a household device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// What that person may do, read when the device is granted. Absent when
    /// there is no person. A client may shape what it shows by it; the
    /// server still checks every request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub role: Option<Role>,
}

impl Message for Granted {
    const TYPE: &'static str = "signin.granted";
}

/// Core to page, never sent by the server: the device was granted, and the sign-in
/// could not be stored. It comes in place of `signin.granted`, as the answer to the
/// same request. The core holds the grant and starts no sync until
/// `session.keep_sign_in_again` worked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SignInNotSaved {}

impl Message for SignInNotSaved {
    const TYPE: &'static str = "signin.not_saved";
}

/// Why a code or invite was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RefusedReason {
    /// The code is wrong.
    Wrong,
    /// The code is too old.
    Expired,
    /// Too many wrong tries.
    TooManyTries,
    /// An admin did not approve the device.
    NotApproved,
    /// The first set-up of the server is not finished, so no web app is signed in.
    SetupNotFinished,
}

/// Server to device: the code or invite was refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Refused {
    /// Why it was refused.
    pub reason: RefusedReason,
}

impl Message for Refused {
    const TYPE: &'static str = "signin.refused";
}
