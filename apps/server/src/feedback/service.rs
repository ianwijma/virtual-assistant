//! The feedback service: keeps reports, tells the admins and sends a report on as an issue.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex};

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
    // Reports that are being sent now: a second send must not start.
    sending: Mutex<HashSet<String>>,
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
            sending: Mutex::new(HashSet::new()),
        }
    }

    /// Every report, the newest first.
    pub fn reports(&self) -> Result<Vec<ReportSummary>, PortError> {
        self.store.summaries()
    }

    /// One report with its attachments.
    pub fn report(&self, report_key: &str) -> Result<Option<StoredReport>, PortError> {
        self.store.report(report_key)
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
    pub fn undo_removal(&self, report_key: &str, position: i64) -> Result<(), FeedbackError> {
        let found = self.store.undo_removal(report_key, position)?;
        found.then_some(()).ok_or(FeedbackError::NotFound)
    }

    /// The issue as it will be created, from what is not removed.
    pub fn preview(&self, report_key: &str) -> Result<IssuePreview, FeedbackError> {
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        Ok(build_preview(&report, &self.repository()?))
    }

    /// Create the issue under the admin's own GitHub account. Once only.
    pub async fn send(&self, report_key: &str, admin: &Actor) -> Result<SentIssue, FeedbackError> {
        let person = admin_person(admin)?;
        let token = self
            .vault
            .get(&github_token_secret_name(&person))
            .ok_or(FeedbackError::NoGitHubToken)?;
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        if report.status == ReportStatus::Sent {
            return Err(FeedbackError::AlreadySent);
        }
        if !self.sending.lock().unwrap().insert(report_key.to_string()) {
            return Err(FeedbackError::AlreadySent);
        }
        let result = self.send_unguarded(&report, &person, &token).await;
        self.sending.lock().unwrap().remove(report_key);
        result
    }

    async fn send_unguarded(
        &self,
        report: &StoredReport,
        person: &str,
        token: &str,
    ) -> Result<SentIssue, FeedbackError> {
        let repository = self.repository()?;
        let preview = build_preview(report, &repository);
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

    /// The name shown for the person who files: the part of their email before
    /// the `@` (people have no name yet, and the issue is public). `Guest` when unknown.
    fn display_name(&self, actor: &Actor) -> String {
        actor
            .person
            .as_ref()
            .and_then(|id| self.identity.person_by_id(id).ok().flatten())
            .and_then(|person| person.email.split('@').next().map(str::to_string))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Guest".to_string())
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
