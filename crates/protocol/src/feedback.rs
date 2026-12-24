//! Feedback from the apps: a device files a bug report or a suggestion.
//!
//! The admin side (`feedback.list`, `feedback.preview`, ...) is in `admin.rs`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::signin::DeviceForm;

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
    /// A random UUID made by the app, the same on every resend of one report, so
    /// that the server keeps it once.
    pub device_report_key: String,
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
    /// The key the app gave the report in `feedback.file`.
    pub device_report_key: String,
}

impl Message for FeedbackFiled {
    const TYPE: &'static str = "feedback.filed";
}

/// Server to device: the report is not kept. Answers `feedback.file`, except from a
/// device that is not signed in, which gets `permission.denied`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FeedbackRefused {
    /// The key the app gave the report in `feedback.file`.
    pub device_report_key: String,
    /// Why it is not kept.
    pub reason: String,
}

impl Message for FeedbackRefused {
    const TYPE: &'static str = "feedback.refused";
}

/// Page to the app's own core: file a report. The server never gets this.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceFeedbackFile {
    /// A random UUID made by the app, the same on every resend of one report.
    pub device_report_key: String,
    /// A bug report or a suggestion.
    pub kind: FeedbackKind,
    /// What the person wrote.
    pub words: String,
    /// Phone, tablet or desktop.
    pub device_form: DeviceForm,
}

impl Message for DeviceFeedbackFile {
    const TYPE: &'static str = "device_copy.feedback_file";
}

/// Page to the app's own core: the page no longer listens for what came of a
/// report it asked to file, named by the key of its `device_copy.feedback_file`.
/// The core keeps the report until home has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceFeedbackGiveUp {
    pub device_report_key: String,
}

impl Message for DeviceFeedbackGiveUp {
    const TYPE: &'static str = "device_copy.feedback_give_up";
}

/// What came of filing a report from the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FeedbackOutcome {
    /// The server has the report.
    Sent,
    /// The app keeps the report and sends it when home can be reached.
    Waiting,
    /// No answer from home, and nothing is kept.
    NotSent,
    /// The server did not keep the report.
    Refused {
        /// Why.
        reason: String,
    },
}

/// The app's core to its page: what came of `device_copy.feedback_file`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceFeedbackOutcome {
    /// Sent, waiting, not sent or refused.
    pub outcome: FeedbackOutcome,
}

impl Message for DeviceFeedbackOutcome {
    const TYPE: &'static str = "device_copy.feedback_outcome";
}
