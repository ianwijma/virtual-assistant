//! The voice parts in the running server: the summoner, the voice stores and the wake sensitivity.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use heem_core::ports::clock::Clock;
use heem_core::settings::SettingOwner;
use heem_voice::wake::{FalseWakeLog, WakeSensitivity};
use tokio::task::JoinHandle;

use super::AppState;
use super::notifications::TableDirectory;
use crate::settings::SqliteSettingStore;
use crate::summoning::{HeardBest, SqliteSummoningLog, Summoner, SummoningSettings};

/// The household and device setting that holds the wake word sensitivity, as a
/// JSON number from 0 to 1: the lowest match score that wakes (the value the
/// `WakeWord` port takes).
pub const WAKE_WORD_SENSITIVITY_SETTING: &str = "wake_word_sensitivity";

// Interim value (decision 1234 in docs/decisions.md), used when the household
// has no stored value. 0.8 holds until a test in a real room.
const WAKE_SENSITIVITY_HOUSEHOLD_DEFAULT: f32 = 0.8;

// Interim value (decision 1235 in docs/decisions.md): how long before the
// close the character winds down. 5 seconds holds until it is seen on a device.
const WINDING_DOWN_BEFORE_MS: u64 = 5_000;

/// Time passes for the summoner this often.
const SUMMONING_TICK: Duration = Duration::from_millis(50);

/// A summoner that writes its decisions to the summoning log. The false wake
/// count is answered from that table (`false_wake_count_since`). The summoner
/// still needs a `FalseWakeLog` to record into; nothing reads this one.
pub fn build_summoner(clock: Arc<dyn Clock>, log: Arc<SqliteSummoningLog>) -> Summoner {
    Summoner::new(
        SummoningSettings::new(WINDING_DOWN_BEFORE_MS),
        clock,
        log,
        Box::new(HeardBest),
        Arc::new(FalseWakeLog::default()),
    )
}

/// The wake sensitivity before any setting is read.
pub fn default_wake_sensitivity() -> WakeSensitivity {
    WakeSensitivity::new(WAKE_SENSITIVITY_HOUSEHOLD_DEFAULT)
}

/// Read the household value and each device's own value from the settings, and
/// replace what `target` holds.
pub fn load_wake_sensitivity(
    settings: &SqliteSettingStore,
    directory: &TableDirectory,
    target: &RwLock<WakeSensitivity>,
) {
    let household = stored_wake_sensitivity(settings, &SettingOwner::Household)
        .unwrap_or(WAKE_SENSITIVITY_HOUSEHOLD_DEFAULT);
    let mut loaded = WakeSensitivity::new(household);
    for device in directory.devices() {
        let owner = SettingOwner::Device(device.clone());
        if let Some(value) = stored_wake_sensitivity(settings, &owner) {
            loaded.set_for_device(device, value);
        }
    }
    *target.write().unwrap() = loaded;
}

/// The wake sensitivity stored for one owner. A missing or unreadable value is `None`.
fn stored_wake_sensitivity(settings: &SqliteSettingStore, owner: &SettingOwner) -> Option<f32> {
    match settings.value(owner, WAKE_WORD_SENSITIVITY_SETTING) {
        Ok(Some((value, _))) => match serde_json::from_value(value) {
            Ok(decoded) => Some(decoded),
            Err(error) => {
                tracing::warn!("cannot read the setting {WAKE_WORD_SENSITIVITY_SETTING}: {error}");
                None
            }
        },
        Ok(None) => None,
        Err(error) => {
            tracing::warn!("cannot read the setting {WAKE_WORD_SENSITIVITY_SETTING}: {error}");
            None
        }
    }
}

/// Let time pass for the summoner, every 50 ms.
pub fn spawn_summoning_ticks(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(SUMMONING_TICK);
        loop {
            interval.tick().await;
            state.summoner.lock().unwrap().tick();
        }
    })
}
