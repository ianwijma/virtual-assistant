//! The feedback service: keeps reports, tells the admins and sends a report on as an issue.

use std::fmt;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::SettingOwner;
use heem_modules::feedback::{FeedbackFiler, FiledReport, ReportKey, ReportKind};

use super::github::IssueTracker;
use super::preview::{IssuePreview, build_preview};
use super::store::{
    AttachmentContent, NewReport, ReportStatus, ReportSummary, SentIssue, SqliteFeedbackStore,
    StoredReport,
};
use super::{DEFAULT_FEEDBACK_REPOSITORY, FEEDBACK_REPOSITORY_SETTING, github_token_secret_name};
use crate::db::Database;
use crate::identity::Identity;
use crate::identity::secrets::new_id;
use crate::notifications::NotificationService;
use crate::settings::SqliteSettingStore;
use crate::vault::Vault;

/// What is attached to a report. The real source is not decided yet.
pub trait ReportAttachments: Send + Sync {
    /// The facts: app version, platform and device type, as label and value.
    fn facts(&self, actor: &Actor) -> Vec<(String, String)>;
    /// The recent log lines.
    fn recent_logs(&self, actor: &Actor) -> Vec<String>;
}

/// Tells the admins that a report waits for them.
pub trait ReportNotifier: Send + Sync {
    /// Post a notification for the household. It reaches every admin.
    fn report_filed(&self, title: &str, body: &str);
}

impl ReportNotifier for NotificationService {
    fn report_filed(&self, title: &str, body: &str) {
        self.post_to_household("Feedback", title, body);
    }
}

/// Why a report could not be changed or sent.
#[derive(Debug)]
pub enum FeedbackError {
    /// There is no such report or attachment.
    NotFound,
    /// Only an admin may do this.
    NotAnAdmin,
    /// The report is already sent, or is being sent.
    AlreadySent,
    /// The report changed after the preview was looked at.
    ReportChanged,
    /// The admin has not stored a GitHub token.
    NoGitHubToken,
    /// The tracker refused or could not be reached. The report waits for review.
    Tracker(PortError),
    /// The report could not be read or stored.
    Store(PortError),
}

impl fmt::Display for FeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "there is no such report"),
            Self::NotAnAdmin => write!(f, "only an admin may do this"),
            Self::AlreadySent => write!(f, "the report is already sent"),
            Self::ReportChanged => write!(f, "the report changed; look at the preview again"),
            Self::NoGitHubToken => write!(f, "the admin has no GitHub token"),
            Self::Tracker(error) => write!(f, "the issue was not created: {error}"),
            Self::Store(error) => write!(f, "feedback storage: {error}"),
        }
    }
}

impl std::error::Error for FeedbackError {}

impl From<PortError> for FeedbackError {
    fn from(error: PortError) -> Self {
        Self::Store(error)
    }
}

/// Reports from people, and the admins who send them on.
pub struct FeedbackService {
    store: SqliteFeedbackStore,
    settings: SqliteSettingStore,
    identity: Identity,
    clock: Arc<dyn Clock>,
    attachments: Arc<dyn ReportAttachments>,
    notifier: Arc<dyn ReportNotifier>,
    vault: Vault,
    tracker: Arc<dyn IssueTracker>,
}

