//! Who a device is. Identity and pairing fill this in later.

use std::collections::HashMap;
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
}

/// [`Devices`] kept in memory, for tests.
#[derive(Default)]
pub struct MemoryDevices {
    devices: Mutex<HashMap<DeviceId, DeviceAccess>>,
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
}

impl Devices for MemoryDevices {
    fn access(&self, device: &DeviceId) -> Result<Option<DeviceAccess>, PortError> {
        Ok(self.devices.lock().unwrap().get(device).cloned())
    }
}
