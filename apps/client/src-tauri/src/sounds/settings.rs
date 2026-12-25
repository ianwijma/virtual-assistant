//! This device's alert settings, read when a sound or a vibration is due.
//!
//! The device store follows changes made here and in the admin panel, so
//! reading it each time keeps the sounds live.

use heem_core::settings::SettingOwner;

use crate::storage::DeviceStore;
use crate::storage::setting_values::StoredSettingValue;

/// The settings, with the defaults of `settings.md`: conversation sounds off,
/// other sounds on, the sound of a sent clipboard item on, a click on a
/// ringing timer's card stops it, vibration off. A missing value is the
/// default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertSettings {
    pub conversation_sounds: bool,
    pub other_sounds: bool,
    /// Whether a clipboard item sent to this desktop has a sound. It is one
    /// of the other sounds, so it needs those on too.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub clipboard_arrival_sound: bool,
    /// What a click on the card of a ringing timer does: `stop` or
    /// `open_timers`.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub timer_card_click: String,
    /// `on`, `off_in_conversation` or `off`.
    pub vibration: String,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            conversation_sounds: false,
            other_sounds: true,
            clipboard_arrival_sound: true,
            timer_card_click: "stop".into(),
            vibration: "off".into(),
        }
    }
}

/// The settings of this device (the one signed in), from the device store.
/// The defaults while no device is signed in.
pub fn own_alert_settings(store: &DeviceStore) -> AlertSettings {
    match store.signed_in_generation() {
        Ok(Some(signed_in)) => alert_settings(store, &signed_in.device.0),
        _ => AlertSettings::default(),
    }
}

/// The settings of the device `device_id`, from the device store.
fn alert_settings(store: &DeviceStore, device_id: &str) -> AlertSettings {
    store.setting_values().map_or_else(
        |_| AlertSettings::default(),
        |values| alert_settings_from(&values, device_id),
    )
}

fn alert_settings_from(values: &[StoredSettingValue], device_id: &str) -> AlertSettings {
    let mut settings = AlertSettings::default();
    let own = values.iter().filter(
        |stored| matches!(&stored.owner, SettingOwner::Device(device) if device.0 == device_id),
    );
    for stored in own {
        match (stored.setting_key.as_str(), &stored.value) {
            ("conversation_sounds", serde_json::Value::Bool(on)) => {
                settings.conversation_sounds = *on;
            }
            ("other_sounds", serde_json::Value::Bool(on)) => settings.other_sounds = *on,
            ("clipboard_arrival_sound", serde_json::Value::Bool(on)) => {
                settings.clipboard_arrival_sound = *on;
            }
            ("timer_card_click", serde_json::Value::String(value)) => {
                settings.timer_card_click.clone_from(value);
            }
            ("vibration", serde_json::Value::String(value)) => settings.vibration.clone_from(value),
            _ => {}
        }
    }
    settings
}
