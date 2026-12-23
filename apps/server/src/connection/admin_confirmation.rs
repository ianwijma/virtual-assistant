//! An admin confirms at a household device with a code sent by email, so that
//! the device may remove itself. The messages and their rules are in
//! `heem_protocol::admin_confirmation`.
//!
//! Nothing here is stored: the wrong tries are kept in memory per device, and a
//! confirmation lives in its connection's session.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::admin_confirmation::AdminConfirmationRefusedReason;
use heem_protocol::ids::DeviceId;
use heem_protocol::people::Role;

use crate::bootstrap::AppState;
use crate::identity::{Identity, normalize_email};
use crate::mail::{MailAccount, send_sign_in_code};
use crate::pairing::codes::EMAILED;

/// How long a confirmation holds, in seconds.
pub(super) const VALID_FOR_SECONDS: u32 = 5 * 60;

/// How many wrong tries block a device.
const MAX_WRONG_TRIES: usize = 5;

/// How long a block lasts, and how long a wrong try counts: the life of a code.
const BLOCK_MS: u64 = 10 * 60 * 1000;

/// An admin confirmed on this connection: for which device, and until when.
pub(super) struct Confirmation {
    device: DeviceId,
    /// On the clock's monotonic time.
    end_ms: u64,
}

impl Confirmation {
    /// A confirmation that starts now.
    pub(super) fn new(device: DeviceId, clock: &dyn Clock) -> Self {
        let end_ms = clock.monotonic_ms() + u64::from(VALID_FOR_SECONDS) * 1000;
        Self { device, end_ms }
    }

    /// Whether it still holds for this device.
    pub(super) fn holds(&self, device: &DeviceId, clock: &dyn Clock) -> bool {
        self.device == *device && clock.monotonic_ms() < self.end_ms
    }
}

/// The wrong tries of one device.
#[derive(Default)]
struct DeviceTries {
    /// When each wrong try that may still count was made.
    wrong_at_ms: Vec<u64>,
    blocked_until_ms: Option<u64>,
}

/// The wrong confirmation codes per device, across connections and codes.
pub struct ConfirmationTries {
    clock: Arc<dyn Clock>,
    devices: Mutex<HashMap<DeviceId, DeviceTries>>,
}

impl ConfirmationTries {
    /// No device has tried yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            devices: Mutex::default(),
        }
    }

    fn devices(&self) -> std::sync::MutexGuard<'_, HashMap<DeviceId, DeviceTries>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the device may not try now.
    pub(super) fn is_blocked(&self, device: &DeviceId) -> bool {
        let now = self.clock.monotonic_ms();
        self.devices()
            .get(device)
            .and_then(|tries| tries.blocked_until_ms)
            .is_some_and(|until| now < until)
    }

    /// Count one wrong try. `true` when it blocks the device.
    fn count_wrong(&self, device: &DeviceId) -> bool {
        let now = self.clock.monotonic_ms();
        let mut devices = self.devices();
        let tries = devices.entry(device.clone()).or_default();
        tries
            .wrong_at_ms
            .retain(|at| now.saturating_sub(*at) <= BLOCK_MS);
        tries.wrong_at_ms.push(now);
        if tries.wrong_at_ms.len() < MAX_WRONG_TRIES {
            return false;
        }
        // After the block the count starts again.
        tries.wrong_at_ms.clear();
        tries.blocked_until_ms = Some(now + BLOCK_MS);
        true
    }

    /// Forget the wrong tries of a device.
    fn clear(&self, device: &DeviceId) {
        self.devices().remove(device);
    }
}

/// Whether the address is that of an admin who is not removed.
fn is_admin(identity: &Identity, email: &str) -> Result<bool, PortError> {
    Ok(identity
        .person_by_email(email)?
        .is_some_and(|person| !person.removed && person.role == Role::Admin))
}

/// Mail a code to the address when it is an admin's. All of it happens in a task
/// of its own, so the caller's answer and its timing tell nothing about the
/// address. Any other address is left alone, its own sign-in code too.
pub(super) fn mail_code(state: &AppState, email: &str) {
    let state = state.clone();
    let email = normalize_email(email);
    tokio::spawn(async move {
        match is_admin(&state.identity, &email) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                tracing::warn!("a confirmation code could not be mailed: {error}");
                return;
            }
        }
        let Some(account) = MailAccount::load(&state.vault).ok().flatten() else {
            tracing::warn!("a confirmation code could not be mailed: no mail account");
            return;
        };
        let Some((code, number)) = state.sign_in_codes.issue_numbered(&email, EMAILED) else {
            tracing::warn!("a confirmation code could not be mailed: no code could be made");
            return;
        };
        if let Err(error) = send_sign_in_code(&account, &email, &code).await {
            tracing::warn!("a confirmation code could not be mailed: {error}");
            state.sign_in_codes.forget_code(&email, number);
        }
    });
}

/// Check the code a device gives. Call it with the write lock held, so that the
/// person's role is that of this moment and no two tries pass the block at once.
///
/// The code store is asked only for an admin's address, so no device can use up
/// or lock anyone else's sign-in code.
pub(super) fn check_code(
    state: &AppState,
    device: &DeviceId,
    email: &str,
    code: &str,
) -> Result<Result<(), AdminConfirmationRefusedReason>, PortError> {
    let tries = &state.confirmation_tries;
    if tries.is_blocked(device) {
        return Ok(Err(AdminConfirmationRefusedReason::TooManyTries));
    }
    let email = normalize_email(email);
    if is_admin(&state.identity, &email)? && state.sign_in_codes.check(&email, code) {
        tries.clear(device);
        return Ok(Ok(()));
    }
    Ok(Err(if tries.count_wrong(device) {
        AdminConfirmationRefusedReason::TooManyTries
    } else {
        AdminConfirmationRefusedReason::Wrong
    }))
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;

    fn tablet() -> DeviceId {
        DeviceId("tablet".to_string())
    }

    #[test]
    fn a_confirmation_ends_after_five_minutes() {
        let clock = FakeClock::new(Timestamp(1_000));
        let confirmation = Confirmation::new(tablet(), &clock);
        clock.advance(5 * 60 * 1000 - 1);
        assert!(confirmation.holds(&tablet(), &clock));
        clock.advance(1);
        assert!(!confirmation.holds(&tablet(), &clock));
    }

    #[test]
    fn a_block_ends_after_ten_minutes() {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let tries = ConfirmationTries::new(clock.clone());
        for _ in 0..4 {
            assert!(!tries.count_wrong(&tablet()));
        }
        assert!(tries.count_wrong(&tablet()));
        clock.advance(10 * 60 * 1000 - 1);
        assert!(tries.is_blocked(&tablet()));
        clock.advance(1);
        assert!(!tries.is_blocked(&tablet()));
        // The count starts again.
        assert!(!tries.count_wrong(&tablet()));
    }
}
