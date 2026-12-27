//! How easily each device wakes.

use std::collections::HashMap;

use heem_protocol::ids::DeviceId;

/// The lowest score that wakes when a household has set none. It holds until a test in a real
/// room.
pub const DEFAULT_WAKE_SENSITIVITY: f32 = 0.8;

/// The sensitivity per device, with a household default.
///
/// A value is the lowest score that wakes, from 0 to 1. It is passed as the
/// `sensitivity` of the `WakeWord` port.
#[derive(Clone, Debug)]
pub struct WakeSensitivity {
    household_default: f32,
    per_device: HashMap<DeviceId, f32>,
}

impl WakeSensitivity {
    /// A household default, which every device uses until it gets its own.
    pub fn new(household_default: f32) -> Self {
        Self {
            household_default: household_default.clamp(0.0, 1.0),
            per_device: HashMap::new(),
        }
    }

    /// Give one device its own value.
    pub fn set_for_device(&mut self, device: DeviceId, sensitivity: f32) {
        self.per_device.insert(device, sensitivity.clamp(0.0, 1.0));
    }

    /// Take the device's own value away, so it uses the household default again.
    pub fn clear_for_device(&mut self, device: &DeviceId) {
        self.per_device.remove(device);
    }

    /// The value for this device.
    pub fn for_device(&self, device: &DeviceId) -> f32 {
        self.per_device
            .get(device)
            .copied()
            .unwrap_or(self.household_default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_uses_its_own_value_or_the_household_default() {
        let device = DeviceId("kitchen".into());
        let mut sensitivity = WakeSensitivity::new(0.8);
        assert_eq!(sensitivity.for_device(&device), 0.8);
        sensitivity.set_for_device(device.clone(), 0.6);
        assert_eq!(sensitivity.for_device(&device), 0.6);
        sensitivity.clear_for_device(&device);
        assert_eq!(sensitivity.for_device(&device), 0.8);
    }
}
