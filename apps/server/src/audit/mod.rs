//! The audit log of setting changes. Undo lives in the settings service.

mod store;

pub use store::{AuditFilter, SettingChangeEntry, SqliteAuditLog, record_in};
