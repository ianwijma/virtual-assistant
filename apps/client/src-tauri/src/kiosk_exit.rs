//! Leaving kiosk mode on a household tablet (decisions 1824, 1825). The page
//! does not decide: the relay hears the server accept an admin's code, and
//! this keeps one permission to leave from it, in memory. `leave_kiosk` uses
//! it up. It ends by itself after [`PERMISSION_LASTS`], and is dropped when a
//! new code check is sent, when the connection ends and at a new sign-in.
//!
//! The other way out is the switch on the device's page in the admin panel
//! (decision 1822), the device setting `kiosk_mode`. It comes with the sync,
//! also after the device was offline. `leave_kiosk_if_switched_off` reads what
//! the server sent, so the page cannot leave by asking.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use heem_bridge::relay::OwnCodeCheck;
use heem_core::settings::SettingOwner;
use heem_protocol::Envelope;
use heem_protocol::ids::DeviceId;
use heem_protocol::session::Welcome;
use heem_protocol::signin::Granted;

use crate::storage::setting_values::StoredSettingValue;

/// Whether this server message says that the device is not a household one: a
/// grant that names a person, or a welcome that does not know the device or
/// names a person. A welcome counts only with a kept sign-in: a locked tablet
/// that was reset stays held through its new set-up.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn ends_kiosk(message: &str, signed_in: impl FnOnce() -> bool) -> bool {
    if !message.contains("session.welcome") && !message.contains("signin.granted") {
        return false;
    }
    let Ok(envelope) = Envelope::from_json(message) else {
        return false;
    };
    if let Some(Ok(granted)) = envelope.decode::<Granted>() {
        return granted.person.is_some();
    }
    matches!(
        envelope.decode::<Welcome>(),
        Some(Ok(welcome)) if welcome.device.is_none() || welcome.person.is_some()
    ) && signed_in()
}

/// How long a yes of the server holds: the page asks to leave at once.
const PERMISSION_LASTS: Duration = Duration::from_secs(10);

/// The one permission to leave kiosk mode: when the server said yes.
#[derive(Clone, Default)]
pub struct KioskExit(Arc<Mutex<Option<Instant>>>);

impl KioskExit {
    /// The one of this process: a phone's relay may run before the app does.
    #[cfg(mobile)]
    pub fn of_process() -> Self {
        static OF_PROCESS: std::sync::LazyLock<KioskExit> =
            std::sync::LazyLock::new(KioskExit::default);
        OF_PROCESS.clone()
    }

    pub fn heard(&self, check: OwnCodeCheck, now: Instant) {
        *self.lock() = match check {
            OwnCodeCheck::Sent => None,
            OwnCodeCheck::Accepted => Some(now),
        };
    }

    /// The connection ended, or this device signed in anew.
    pub fn drop_permission(&self) {
        *self.lock() = None;
    }

    /// Use the permission up. False when there is none that still holds.
    fn take(&self, now: Instant) -> bool {
        self.lock()
            .take()
            .is_some_and(|given| now.saturating_duration_since(given) < PERMISSION_LASTS)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Instant>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Leave kiosk mode, once, after the server accepted an admin's code.
#[cfg(mobile)]
#[tauri::command]
pub fn leave_kiosk(
    window: tauri::WebviewWindow,
    exit: tauri::State<'_, KioskExit>,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Only the main window may leave kiosk mode.".to_owned());
    }
    if !exit.take(Instant::now()) {
        return Err("No admin's code was just accepted.".to_owned());
    }
    #[cfg(target_os = "android")]
    {
        crate::app_settings::call_activity(&window, "leaveKiosk")
    }
    #[cfg(not(target_os = "android"))]
    {
        Err("Kiosk mode is on Android only.".to_owned())
    }
}

/// Whether an admin switched kiosk mode off for this device. Not set is on.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn switched_off(values: &[StoredSettingValue], own_device: &DeviceId) -> bool {
    values.iter().any(|stored| {
        stored.setting_key == "kiosk_mode"
            && matches!(&stored.owner, SettingOwner::Device(device) if device == own_device)
            && stored.value == serde_json::Value::Bool(false)
    })
}

/// Leave kiosk mode when the server's setting for this device says so, and do
/// nothing otherwise. The page asks at its start and after each setting change.
#[cfg(mobile)]
#[tauri::command]
pub fn leave_kiosk_if_switched_off(window: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if window.label() == "main" && crate::phone_relay::kiosk_switched_off() {
        return crate::app_settings::call_activity(&window, "leaveKiosk");
    }
    #[cfg(not(target_os = "android"))]
    let _ = window;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_devices_own_switch_lets_it_go() {
        let own = DeviceId("d1".into());
        let stored = |device: &str, on: bool| StoredSettingValue {
            owner: SettingOwner::Device(DeviceId(device.into())),
            setting_key: "kiosk_mode".into(),
            value: serde_json::Value::Bool(on),
            version: 1,
        };
        assert!(!switched_off(&[], &own));
        assert!(!switched_off(&[stored("d1", true)], &own));
        assert!(!switched_off(&[stored("d2", false)], &own));
        assert!(switched_off(
            &[stored("d2", true), stored("d1", false)],
            &own
        ));
    }

    fn accepted(at: Instant) -> KioskExit {
        let exit = KioskExit::default();
        exit.heard(OwnCodeCheck::Accepted, at);
        exit
    }

    #[test]
    fn a_permission_is_used_once() {
        let now = Instant::now();
        assert!(!KioskExit::default().take(now));
        let exit = accepted(now);
        assert!(exit.take(now));
        assert!(!exit.take(now));
    }

    #[test]
    fn a_permission_ends_after_ten_seconds() {
        let now = Instant::now();
        assert!(accepted(now).take(now + Duration::from_millis(9_999)));
        assert!(!accepted(now).take(now + Duration::from_secs(10)));
    }

    #[test]
    fn a_new_check_an_ended_connection_and_a_sign_in_drop_it() {
        let now = Instant::now();
        let exit = accepted(now);
        exit.heard(OwnCodeCheck::Sent, now);
        assert!(!exit.take(now));
        // What the end of a connection and a sign-in call.
        let exit = accepted(now);
        exit.drop_permission();
        assert!(!exit.take(now));
    }
}
