//! Feedback on the server: bug reports and suggestions people give the assistant.
//!
//! A report is kept until an admin reviews it, takes out what should not go
//! public and sends it to GitHub, once, under the admin's own account.
//!
//! The service is built in `bootstrap::AppState`, and its tools are registered there.

mod github;
mod preview;
mod server_log_lines;
mod service;
mod store;

#[cfg(test)]
mod tests;

/// For the drives of `scripts/`: a stand-in for GitHub on this machine. A
/// release build does not read it.
#[cfg(debug_assertions)]
pub(crate) const TEST_GITHUB_URL_VARIABLE: &str = "HEEM_TEST_GITHUB_URL";

pub use github::{CreateIssueError, GitHubIssue, GitHubIssues, IssueTracker};
pub use preview::{DEVICE_TYPE_FACT_LABEL, IssuePreview, build_preview};
pub use server_log_lines::{
    SERVER_LOG_LINES_KEPT, ServerLogAttachments, ServerLogLineLayer, recent_server_log_lines,
    server_log_layer,
};
pub use service::{
    AppReport, FeedbackError, FeedbackService, KeepReport, ReportAttachments, ReportNotifier,
    ReportReview,
};
pub use store::{
    AttachmentContent, LogRemoval, ReportStatus, ReportSummary, SentIssue, SqliteFeedbackStore,
    StoredAttachment, StoredReport,
};

/// The repository reports go to when the setting is not set.
pub const DEFAULT_FEEDBACK_REPOSITORY: &str = "ianwijma/virtual-assistant-feedback";

/// The name an admin's GitHub token is kept under in the vault.
pub fn github_token_secret_name(person_key: &str) -> String {
    format!("github_token_{person_key}")
}
