//! Settings on the server: values kept per scope, saved as `setting.changed`
//! events, with an audit log and undo.
//!
//! One [`SettingsService`] is built in `AppState`. A connection calls `save`
//! for pushed `setting.changed` changes.

mod service;
pub(crate) mod store;

#[cfg(test)]
mod tests;

pub use service::{
    DeviceAccessOwners, DeviceOwners, InvalidSetting, RefusedSetting, SaveOutcome, SettingWrite,
    SettingsService, UndoError, UndoOutcome,
};
pub use store::SqliteSettingStore;
