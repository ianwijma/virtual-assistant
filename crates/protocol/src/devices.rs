//! What an admin does with devices.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, Timestamp};
use crate::session::Capabilities;
use crate::signin::DeviceForm;

/// Device to server: list the devices waiting for approval.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListWaitingDevices {}

impl Message for ListWaitingDevices {
    const TYPE: &'static str = "devices.list_waiting";
}

/// A device waiting for approval.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WaitingDevice {
    /// The id of the device.
    pub device: DeviceId,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// What the device is.
    pub form: DeviceForm,
}

/// Server to device: the devices waiting for approval.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WaitingDevices {
    /// The waiting devices.
    pub devices: Vec<WaitingDevice>,
}

impl Message for WaitingDevices {
    const TYPE: &'static str = "devices.waiting_list";
}

/// Device to server: the names of the household's devices, for a person to
/// choose which of them may say more of their notifications.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdDevicesRead {}

impl Message for HouseholdDevicesRead {
    const TYPE: &'static str = "devices.household_read";
}

/// One of the household's devices, with its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdDeviceName {
    /// The device.
    pub device_id: DeviceId,
    /// Its name.
    pub device_name: String,
}

/// Server to device: the household's devices, without the removed ones. Answers
/// `devices.household_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct HouseholdDevices {
    /// The devices, by name.
    pub household_devices: Vec<HouseholdDeviceName>,
}

impl Message for HouseholdDevices {
    const TYPE: &'static str = "devices.household";
}

/// Device to server: approve a waiting device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ApproveDevice {
    /// The device to approve.
    pub device: DeviceId,
}

impl Message for ApproveDevice {
    const TYPE: &'static str = "devices.approve";
}

/// Device to server: remove a device and cancel its credential.
///
/// A waiting device is refused instead: it is told with `signin.refused`
/// and the reason `not_approved`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RevokeDevice {
    /// The device to remove.
    pub device: DeviceId,
}

impl Message for RevokeDevice {
    const TYPE: &'static str = "devices.revoke";
}

/// Server to device: the approval, removal or withdrawal is done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceDone {}

impl Message for DeviceDone {
    const TYPE: &'static str = "devices.done";
}

/// Device to server: make an invite code for household devices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct CreateDeviceInvite {
    /// How many devices may use the invite. Unlimited when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_devices: Option<u32>,
    /// Until when the invite works. Unlimited when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub valid_until: Option<Timestamp>,
}

impl Message for CreateDeviceInvite {
    const TYPE: &'static str = "devices.invite_create";
}

/// Server to device: the invite was made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceInviteCreated {
    /// The invite code.
    pub code: String,
    /// The fingerprint of the server's key, for the device to check.
    pub server_key_fingerprint: String,
}

impl Message for DeviceInviteCreated {
    const TYPE: &'static str = "devices.invite_created";
}

/// Device to server: withdraw an invite code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WithdrawDeviceInvite {
    /// The invite code to withdraw.
    pub code: String,
}

impl Message for WithdrawDeviceInvite {
    const TYPE: &'static str = "devices.invite_withdraw";
}
