//! The feedback service: keeps reports, tells the admins and sends a report on as an issue.

use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::{FEEDBACK_REPOSITORY, SettingOwner};
use heem_modules::feedback::{FeedbackFiler, FiledReport, ReportKey, ReportKind};
use heem_protocol::feedback::ReportsChanged;
use heem_protocol::ids::PersonId;
use heem_protocol::people::Role as PersonRole;
use rusqlite::Transaction;
use sha2::{Digest, Sha256};

use super::github::{CreateIssueError, IssueTracker, TokenCheck};
use super::pictures::{CleanPicture, PictureFolder};
use super::preview::{
    DEVICE_TYPE_FACT_LABEL, IssuePreview, PICTURES_COMING, PICTURES_FAILED, build_preview,
    in_place_of_the_line, new_issue_link, title_fits, with_pictures,
};
use super::store::{
    AttachmentContent, LogRemoval, NewPicture, NewReport, PictureUpload, ReportEdit, ReportStatus,
    ReportSummary, SentIssue, SqliteFeedbackStore, StoredReport,
};
use super::without_secrets::without_secrets;
use super::{DEFAULT_FEEDBACK_REPOSITORY, github_token_secret_name};
use crate::db::Database;
use crate::identity::Identity;
use crate::identity::secrets::new_id;
use crate::notifications::NotificationService;
use crate::settings::SqliteSettingStore;
use crate::vault::{Vault, VaultError};

/// What a device says of itself for a report. What is not known is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceDetails {
    /// The version of the app.
    pub app_version: Option<String>,
    /// For example `linux`, `android`.
    pub platform: Option<String>,
    /// For example `Phone`, `Desktop`.
    pub device_type: Option<String>,
    /// The app's own recent log lines, oldest first.
    pub app_log_lines: Vec<String>,
}

/// What is attached to a report.
#[async_trait::async_trait]
pub trait ReportAttachments: Send + Sync {
    /// The device a person made a report on by talking to an assistant. It may
    /// have to be asked, so this can take a few seconds.
    async fn device_details(&self, actor: &Actor) -> DeviceDetails;
    /// The server's own recent log lines, oldest first.
    fn server_log_lines(&self) -> Vec<String>;
}

/// How many of an app's own log lines a report keeps: the last ones.
pub const APP_LOG_LINES_KEPT: usize = 200;

/// The most characters of a title made from the person's words.
const TITLE_CHARS_MAX: usize = 80;

/// The most characters kept of the person's words.
const WORDS_CHARS_MAX: usize = 4_000;

/// The most characters of a title an admin writes. GitHub takes 256.
const EDITED_TITLE_CHARS_MAX: usize = 200;

/// The most characters kept of one log line sent by an app.
pub(super) const LOG_LINE_CHARS_MAX: usize = 180;

/// The most characters kept of the app version, the platform and the device type.
const FACT_CHARS_MAX: usize = 100;

/// The most characters of the key an app gives its report.
const DEVICE_REPORT_KEY_CHARS_MAX: usize = 100;

/// A report an app sent, before it is stored.
pub struct AppReport {
    /// The key the app gave the report, the same on every resend.
    pub device_report_key: String,
    /// A bug report or a suggestion.
    pub kind: ReportKind,
    /// What the person wrote.
    pub words: String,
    /// The version of the app.
    pub app_version: String,
    /// For example `linux`, `android`.
    pub platform: String,
    /// For example `Phone`, `Desktop`.
    pub device_type: String,
    /// The app's own recent log lines, oldest first.
    pub app_log_lines: Vec<String>,
    /// The pictures the person added, made anew.
    pub pictures: Vec<CleanPicture>,
}

/// What came of a send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentReport {
    /// The issue.
    pub issue: SentIssue,
    /// Why the pictures of the report are not in it.
    pub pictures_problem: Option<String>,
}

