//! Feedback on the server: bug reports and suggestions people give the assistant.
//!
//! A report is kept until an admin reviews it, takes out what should not go
//! public and sends it to GitHub, once, under the admin's own account.
//!
//! This module is not hooked up yet. The later wiring pull request needs to:
//!
//! - build one [`FeedbackService`] in `AppState`, with a real
//!   [`ReportAttachments`] (the app sends its facts and logs with the report;
//!   the server adds its own log lines) and
//!   [`GitHubIssues`];
//! - give `heem_modules::feedback::feedback_tools` the service as its filer.

mod github;
mod preview;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use github::{GitHubIssue, GitHubIssues, IssueTracker};
pub use preview::{DEVICE_TYPE_FACT_LABEL, IssuePreview, build_preview};
pub use service::{FeedbackError, FeedbackService, ReportAttachments, ReportNotifier};
pub use store::{
    AttachmentContent, ReportStatus, ReportSummary, SentIssue, SqliteFeedbackStore,
    StoredAttachment, StoredReport,
};

/// The household setting that holds the repository reports are sent to.
pub const FEEDBACK_REPOSITORY_SETTING: &str = "feedback_repository";

/// The repository reports go to when the setting is not set.
pub const DEFAULT_FEEDBACK_REPOSITORY: &str = "ianwijma/virtual-assistant-feedback";

/// The name an admin's GitHub token is kept under in the vault.
pub fn github_token_secret_name(person_key: &str) -> String {
    format!("github_token_{person_key}")
}
