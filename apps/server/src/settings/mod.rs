//! Settings on the server: values kept per scope, saved as `setting.changed`
//! events, with an audit log and undo.
//!
//! Not hooked up yet: a later wiring pull request builds one
//! [`SettingsService`] in `AppState` and calls `save` for pushed
//! `setting.changed` changes.

mod service;
pub(crate) mod store;

#[cfg(test)]
mod tests;

pub use service::{
    DeviceAccessOwners, DeviceOwners, RefusedSetting, SaveOutcome, SettingWrite, SettingsService,
    UndoError, UndoOutcome,
};
pub use store::SqliteSettingStore;