impl FeedbackService {
    /// A service over the database.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        attachments: Arc<dyn ReportAttachments>,
        notifier: Arc<dyn ReportNotifier>,
        vault: Vault,
        tracker: Arc<dyn IssueTracker>,
    ) -> Self {
        Self {
            store: SqliteFeedbackStore::new(db.clone()),
            settings: SqliteSettingStore::new(db.clone()),
            identity: Identity::new(db, clock.clone()),
            clock,
            attachments,
            notifier,
            vault,
            tracker,
        }
    }

    /// Every report, the newest first. Admins only.
    pub fn reports(&self, admin: &Actor) -> Result<Vec<ReportSummary>, FeedbackError> {
        admin_person(admin)?;
        Ok(self.store.summaries()?)
    }

    /// One report with its attachments. Admins only.
    pub fn report(
        &self,
        report_key: &str,
        admin: &Actor,
    ) -> Result<Option<StoredReport>, FeedbackError> {
        admin_person(admin)?;
        Ok(self.store.report(report_key)?)
    }

    /// Leave one attachment out of the issue.
    pub fn remove_attachment(
        &self,
        report_key: &str,
        position: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        let found =
            self.store
                .remove_attachment(report_key, position, &person, self.clock.now().0)?;
        found.then_some(()).ok_or(FeedbackError::NotFound)
    }

    /// Leave every log line out of the issue.
    pub fn remove_all_logs(&self, report_key: &str, admin: &Actor) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        self.store
            .remove_all_logs(report_key, &person, self.clock.now().0)?;
        Ok(())
    }

    /// Put a removed attachment back.
    pub fn undo_removal(
        &self,
        report_key: &str,
        position: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        admin_person(admin)?;
        let found = self.store.undo_removal(report_key, position)?;
        found.then_some(()).ok_or(FeedbackError::NotFound)
    }

    /// Put back every log line that was removed.
    pub fn undo_remove_all_logs(
        &self,
        report_key: &str,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        admin_person(admin)?;
        self.store.undo_remove_all_logs(report_key)?;
        Ok(())
    }

    /// The issue as it will be created, from what is not removed. Admins only.
    pub fn preview(&self, report_key: &str, admin: &Actor) -> Result<IssuePreview, FeedbackError> {
        admin_person(admin)?;
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        Ok(build_preview(&report, &self.repository()?))
    }

    /// Create the issue under the admin's own GitHub account. Once only. Refused when the
    /// report changed, or the repository setting changed, since the preview with
    /// `review_revision` and `previewed_repository` was looked at.
    pub async fn send(
        &self,
        report_key: &str,
        review_revision: i64,
        previewed_repository: &str,
        admin: &Actor,
    ) -> Result<SentIssue, FeedbackError> {
        let person = admin_person(admin)?;
        let token = self
            .vault
            .get(&github_token_secret_name(&person))
            .ok_or(FeedbackError::NoGitHubToken)?;
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        if report.status != ReportStatus::WaitingForReview {
            return Err(FeedbackError::AlreadySent);
        }
        let repository = self.repository()?;
        if report.review_revision != review_revision || repository != previewed_repository {
            return Err(FeedbackError::ReportChanged);
        }
        // One statement takes the report: a second send finds it no longer waiting.
        if !self.store.claim_for_sending(report_key, review_revision)? {
            return Err(FeedbackError::AlreadySent);
        }
        let result = self
            .send_claimed(&report, &repository, &person, &token)
            .await;
        if result.is_err() {
            self.store.release_claim(report_key)?;
        }
        result
    }

    async fn send_claimed(
        &self,
        report: &StoredReport,
        repository: &str,
        person: &str,
        token: &str,
    ) -> Result<SentIssue, FeedbackError> {
        let preview = build_preview(report, repository);
        let issue = self
            .tracker
            .create_issue(&preview.repository, token, &preview.title, &preview.body)
            .await
            .map_err(FeedbackError::Tracker)?;
        self.store.mark_sent(
            &report.report_key,
            person,
            self.clock.now().0,
            &preview.repository,
            &issue,
        )?;
        Ok(issue)
    }

    /// Store the GitHub token of an admin.
    pub fn set_github_token(&self, admin: &Actor, token: &str) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        self.vault
            .set(&github_token_secret_name(&person), token)
            .map_err(|error| FeedbackError::Store(PortError::other(error.to_string())))
    }

    /// The name shown for the person who files. People have no name yet and the
    /// issue is public, so no part of the email address is used: an identified
    /// person is "a member", anyone else "a guest".
    fn display_name(&self, actor: &Actor) -> String {
        let known = actor
            .person
            .as_ref()
            .and_then(|id| self.identity.person_by_id(id).ok().flatten())
            .is_some();
        if known { "a member" } else { "a guest" }.to_string()
    }

    /// The repository reports go to: the household setting, or the default.
    fn repository(&self) -> Result<String, PortError> {
        let value = self
            .settings
            .value(&SettingOwner::Household, FEEDBACK_REPOSITORY_SETTING)?;
        Ok(value
            .and_then(|(value, _)| value.as_str().map(str::to_string))
            .unwrap_or_else(|| DEFAULT_FEEDBACK_REPOSITORY.to_string()))
    }
}

/// The key of the admin, or an error when the actor is not an admin.
fn admin_person(actor: &Actor) -> Result<String, FeedbackError> {
    match (&actor.person, actor.role) {
        (Some(person), Some(Role::Admin)) => Ok(person.0.clone()),
        _ => Err(FeedbackError::NotAnAdmin),
    }
}

#[async_trait::async_trait]
impl FeedbackFiler for FeedbackService {
    async fn file(&self, actor: &Actor, report: FiledReport) -> Result<ReportKey, PortError> {
        let report_key = new_id();
        let name = self.display_name(actor);
        let mut attachments: Vec<AttachmentContent> = self
            .attachments
            .facts(actor)
            .into_iter()
            .map(|(label, value)| AttachmentContent::Fact { label, value })
            .collect();
        attachments.extend(
            self.attachments
                .recent_logs(actor)
                .into_iter()
                .map(AttachmentContent::LogLine),
        );
        self.store.insert(
            &NewReport {
                report_key: &report_key,
                kind: report.kind,
                title: &report.title,
                words: &report.words,
                filed_by_person_key: actor.person.as_ref().map(|person| person.0.as_str()),
                filed_by_name: &name,
                filed_from_device_key: &actor.device.0,
                filed_at: self.clock.now().0,
            },
            &attachments,
        )?;
        let heading = match report.kind {
            ReportKind::BugReport => format!("Bug report from {name}"),
            ReportKind::Suggestion => format!("Suggestion from {name}"),
        };
        self.notifier.report_filed(&heading, &report.title);
        Ok(ReportKey(report_key))
    }
}