/// How long storing the pictures of an issue may take, and after that saying in
/// the issue that it failed. An admin waits for it.
const PICTURES_WAIT: Duration = Duration::from_secs(40);
const PICTURES_FAILED_WAIT: Duration = Duration::from_secs(10);

/// Stores a report in the transaction it is given, and says whether it was new.
pub type KeepReport<'a> = dyn FnMut(&Transaction<'_>) -> rusqlite::Result<bool> + 'a;

/// Tells the admins that a report waits for them.
pub trait ReportNotifier: Send + Sync {
    /// Store the report with `keep` and post a notification for the household
    /// about it, which reaches every admin: both are stored, or neither. A
    /// report that `keep` finds already stored tells nobody.
    fn report_filed(
        &self,
        title: &str,
        body: &str,
        report_key: &str,
        keep: &mut KeepReport<'_>,
    ) -> Result<(), PortError>;

    /// Tell the devices of the admins to read the list of reports again.
    fn reports_changed(&self);
}

impl ReportNotifier for NotificationService {
    fn report_filed(
        &self,
        title: &str,
        body: &str,
        report_key: &str,
        keep: &mut KeepReport<'_>,
    ) -> Result<(), PortError> {
        self.post_feedback_report(title, body, report_key, keep)
    }

    fn reports_changed(&self) {
        self.send_to_admins(&ReportsChanged {});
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
    /// The report has no words, or an edit leaves it without a title or words.
    NoWords,
    /// The title of an edit is longer than GitHub takes.
    TitleTooLong,
    /// The app's key for the report is empty or too long.
    BadDeviceReportKey,
    /// The report changed after the preview was looked at.
    ReportChanged,
    /// The admin has not stored a GitHub token.
    NoGitHubToken,
    /// GitHub does not take the token. It is not stored.
    TokenNotAccepted,
    /// The token may not create issues. It is not stored.
    TokenLacksRight,
    /// The tracker refused or could not be reached. The report waits for review.
    Tracker(PortError),
    /// The issue may have been created. The report is not sent again.
    SendUncertain(PortError),
    /// The report could not be read or stored.
    Store(PortError),
}

impl fmt::Display for FeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "there is no such report"),
            Self::NotAnAdmin => write!(f, "only an admin may do this"),
            Self::AlreadySent => write!(f, "the report is already sent"),
            Self::NoWords => write!(f, "the report has no title or no words"),
            Self::TitleTooLong => write!(f, "the title is too long for GitHub"),
            Self::BadDeviceReportKey => write!(f, "the report's key is empty or too long"),
            Self::ReportChanged => write!(f, "the report changed; look at the preview again"),
            Self::NoGitHubToken => write!(f, "the admin has no GitHub token"),
            Self::TokenNotAccepted => write!(f, "GitHub does not accept the token"),
            Self::TokenLacksRight => write!(f, "the token may not create issues"),
            Self::Tracker(error) => write!(f, "the issue was not created: {error}"),
            Self::SendUncertain(error) => {
                write!(
                    f,
                    "it is not certain that the issue was not created: {error}"
                )
            }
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

/// A report as an admin reviews it before sending.
pub struct ReportReview {
    /// The issue as it will be created.
    pub preview: IssuePreview,
    /// The report with its attachments, the removed ones too.
    pub report: StoredReport,
    /// The address of the issue, once it is sent.
    pub issue_url: Option<String>,
    /// Why the pictures of the report are not in that issue.
    pub pictures_problem: Option<String>,
    /// Whether this admin has stored a GitHub token.
    pub has_github_token: bool,
    /// GitHub's page for a new issue with the report filled in.
    pub new_issue_link: String,
    /// A send ended without saying whether the issue was made.
    pub is_send_uncertain: bool,
    /// What one undo of the logs puts back.
    pub log_undo: Option<LogRemoval>,
}

/// The state of an admin's own GitHub token. Never the token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenState {
    /// What GitHub says of it. `None` when there is no token.
    pub check: Option<TokenCheck>,
    /// The repository reports go to, as `owner/name`.
    pub repository: String,
}

