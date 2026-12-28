//! The feedback messages of the admin panel. Admins only; the rules live in
//! the feedback service.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_modules::feedback::ReportKind;
use heem_protocol::admin::{
    AddReportPictures, AdminRefusedReason, EditReportText, FeedbackStatus,
    FindReportOfNotification, GithubTokenCheck, GithubTokenState, LeaveReportPicturesOut,
    ListReports, ListedReport, MarkReportReported, PreviewReport, ReadGithubToken,
    ReadReportPicture, RemoveGithubToken, RemoveReportAttachment, RemoveReportLogs,
    ReportAttachment, ReportAttachmentKind, ReportEdited, ReportLogUndo, ReportOfNotification,
    ReportPicture, ReportPictureRead, ReportPreviewed, ReportSent, ReportsListed,
    RestoreReportAttachment, RestoreReportLogs, SendReport, SetGithubToken,
    SetReportPictureRemoved,
};
use heem_protocol::feedback::FeedbackKind;
use heem_protocol::ids::Timestamp;
use heem_protocol::{Envelope, MessageId};

use super::Admin;
use super::permit::admin_only;
use crate::feedback::{
    AttachmentContent, DEVICE_TYPE_FACT_LABEL, FeedbackError, LogRemoval, ReportReview,
    ReportStatus, SentReport, StoredAttachment, TokenCheck, TokenState, one_line_title,
};

fn kind_of(kind: ReportKind) -> FeedbackKind {
    match kind {
        ReportKind::BugReport => FeedbackKind::BugReport,
        ReportKind::Suggestion => FeedbackKind::Suggestion,
    }
}

fn status_of(status: ReportStatus) -> FeedbackStatus {
    match status {
        ReportStatus::WaitingForReview => FeedbackStatus::WaitingForReview,
        ReportStatus::Sending => FeedbackStatus::Sending,
        ReportStatus::Sent => FeedbackStatus::Sent,
    }
}

fn attachment_of(stored: StoredAttachment) -> ReportAttachment {
    let (attachment_kind, label, attachment_text) = match stored.content {
        AttachmentContent::Fact { label, value } => {
            (ReportAttachmentKind::Fact, Some(label), value)
        }
        AttachmentContent::LogLine(line) => (ReportAttachmentKind::LogLine, None, line),
    };
    ReportAttachment {
        position: stored.position,
        attachment_kind,
        label,
        attachment_text,
        is_removed: stored.removed,
    }
}

fn token_state_of(state: TokenState) -> GithubTokenState {
    let (token_check, github_login) = match state.check {
        None => (GithubTokenCheck::NotSet, None),
        Some(TokenCheck::Works { login }) => (GithubTokenCheck::Works, Some(login)),
        Some(TokenCheck::RightsUnknown { login }) => (GithubTokenCheck::RightsUnknown, Some(login)),
        Some(TokenCheck::LacksRight { login }) => (GithubTokenCheck::LacksRight, Some(login)),
        Some(TokenCheck::NotAccepted) => (GithubTokenCheck::NotAccepted, None),
        Some(TokenCheck::NotChecked) => (GithubTokenCheck::NotChecked, None),
    };
    GithubTokenState {
        token_check,
        github_login,
        repository: state.repository,
    }
}

