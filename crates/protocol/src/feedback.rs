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
    /// What the person wrote. Kept as it is: an admin's edit is kept beside it.
    pub words: String,
    /// The version of the app. The admin panel leaves it empty: it comes with
    /// the server, which fills in its own version.
    pub app_version: String,
    /// For example `linux`, `android`.
    pub platform: String,
    /// For example `Phone`, `Desktop`.
    pub device_type: String,
    /// The app's own recent log lines, oldest first.
    pub app_log_lines: Vec<String>,
    /// The pictures the person added, as base64 of a JPEG or PNG file, at most
    /// [`REPORT_PICTURES_MAX`]. The server keeps only what is seen in them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub pictures_base64: Vec<String>,
}

/// The most pictures of one report.
pub const REPORT_PICTURES_MAX: usize = 4;

/// The most bytes of one picture file. A page makes its pictures smaller first. A
/// whole report has to go out within the time one message may take, also over a
/// phone's connection away from home.
pub const REPORT_PICTURE_BYTES_MAX: usize = 500_000;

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

/// Server to one device: a person made a report by talking to an assistant on it.
/// The app says what goes with the report, with `feedback.device_described`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DescribeReportDevice {
    /// Names this question, so the answer can say which one it answers.
    pub description_key: String,
}

impl Message for DescribeReportDevice {
    const TYPE: &'static str = "feedback.describe_device";
}

/// Device to server: the app, and its own recent log lines. Answers
/// `feedback.describe_device`, on the same connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportDeviceDescribed {
    /// The key of the question.
    pub description_key: String,
    /// The version of the app.
    pub app_version: String,
    /// For example `linux`, `android`.
    pub platform: String,
    /// The app's own recent log lines, oldest first.
    pub app_log_lines: Vec<String>,
}

impl Message for ReportDeviceDescribed {
    const TYPE: &'static str = "feedback.device_described";
}

/// Server to the devices of every admin: a report came in, or one was sent or
/// marked as reported. A page that lists the reports reads them again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ReportsChanged {}

impl Message for ReportsChanged {
    const TYPE: &'static str = "feedback.reports_changed";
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
    /// The report home refused that this one takes the place of, when the app
    /// still keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub replaces_device_report_key: Option<String>,
    /// The pictures the person added, as in `feedback.file`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub pictures_base64: Vec<String>,
}

impl Message for DeviceFeedbackFile {
    const TYPE: &'static str = "device_copy.feedback_file";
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
