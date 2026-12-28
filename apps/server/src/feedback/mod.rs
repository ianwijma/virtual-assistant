//! Feedback on the server: bug reports and suggestions people give the assistant.
//!
//! A report is kept until an admin reviews it, takes out what should not go
//! public and sends it to GitHub, once, under the admin's own account.
//!
//! The service is built in `bootstrap::AppState`, and its tools are registered there.

mod device_description;
mod github;
mod pictures;
mod preview;
mod server_log_lines;
mod service;
mod store;
mod without_secrets;

#[cfg(test)]
mod tests;

/// For the drives of `scripts/`: a stand-in for GitHub on this machine. A
/// release build does not read it.
#[cfg(debug_assertions)]
pub(crate) const TEST_GITHUB_URL_VARIABLE: &str = "HEEM_TEST_GITHUB_URL";

pub use device_description::{DeviceDescriptions, LiveReportAttachments};
pub use github::{CreateIssueError, GitHubIssue, GitHubIssues, IssueTracker, TokenCheck};
// What an assistant's tool files a report with, also for the tests of the app.
pub use heem_modules::feedback::{FeedbackFiler, FiledReport, ReportKind};
pub use pictures::{CleanPicture, PictureProblem, clean_pictures};
pub use preview::{
    DEVICE_TYPE_FACT_LABEL, IssuePreview, build_preview, new_issue_link, one_line_title,
};
pub use server_log_lines::{
    SERVER_LOG_LINES_KEPT, ServerLogLineLayer, recent_server_log_lines, server_log_layer,
};
pub use service::{
    AppReport, DeviceDetails, FeedbackError, FeedbackService, KeepReport, ReportAttachments,
    ReportNotifier, ReportReview, SentReport, TokenState,
};
pub use store::{
    AttachmentContent, LogRemoval, ReportStatus, ReportSummary, SentIssue, SqliteFeedbackStore,
    StoredAttachment, StoredPicture, StoredReport,
};

/// The repository reports go to when the setting is not set.
pub const DEFAULT_FEEDBACK_REPOSITORY: &str = "ianwijma/virtual-assistant-feedback";

/// The name an admin's GitHub token is kept under in the vault.
pub fn github_token_secret_name(person_key: &str) -> String {
    format!("{GITHUB_TOKEN_SECRET_START}{person_key}")
}

const GITHUB_TOKEN_SECRET_START: &str = "github_token_";

/// Whether a secret of the vault is the GitHub token of someone other than `person_key`.
pub fn is_github_token_of_another(secret_name: &str, person_key: Option<&str>) -> bool {
    secret_name
        .strip_prefix(GITHUB_TOKEN_SECRET_START)
        .is_some_and(|owner| Some(owner) != person_key)
}