fn previewed(review: ReportReview) -> ReportPreviewed {
    let ReportReview {
        preview,
        report,
        issue_url,
        pictures_problem,
        has_github_token,
        new_issue_link,
        is_send_uncertain,
        log_undo,
    } = review;
    let report_attachments: Vec<_> = report.attachments.into_iter().map(attachment_of).collect();
    let device_type = report_attachments
        .iter()
        .find(|attachment| {
            !attachment.is_removed && attachment.label.as_deref() == Some(DEVICE_TYPE_FACT_LABEL)
        })
        .map(|attachment| attachment.attachment_text.clone());
    ReportPreviewed {
        repository: preview.repository,
        title: preview.title,
        // A field of one line would drop the line breaks without a word.
        written_title: one_line_title(&report.title),
        body: preview.body,
        review_revision: preview.review_revision,
        report_kind: kind_of(report.kind),
        filed_by_name: report.filed_by_name,
        filed_at: Timestamp(report.filed_at),
        device_type,
        words: report.words,
        report_attachments,
        report_pictures: report
            .pictures
            .into_iter()
            .map(|picture| ReportPicture {
                picture_position: picture.position,
                width: picture.width,
                height: picture.height,
                is_removed: picture.removed,
            })
            .collect(),
        report_status: status_of(report.status),
        issue_url,
        pictures_problem,
        has_github_token,
        new_issue_link,
        is_send_uncertain,
        log_undo: log_undo.map(|step| match step {
            LogRemoval::AllLogs => ReportLogUndo::AllLogs,
            LogRemoval::OneLine(position) => ReportLogUndo::OneLine { position },
        }),
    }
}

