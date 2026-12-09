//! Feedback on the server: bug reports and suggestions people give the assistant.
//!
//! A report is kept until an admin reviews it, takes out what should not go
//! public and sends it to GitHub, once, under the admin's own account.
//!
//! The service is built in `bootstrap::AppState`, and its tools are registered there.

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