/// A report whose send is running in this process. Dropping it ends that, also
/// when the send itself is dropped half way.
struct InFlight<'a> {
    sending: &'a Mutex<HashSet<String>>,
    report_key: &'a str,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.sending.lock().unwrap().remove(self.report_key);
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
    picture_folder: PictureFolder,
    /// The reports being sent now. Kept in memory: after a restart a report
    /// still marked `sending` has an unknown outcome.
    sending: Mutex<HashSet<String>>,
    /// Held while a token is stored or deleted, so a token checked for someone
    /// who stops being an admin meanwhile is not stored after the delete.
    changing_tokens: Mutex<()>,
}

impl FeedbackService {
    /// A service over the database, with the picture files in the data folder.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        attachments: Arc<dyn ReportAttachments>,
        notifier: Arc<dyn ReportNotifier>,
        vault: Vault,
        tracker: Arc<dyn IssueTracker>,
        data_dir: &Path,
    ) -> Self {
        let service = Self {
            store: SqliteFeedbackStore::new(db.clone()),
            settings: SqliteSettingStore::new(db.clone()),
            identity: Identity::new(db, clock.clone()),
            clock,
            attachments,
            notifier,
            vault,
            tracker,
            picture_folder: PictureFolder::new(data_dir),
            sending: Mutex::new(HashSet::new()),
            changing_tokens: Mutex::new(()),
        };
        service.finish_what_a_stop_left();
        service
    }

    /// A server that stops half way leaves picture files without a report, and
    /// pictures that were on their way into an issue. Nothing runs yet here.
    fn finish_what_a_stop_left(&self) {
        // Without the names nothing is deleted.
        match self.store.picture_file_names() {
            Ok(kept) => self.picture_folder.delete_all_but(&kept),
            Err(error) => tracing::warn!("the pictures of reports were not read: {error}"),
        }
        let failure = "the server stopped while it added them";
        if let Err(error) = self.store.fail_stopped_uploads(failure, self.clock.now().0) {
            tracing::warn!("stopped uploads of pictures were not noted: {error}");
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

    /// Leave one attachment out of the issue. Like every change below, refused
    /// when the report is no longer at the revision the admin looked at.
    pub fn remove_attachment(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        edited(self.store.remove_attachment(
            report_key,
            review_revision,
            position,
            &person,
            self.clock.now().0,
        )?)
    }

    /// Leave a picture out of the issue, or put it back.
    pub fn set_picture_removed(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
        is_removed: bool,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        let removed = is_removed.then_some((person.as_str(), self.clock.now().0));
        edited(
            self.store
                .set_picture_removed(report_key, review_revision, position, removed)?,
        )
    }

    /// The JPEG file of one picture, exactly as it goes into the issue. Admins only.
    pub fn picture(
        &self,
        report_key: &str,
        position: i64,
        admin: &Actor,
    ) -> Result<Vec<u8>, FeedbackError> {
        admin_person(admin)?;
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        let picture = report
            .pictures
            .iter()
            .find(|picture| picture.position == position)
            .ok_or(FeedbackError::NotFound)?;
        Ok(self.picture_folder.read(&picture.file_name)?)
    }

    /// Change the title and the words of the issue. What the person wrote is kept
    /// beside it.
    pub fn edit_text(
        &self,
        report_key: &str,
        review_revision: i64,
        title: &str,
        words: &str,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        let title = cut_chars(title.trim(), EDITED_TITLE_CHARS_MAX);
        let words = cut_chars(words.trim(), WORDS_CHARS_MAX);
        if title.is_empty() || words.is_empty() {
            return Err(FeedbackError::NoWords);
        }
        if !title_fits(&title) {
            return Err(FeedbackError::TitleTooLong);
        }
        edited(self.store.edit_text(
            report_key,
            review_revision,
            &title,
            &words,
            &person,
            self.clock.now().0,
        )?)
    }

    /// Leave every log line out of the issue.
    pub fn remove_all_logs(
        &self,
        report_key: &str,
        review_revision: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        edited(self.store.remove_all_logs(
            report_key,
            review_revision,
            &person,
            self.clock.now().0,
        )?)
    }

    /// Put a removed attachment back.
    pub fn undo_removal(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        admin_person(admin)?;
        edited(
            self.store
                .undo_removal(report_key, review_revision, position)?,
        )
    }

    /// Put back every log line that was removed.
    pub fn undo_remove_all_logs(
        &self,
        report_key: &str,
        review_revision: i64,
        admin: &Actor,
    ) -> Result<(), FeedbackError> {
        admin_person(admin)?;
        edited(
            self.store
                .undo_remove_all_logs(report_key, review_revision)?,
        )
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

    /// The preview with what the admin needs to trim it and send it, from one read of
    /// the report. Admins only.
    pub fn review(&self, report_key: &str, admin: &Actor) -> Result<ReportReview, FeedbackError> {
        let person = admin_person(admin)?;
        // Held over the read, so no send starts or ends between the two.
        let (report, is_send_uncertain) = {
            let sending = self.sending.lock().unwrap();
            let report = self
                .store
                .report(report_key)?
                .ok_or(FeedbackError::NotFound)?;
            let uncertain = report.status == ReportStatus::Sending && !sending.contains(report_key);
            (report, uncertain)
        };
        let repository = self.repository()?;
        Ok(ReportReview {
            preview: build_preview(&report, &repository),
            new_issue_link: new_issue_link(&report, &repository),
            issue_url: self.store.issue_url(report_key)?,
            pictures_problem: self.store.pictures_problem(report_key)?,
            has_github_token: self.vault.get(&github_token_secret_name(&person)).is_some(),
            is_send_uncertain,
            log_undo: self.store.last_log_removal(report_key)?,
            report,
        })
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
    ) -> Result<SentReport, FeedbackError> {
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
        // Noted as running before it is taken, so it never reads as uncertain.
        if !self.sending.lock().unwrap().insert(report_key.to_owned()) {
            return Err(FeedbackError::AlreadySent);
        }
        let _in_flight = InFlight {
            sending: &self.sending,
            report_key,
        };
        // One statement takes the report: a second send finds it no longer waiting.
        if !self.store.claim_for_sending(report_key, review_revision)? {
            return Err(FeedbackError::AlreadySent);
        }
        let result = self
            .send_claimed(&report, &repository, &person, &token)
            .await;
        // Only when nothing was made is the report free to be sent again.
        if matches!(result, Err(FeedbackError::Tracker(_))) {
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
    ) -> Result<SentReport, FeedbackError> {
        let preview = build_preview(report, repository);
        let has_pictures = report.pictures.iter().any(|picture| !picture.removed);
        let body = if has_pictures {
            with_pictures(&preview.body, PICTURES_COMING)
        } else {
            preview.body.clone()
        };
        let issue = self
            .tracker
            .create_issue(&preview.repository, token, &preview.title, &body)
            .await
            .map_err(|error| match error {
                CreateIssueError::NotCreated(error) => FeedbackError::Tracker(error),
                CreateIssueError::Unknown(error) => FeedbackError::SendUncertain(error),
            })?;
        self.store
            .mark_sent(
                &report.report_key,
                person,
                self.clock.now().0,
                &preview.repository,
                &issue,
                has_pictures,
            )
            .map_err(FeedbackError::SendUncertain)?;
        self.notifier.reports_changed();
        let pictures_problem = if has_pictures {
            self.add_pictures(report, repository, token, issue.number)
                .await
        } else {
            None
        };
        Ok(SentReport {
            issue,
            pictures_problem,
        })
    }

    /// Try again to put the pictures of a sent report into its issue. Refused when
    /// they are in it, or when that runs now.
    pub async fn add_pictures_again(
        &self,
        report_key: &str,
        admin: &Actor,
    ) -> Result<SentReport, FeedbackError> {
        let person = admin_person(admin)?;
        let token = self
            .vault
            .get(&github_token_secret_name(&person))
            .ok_or(FeedbackError::NoGitHubToken)?;
        // Noted before the state is read, so only one of two tries goes on.
        if !self.sending.lock().unwrap().insert(report_key.to_owned()) {
            return Err(FeedbackError::AlreadySent);
        }
        let _in_flight = InFlight {
            sending: &self.sending,
            report_key,
        };
        let report = self
            .store
            .report(report_key)?
            .ok_or(FeedbackError::NotFound)?;
        let sent = self.store.sent_issue(report_key)?;
        let has_failed = self.store.pictures_problem(report_key)?.is_some();
        let Some((repository, issue)) = sent.filter(|_| has_failed) else {
            return Err(FeedbackError::AlreadySent);
        };
        self.store
            .set_picture_upload(report_key, &PictureUpload::Running, self.clock.now().0)?;
        let pictures_problem = self
            .add_pictures(&report, &repository, &token, issue.number)
            .await;
        Ok(SentReport {
            issue,
            pictures_problem,
        })
    }

    /// Put the pictures that were not removed into the issue, and keep how that
    /// went. Gives why they are not in it. The issue stays then, and says so.
    async fn add_pictures(
        &self,
        report: &StoredReport,
        repository: &str,
        token: &str,
        issue_number: u64,
    ) -> Option<String> {
        let adding = async {
            // Asked every time, just before they go: it can have become public.
            if !self.tracker.is_private(repository, token).await? {
                return Err(PortError::refused(format!(
                    "{repository} is not private, and pictures go only to a private repository"
                )));
            }
            let jpegs = report
                .pictures
                .iter()
                .filter(|picture| !picture.removed)
                .map(|picture| self.picture_folder.read(&picture.file_name))
                .collect::<Result<Vec<_>, _>>()?;
            let addresses = self
                .tracker
                .store_pictures(repository, token, issue_number, &jpegs)
                .await?;
            let shown: Vec<String> = addresses
                .iter()
                .enumerate()
                .map(|(position, address)| format!("![Picture {}]({address})", position + 1))
                .collect();
            // Somebody may have changed the issue since it was made.
            let text = self
                .tracker
                .issue_text(repository, token, issue_number)
                .await?;
            // An earlier try whose end was not heard may have put them there.
            if shown.iter().all(|picture| text.contains(picture)) {
                return Ok(());
            }
            let shown = shown.join("\n\n");
            let text =
                in_place_of_the_line(&text, &shown).unwrap_or_else(|| with_pictures(&text, &shown));
            self.tracker
                .edit_issue(repository, token, issue_number, &text)
                .await
        };
        let added = tokio::time::timeout(PICTURES_WAIT, adding)
            .await
            .unwrap_or_else(|_| Err(PortError::unavailable("GitHub took too long")));
        let problem = added.err().map(|error| error.message);
        if let Some(problem) = &problem {
            tracing::warn!("the pictures of an issue were not added: {problem}");
            let telling = async {
                let text = self
                    .tracker
                    .issue_text(repository, token, issue_number)
                    .await?;
                match in_place_of_the_line(&text, PICTURES_FAILED) {
                    Some(told) if told != text => {
                        self.tracker
                            .edit_issue(repository, token, issue_number, &told)
                            .await
                    }
                    _ => Ok(()),
                }
            };
            let _ = tokio::time::timeout(PICTURES_FAILED_WAIT, telling).await;
        }
        let upload = match &problem {
            Some(problem) => PictureUpload::Failed(problem.clone()),
            None => PictureUpload::Added,
        };
        // When this is not kept it reads as stopped after a restart, and a new try
        // finds the pictures in the issue.
        if let Err(error) =
            self.store
                .set_picture_upload(&report.report_key, &upload, self.clock.now().0)
        {
            tracing::warn!("how the pictures of an issue went was not kept: {error}");
        }
        self.notifier.reports_changed();
        problem
    }

    /// Take a report off the ones that wait: the admin filed it on GitHub by
    /// hand. Also for a report whose send ended without an answer, but not
    /// while a send runs.
    pub fn mark_reported(&self, report_key: &str, admin: &Actor) -> Result<(), FeedbackError> {
        let person = admin_person(admin)?;
        self.take_off(report_key, |now| {
            self.store.mark_reported(report_key, &person, now)
        })
    }

    /// Take a sent report off whose pictures could not be put into the issue: the
    /// issue stays without them. Not while they are on their way again.
    pub fn leave_pictures_out(&self, report_key: &str, admin: &Actor) -> Result<(), FeedbackError> {
        admin_person(admin)?;
        self.take_off(report_key, |now| {
            self.store.leave_pictures_out(report_key, now)
        })
    }

    /// Take a report off the list with `change`, which says whether there was
    /// something to change at this time.
    fn take_off(
        &self,
        report_key: &str,
        change: impl FnOnce(i64) -> Result<bool, PortError>,
    ) -> Result<(), FeedbackError> {
        // Held over the change, so no send starts meanwhile.
        let sending = self.sending.lock().unwrap();
        if sending.contains(report_key) {
            return Err(FeedbackError::AlreadySent);
        }
        if change(self.clock.now().0)? {
            self.notifier.reports_changed();
            return Ok(());
        }
        Err(match self.store.report(report_key)? {
            Some(_) => FeedbackError::AlreadySent,
            None => FeedbackError::NotFound,
        })
    }

    /// Whether the admin has a GitHub token, and what GitHub says of it.
    pub async fn github_token_state(&self, admin: &Actor) -> Result<TokenState, FeedbackError> {
        let person = admin_person(admin)?;
        let check = match self.vault.get(&github_token_secret_name(&person)) {
            Some(token) => {
                let repository = self.repository()?;
                Some(self.tracker.check_token(&repository, &token).await)
            }
            None => None,
        };
        self.token_state(check)
    }

    /// Store the GitHub token of an admin, in place of an earlier one. A token
    /// that GitHub does not take, or that may not create issues, is refused and
    /// the earlier one stays. When GitHub cannot be asked it is stored.
    pub async fn set_github_token(
        &self,
        admin: &Actor,
        token: &str,
    ) -> Result<TokenState, FeedbackError> {
        let person = admin_person(admin)?;
        let token = token.trim();
        if token.is_empty() || !token.chars().all(|character| character.is_ascii_graphic()) {
            return Err(FeedbackError::TokenNotAccepted);
        }
        let repository = self.repository()?;
        let check = self.tracker.check_token(&repository, token).await;
        match check {
            TokenCheck::NotAccepted => return Err(FeedbackError::TokenNotAccepted),
            TokenCheck::LacksRight { .. } => return Err(FeedbackError::TokenLacksRight),
            TokenCheck::Works { .. }
            | TokenCheck::RightsUnknown { .. }
            | TokenCheck::NotChecked => {}
        }
        {
            let _held = self.changing_tokens.lock().unwrap();
            // GitHub took its time: the role may be gone by now.
            let no_admin_now = self
                .identity
                .person_by_id(&PersonId(person.clone()))?
                .is_some_and(|now| now.removed || now.role != PersonRole::Admin);
            if no_admin_now {
                return Err(FeedbackError::NotAnAdmin);
            }
            self.vault
                .set(&github_token_secret_name(&person), token)
                .map_err(vault_failed)?;
        }
        self.token_state(Some(check))
    }

    /// Delete the GitHub token of someone who is no longer an admin: they cannot
    /// remove it any more, and it opens their own account.
    pub fn forget_github_token(&self, person: &PersonId) -> Result<(), FeedbackError> {
        let _held = self.changing_tokens.lock().unwrap();
        self.vault
            .remove(&github_token_secret_name(&person.0))
            .map(|_| ())
            .map_err(vault_failed)
    }

    /// Remove the admin's own GitHub token. Fine when there is none.
    pub fn remove_github_token(&self, admin: &Actor) -> Result<TokenState, FeedbackError> {
        let person = admin_person(admin)?;
        self.vault
            .remove(&github_token_secret_name(&person))
            .map_err(vault_failed)?;
        self.token_state(None)
    }

    fn token_state(&self, check: Option<TokenCheck>) -> Result<TokenState, FeedbackError> {
        Ok(TokenState {
            check,
            repository: self.repository()?,
        })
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
            .value(&SettingOwner::Household, FEEDBACK_REPOSITORY)?;
        Ok(value
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_else(|| DEFAULT_FEEDBACK_REPOSITORY.to_string()))
    }
}

fn vault_failed(error: VaultError) -> FeedbackError {
    FeedbackError::Store(PortError::other(error.to_string()))
}

/// The error of a change that was not made.
fn edited(edit: ReportEdit) -> Result<(), FeedbackError> {
    match edit {
        ReportEdit::Done => Ok(()),
        ReportEdit::NotFound => Err(FeedbackError::NotFound),
        ReportEdit::NotWaiting => Err(FeedbackError::AlreadySent),
        ReportEdit::ReportChanged => Err(FeedbackError::ReportChanged),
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
        let details = self.attachments.device_details(actor).await;
        self.keep_and_announce(new_id(), actor, &report, details, &[])
    }
}

impl FeedbackService {
    /// File a report a device sent: its words and facts, its own log lines and the
    /// server's. Anyone with a session may file one. The same device sending the
    /// same `device_report_key` again gets the key of the report already kept.
    pub fn file_from_app(
        &self,
        actor: &Actor,
        report: AppReport,
    ) -> Result<ReportKey, FeedbackError> {
        let words = cut_chars(report.words.trim(), WORDS_CHARS_MAX);
        if words.trim().is_empty() {
            return Err(FeedbackError::NoWords);
        }
        let key_chars = report.device_report_key.chars().count();
        if key_chars == 0 || key_chars > DEVICE_REPORT_KEY_CHARS_MAX {
            return Err(FeedbackError::BadDeviceReportKey);
        }
        let report_key = app_report_key(&actor.device.0, &report.device_report_key);
        let title = title_from_words(&words);
        let details = DeviceDetails {
            app_version: Some(report.app_version),
            platform: Some(report.platform),
            device_type: Some(report.device_type),
            app_log_lines: report.app_log_lines,
        };
        let pictures = report.pictures;
        let report = FiledReport {
            kind: report.kind,
            title,
            words,
        };
        self.keep_and_announce(report_key, actor, &report, details, &pictures)
            .map_err(FeedbackError::Store)
    }

    /// Store a report with what is known of its device and with the server's
    /// version and log lines, and tell the admins. Each log line is marked `[app]`
    /// or `[server]`. A report already kept under `report_key` is left as it is,
    /// and the admins are not told again.
    fn keep_and_announce(
        &self,
        report_key: String,
        actor: &Actor,
        report: &FiledReport,
        details: DeviceDetails,
        pictures: &[CleanPicture],
    ) -> Result<ReportKey, PortError> {
        let FiledReport { kind, title, words } = report;
        let kind = *kind;
        let name = self.display_name(actor);
        let facts = [
            ("App version", details.app_version),
            ("Platform", details.platform),
            (DEVICE_TYPE_FACT_LABEL, details.device_type),
            ("Server version", Some(crate::update::running_version())),
        ];
        let mut attachments: Vec<AttachmentContent> = facts
            .into_iter()
            .filter_map(|(label, value)| {
                Some(AttachmentContent::Fact {
                    label: label.to_string(),
                    value: cut_chars(&value?, FACT_CHARS_MAX),
                })
            })
            .collect();
        let marked = |source: &str, line: &str| {
            AttachmentContent::LogLine(format!(
                "[{source}] {}",
                // Before the cut, which could hide what a key looks like.
                cut_chars(&without_secrets(line), LOG_LINE_CHARS_MAX)
            ))
        };
        let skipped = details
            .app_log_lines
            .len()
            .saturating_sub(APP_LOG_LINES_KEPT);
        let app_lines = details.app_log_lines.iter().skip(skipped);
        attachments.extend(app_lines.map(|line| marked("app", line)));
        let server_lines = self.attachments.server_log_lines();
        attachments.extend(server_lines.iter().map(|line| marked("server", line)));
        let new_report = NewReport {
            report_key: &report_key,
            kind,
            title,
            words,
            filed_by_person_key: actor.person.as_ref().map(|person| person.0.as_str()),
            filed_by_name: &name,
            filed_from_device_key: &actor.device.0,
            filed_at: self.clock.now().0,
        };
        let heading = match kind {
            ReportKind::BugReport => format!("Bug report from {name}"),
            ReportKind::Suggestion => format!("Suggestion from {name}"),
        };
        // The files come first: a row never names one that is not there.
        let mut written = WrittenPictures {
            folder: &self.picture_folder,
            pictures: Vec::new(),
            kept: false,
        };
        for picture in pictures {
            written.pictures.push(NewPicture {
                file_name: self.picture_folder.write(&picture.jpeg)?,
                width: picture.width,
                height: picture.height,
            });
        }
        let mut is_new = false;
        self.notifier
            .report_filed(&heading, title, &report_key, &mut |transaction| {
                is_new = SqliteFeedbackStore::insert_report(
                    transaction,
                    &new_report,
                    &attachments,
                    &written.pictures,
                )?;
                Ok(is_new)
            })?;
        written.kept = is_new;
        self.notifier.reports_changed();
        Ok(ReportKey(report_key))
    }
}

/// The picture files of a report that is being stored. Dropped before the report
/// is kept, or when it was there already, they are deleted again.
struct WrittenPictures<'a> {
    folder: &'a PictureFolder,
    pictures: Vec<NewPicture>,
    kept: bool,
}

impl Drop for WrittenPictures<'_> {
    fn drop(&mut self) {
        if !self.kept {
            for picture in &self.pictures {
                self.folder.delete(&picture.file_name);
            }
        }
    }
}

/// The key of a report from an app: the SHA-256, as hex, of the filing device's
/// key and the app's key for the report. A resend gets the same one.
fn app_report_key(device_key: &str, device_report_key: &str) -> String {
    // The zero byte keeps the two parts apart.
    Sha256::digest(format!("{device_key}\0{device_report_key}"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The first non-empty line of the words, cut to [`TITLE_CHARS_MAX`] characters.
fn title_from_words(words: &str) -> String {
    let line = words
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.chars().count() <= TITLE_CHARS_MAX {
        return line.to_string();
    }
    let kept: String = line.chars().take(TITLE_CHARS_MAX - 1).collect();
    format!("{kept}…")
}

/// The first `max` characters of `text`; never splits a character.
pub(super) fn cut_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((cut, _)) => text[..cut].to_string(),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod cutting_tests {
    use super::{TITLE_CHARS_MAX, cut_chars, title_from_words};

    #[test]
    fn cuts_count_characters_and_keep_short_text() {
        assert_eq!(cut_chars("héllo wörld", 5), "héllo");
        assert_eq!(cut_chars("short", 5), "short");
        let title = title_from_words(&"é".repeat(200));
        assert_eq!(title.chars().count(), TITLE_CHARS_MAX);
        assert!(title.ends_with('…'));
    }
}