impl Admin {
    pub(super) async fn handle_feedback(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may use feedback");
            return Ok(true);
        }
        let re = envelope.id;
        let service = &self.feedback;
        match envelope.kind.as_str() {
            "feedback.list" => {
                if self.decode::<ListReports>(envelope).is_some() {
                    match service.reports(actor) {
                        Ok(reports) => {
                            let reports = reports
                                .into_iter()
                                .map(|report| ListedReport {
                                    report_key: report.report_key,
                                    kind: kind_of(report.kind),
                                    title: report.title,
                                    filed_by_name: report.filed_by_name,
                                    filed_at: Timestamp(report.filed_at),
                                    status: status_of(report.status),
                                    is_missing_pictures: report.is_missing_pictures,
                                })
                                .collect();
                            self.reply(actor, re, &ReportsListed { reports });
                        }
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.find_report" => {
                if let Some(message) = self.decode::<FindReportOfNotification>(envelope) {
                    let report_key = match self.notifications.get() {
                        Some(notifications) => {
                            notifications.feedback_report_of(&message.notification_id)?
                        }
                        None => None,
                    };
                    self.reply(actor, re, &ReportOfNotification { report_key });
                }
            }
            "feedback.preview" => {
                if let Some(message) = self.decode::<PreviewReport>(envelope) {
                    match service.review(&message.report_key, actor) {
                        Ok(review) => self.reply(actor, re, &previewed(review)),
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.send" => {
                if let Some(message) = self.decode::<SendReport>(envelope) {
                    let sent = service
                        .send(
                            &message.report_key,
                            message.review_revision,
                            &message.previewed_repository,
                            actor,
                        )
                        .await;
                    self.sent(actor, re, sent);
                }
            }
            "feedback.add_pictures" => {
                if let Some(message) = self.decode::<AddReportPictures>(envelope) {
                    let sent = service.add_pictures_again(&message.report_key, actor).await;
                    self.sent(actor, re, sent);
                }
            }
            "feedback.set_token" => {
                if let Some(message) = self.decode::<SetGithubToken>(envelope) {
                    let set = service.set_github_token(actor, &message.github_token).await;
                    self.token_answered(actor, re, set);
                }
            }
            "feedback.read_token" => {
                if self.decode::<ReadGithubToken>(envelope).is_some() {
                    let read = service.github_token_state(actor).await;
                    self.token_answered(actor, re, read);
                }
            }
            "feedback.remove_token" => {
                if self.decode::<RemoveGithubToken>(envelope).is_some() {
                    self.token_answered(actor, re, service.remove_github_token(actor));
                }
            }
            "feedback.mark_reported" => {
                if let Some(message) = self.decode::<MarkReportReported>(envelope) {
                    self.edited(actor, re, service.mark_reported(&message.report_key, actor));
                }
            }
            "feedback.leave_pictures_out" => {
                if let Some(message) = self.decode::<LeaveReportPicturesOut>(envelope) {
                    let done = service.leave_pictures_out(&message.report_key, actor);
                    self.edited(actor, re, done);
                }
            }
            "feedback.read_picture" => {
                if let Some(message) = self.decode::<ReadReportPicture>(envelope) {
                    let ReadReportPicture {
                        report_key,
                        picture_position,
                    } = message;
                    match service.picture(&report_key, picture_position, actor) {
                        Ok(jpeg) => {
                            let picture_base64 = STANDARD.encode(jpeg);
                            self.reply(actor, re, &ReportPictureRead { picture_base64 });
                        }
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.set_picture_removed" => {
                if let Some(message) = self.decode::<SetReportPictureRemoved>(envelope) {
                    let done = service.set_picture_removed(
                        &message.report_key,
                        message.review_revision,
                        message.picture_position,
                        message.is_removed,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.edit_text" => {
                if let Some(message) = self.decode::<EditReportText>(envelope) {
                    let done = service.edit_text(
                        &message.report_key,
                        message.review_revision,
                        &message.title,
                        &message.words,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.remove_attachment" => {
                if let Some(message) = self.decode::<RemoveReportAttachment>(envelope) {
                    let done = service.remove_attachment(
                        &message.report_key,
                        message.review_revision,
                        message.position,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.restore_attachment" => {
                if let Some(message) = self.decode::<RestoreReportAttachment>(envelope) {
                    let done = service.undo_removal(
                        &message.report_key,
                        message.review_revision,
                        message.position,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.remove_logs" => {
                if let Some(message) = self.decode::<RemoveReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.remove_all_logs(
                            &message.report_key,
                            message.review_revision,
                            actor,
                        ),
                    );
                }
            }
            "feedback.restore_logs" => {
                if let Some(message) = self.decode::<RestoreReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.undo_remove_all_logs(
                            &message.report_key,
                            message.review_revision,
                            actor,
                        ),
                    );
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn sent(&self, actor: &Actor, re: MessageId, sent: Result<SentReport, FeedbackError>) {
        match sent {
            Ok(sent) => self.reply(
                actor,
                re,
                &ReportSent {
                    issue_url: sent.issue.url,
                    pictures_problem: sent.pictures_problem,
                },
            ),
            Err(error) => self.feedback_failed(actor, re, error),
        }
    }

    fn token_answered(
        &self,
        actor: &Actor,
        re: MessageId,
        state: Result<TokenState, FeedbackError>,
    ) {
        match state {
            Ok(state) => self.reply(actor, re, &token_state_of(state)),
            Err(error) => self.feedback_failed(actor, re, error),
        }
    }

    fn edited(&self, actor: &Actor, re: MessageId, done: Result<(), FeedbackError>) {
        match done {
            Ok(()) => self.reply(actor, re, &ReportEdited {}),
            Err(error) => self.feedback_failed(actor, re, error),
        }
    }

    fn feedback_failed(&self, actor: &Actor, re: MessageId, error: FeedbackError) {
        let (reason, detail) = match &error {
            FeedbackError::NotAnAdmin => {
                return self.deny(actor, re, "only an admin may use feedback");
            }
            FeedbackError::NotFound => (AdminRefusedReason::NotFound, None),
            FeedbackError::AlreadySent => (AdminRefusedReason::AlreadySent, None),
            FeedbackError::ReportChanged => (AdminRefusedReason::ReportChanged, None),
            FeedbackError::NoGitHubToken => (AdminRefusedReason::NoGitHubToken, None),
            FeedbackError::TokenNotAccepted => (AdminRefusedReason::TokenNotAccepted, None),
            FeedbackError::TokenLacksRight => (AdminRefusedReason::TokenLacksRight, None),
            FeedbackError::NoWords
            | FeedbackError::TitleTooLong
            | FeedbackError::BadDeviceReportKey
            | FeedbackError::Tracker(_)
            | FeedbackError::SendUncertain(_)
            | FeedbackError::Store(_) => {
                (AdminRefusedReason::ServiceFailed, Some(error.to_string()))
            }
        };
        self.refuse(actor, re, reason, detail);
    }
}

#[cfg(test)]
mod tests {
    use heem_modules::feedback::ReportKind;
    use heem_protocol::admin::{
        ListReports, PreviewReport, ReadGithubToken, RemoveGithubToken, RemoveReportAttachment,
        ReportPreviewed, SetGithubToken,
    };
    use heem_protocol::ids::PersonId;

    use super::super::testing::Harness;
    use crate::feedback::AppReport;

    #[tokio::test]
    async fn a_preview_lists_every_attachment_and_marks_the_removed_ones() {
        let harness = Harness::new();
        let report_key = harness
            .admin
            .feedback
            .file_from_app(
                &harness.as_member,
                AppReport {
                    device_report_key: "timer-report".to_string(),
                    kind: ReportKind::BugReport,
                    words: "The timer is silent.".to_string(),
                    app_version: "1.0".to_string(),
                    platform: "linux".to_string(),
                    device_type: "Desktop".to_string(),
                    app_log_lines: vec!["timer 1 ringing".to_string()],
                    pictures: Vec::new(),
                },
            )
            .unwrap()
            .0;
        let ask = || PreviewReport {
            report_key: report_key.clone(),
        };

        harness.send(&harness.as_member, ask()).await;
        assert_eq!(harness.next().kind, "permission.denied");

        let remove = RemoveReportAttachment {
            report_key: report_key.clone(),
            review_revision: 0,
            position: 2,
        };
        harness.send(&harness.as_admin, remove).await;
        assert_eq!(harness.next().kind, "feedback.edited");
        harness.send(&harness.as_admin, ask()).await;
        let preview: ReportPreviewed = harness.next().decode().unwrap().unwrap();
        assert_eq!(preview.words, "The timer is silent.");
        assert_eq!(preview.device_type, None);
        assert!(!preview.has_github_token);
        let removed: Vec<_> = preview
            .report_attachments
            .iter()
            .filter(|attachment| attachment.is_removed)
            .map(|attachment| attachment.attachment_text.as_str())
            .collect();
        assert_eq!(removed, ["Desktop"]);
        assert!(!preview.body.contains("Desktop"));
        // Three facts of the device, the server's version and one log line.
        assert_eq!(preview.report_attachments.len(), 5);
    }

    #[tokio::test]
    async fn a_token_is_its_owners_own_and_never_sent_back() {
        let harness = Harness::new();
        let mut other_admin = harness.as_admin.clone();
        other_admin.person = Some(PersonId("cas".into()));
        let set = || SetGithubToken {
            github_token: " ghp_secret ".into(),
        };
        harness.send(&harness.as_member, set()).await;
        assert_eq!(harness.next().kind, "permission.denied");

        let mut replies = Vec::new();
        let mut check = |expected: &str| {
            let reply = harness.next();
            assert_eq!(reply.kind, "feedback.token_state");
            assert_eq!(reply.body["token_check"], expected);
            replies.push(reply.to_json().unwrap());
        };
        // The GitHub of the harness cannot be reached: the token is stored unchecked.
        harness.send(&harness.as_admin, set()).await;
        check("not_checked");
        let stored = || harness.admin.vault.get("github_token_ann");
        assert_eq!(stored().as_deref(), Some("ghp_secret"));

        // Another admin has none, and removes only their own.
        harness.send(&other_admin, ReadGithubToken {}).await;
        check("not_set");
        harness.send(&other_admin, RemoveGithubToken {}).await;
        check("not_set");
        assert!(stored().is_some());

        harness.send(&harness.as_admin, ReadGithubToken {}).await;
        check("not_checked");
        harness.send(&harness.as_admin, RemoveGithubToken {}).await;
        check("not_set");
        assert!(stored().is_none());
        assert!(replies.iter().all(|reply| !reply.contains("ghp_secret")));
    }

    #[tokio::test]
    async fn only_an_admin_lists_reports() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListReports {}).await;
        assert_eq!(harness.next().kind, "permission.denied");
        harness.send(&harness.as_admin, ListReports {}).await;
        assert_eq!(harness.next().kind, "feedback.reports");
    }
}
