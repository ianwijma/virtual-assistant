//! Who a device is. Identity and pairing fill this in later.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};

/// What a device may follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceAccess {
    /// A personal device: its person's log, the household log and what is shared with them.
    Personal(PersonId),
    /// A household device: the household log only.
    Household,
}

/// Looks a device up. The identity tables fill it in.
pub trait Devices: Send + Sync {
    /// `None` for a device that is unknown, still waiting for approval, or revoked.
    fn access(&self, device: &DeviceId) -> Result<Option<DeviceAccess>, PortError>;

    /// Whether the device belongs to a person who is an admin at this moment.
    fn is_of_admin(&self, device: &DeviceId) -> Result<bool, PortError>;
}

/// [`Devices`] kept in memory, for tests.
#[derive(Default)]
pub struct MemoryDevices {
    devices: Mutex<HashMap<DeviceId, DeviceAccess>>,
    admins: Mutex<HashSet<PersonId>>,
}

impl MemoryDevices {
    /// No devices.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set what a device may follow. `None` removes it.
    pub fn set(&self, device: DeviceId, access: Option<DeviceAccess>) {
        let mut devices = self.devices.lock().unwrap();
        match access {
            Some(access) => devices.insert(device, access),
            None => devices.remove(&device),
        };
    }

    /// Make a person an admin, or a member again.
    pub fn set_admin(&self, person: PersonId, is_admin: bool) {
        let mut admins = self.admins.lock().unwrap();
        if is_admin {
            admins.insert(person);
        } else {
            admins.remove(&person);
        }
    }
}

impl Devices for MemoryDevices {
    fn access(&self, device: &DeviceId) -> Result<Option<DeviceAccess>, PortError> {
        Ok(self.devices.lock().unwrap().get(device).cloned())
    }

    fn is_of_admin(&self, device: &DeviceId) -> Result<bool, PortError> {
        Ok(match self.access(device)? {
            Some(DeviceAccess::Personal(person)) => self.admins.lock().unwrap().contains(&person),
            _ => false,
        })
    }
}
