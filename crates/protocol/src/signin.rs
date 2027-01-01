//! Signing a device in to the server.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{Credential, DeviceId, PersonId, Timestamp};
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

/// Device to server: a household device asks to join, and waits for an admin. Answered by
/// `signin.waiting`, or by `signin.approved` when an admin approved it already.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AskToJoin {
    /// What the device is.
    pub form: DeviceForm,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// The waiting token of an earlier `signin.waiting`, when the device announces itself
    /// again. Without it, or with one the server does not know, it is a new request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting_token: Option<String>,
}

impl Message for AskToJoin {
    const TYPE: &'static str = "signin.ask_to_join";
}

/// Server to device: an admin approved the request, and the device goes on with its name
/// and its room. It answers `signin.ask_to_join`, and comes unasked when an admin approves
/// while the device is connected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct JoinApproved {
    /// The waiting token of the request, for `signin.register`.
    pub waiting_token: String,
}

impl Message for JoinApproved {
    const TYPE: &'static str = "signin.approved";
}

/// Device to server: which devices it may take the place of. Only after an accepted
/// personal sign-in or for an approved request to join; `permission.denied` before that.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ListExistingDevices {
    /// The key of the browser it is in, as in `signin.register`. Only a browser sends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub browser_key: Option<String>,
}

impl Message for ListExistingDevices {
    const TYPE: &'static str = "signin.devices_list";
}

/// A device whose place a device that is being set up may take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ExistingDevice {
    /// The id of the device.
    pub device: DeviceId,
    /// Its name.
    pub device_name: String,
    /// The name of the room it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_name: Option<String>,
    /// What it is. Absent when it never said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub form: Option<DeviceForm>,
    /// When it was added.
    pub registered_at: Timestamp,
    /// Whether it is connected now.
    pub connected: bool,
    /// Whether it was registered in the browser whose key was sent. One browser can be
    /// several, each of another form. Absent means false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub is_this_browser: bool,
}

/// Server to device: the devices it may take the place of, by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ExistingDevices {
    /// A person's own personal devices, with their admin panels, or the household devices.
    pub devices: Vec<ExistingDevice>,
}

impl Message for ExistingDevices {
    const TYPE: &'static str = "signin.devices";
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
    /// The waiting token of an approved request. A household device needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting_token: Option<String>,
    /// The device whose place this one takes, from `signin.devices`. Absent: a new device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub existing_device: Option<DeviceId>,
    /// The person said that this device takes the place of `existing_device` also while that
    /// one is online, which signs it out there. Absent means false: such a device is then
    /// refused with `device_is_online`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub confirms_online_device: bool,
    /// The random key a browser keeps, of at least 32 characters, so that it stays the same
    /// device. Every page that signs in from a browser sends it. It is no sign-in. An admin
    /// panel gets its device back by it; any other form finds it with
    /// `signin.devices_list`. Ignored when it is shorter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub browser_key: Option<String>,
}

impl Message for Register {
    const TYPE: &'static str = "signin.register";
}

/// Server to device: waiting for an admin to approve the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WaitingForApproval {
    /// The secret the device keeps and sends with `signin.ask_to_join` when it announces
    /// itself again, to take over its own request. A device that takes over its request gets
    /// the same token back.
    pub waiting_token: String,
    /// The number of two digits that the device shows, and the admin panel with the request.
    pub match_number: u8,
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
    /// The existing device that was chosen cannot be taken over: it is removed, of another
    /// kind or of somebody else, or an admin panel registers. The device chooses again.
    DeviceNotAvailable,
    /// The existing device that was chosen is online, and the person did not say that it may
    /// be taken over then. Nothing changed: the device asks the person, and may register
    /// again with `confirms_online_device`.
    DeviceIsOnline,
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
