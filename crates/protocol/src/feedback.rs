//! Feedback from the apps: a device files a bug report or a suggestion.
//!
//! The admin side (`feedback.list`, `feedback.preview`, ...) is in `admin.rs`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Whether the person reports a bug or suggests a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackKind {
    /// Something does not work.
    BugReport,
    /// Something the person would like.
    Suggestion,
}

/// A device files a report or a suggestion. Anyone with a session may file one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileFeedback {
    /// A bug report or a suggestion.
    pub kind: FeedbackKind,
    /// What the person wrote. Never changed later.
    pub words: String,
    /// The version of the app.
    pub app_version: String,
    /// For example `linux`, `android`.
    pub platform: String,
    /// For example `Phone`, `Desktop`.
    pub device_type: String,
    /// The app's own recent log lines, oldest first.
    pub app_log_lines: Vec<String>,
}

impl Message for FileFeedback {
    const TYPE: &'static str = "feedback.file";
}

/// Server to device: the report is kept and the admins are told. Answers `feedback.file`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FeedbackFiled {
    /// The key of the kept report.
    pub report_key: String,
}

impl Message for FeedbackFiled {
    const TYPE: &'static str = "feedback.filed";
}
