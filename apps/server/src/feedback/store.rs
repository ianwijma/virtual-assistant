//! The reports and their attachments, kept in `feedback_reports` and `feedback_attachments`.

use std::collections::HashSet;

use heem_core::ports::PortError;
use heem_modules::feedback::ReportKind;
use rusqlite::{OptionalExtension, Row, Transaction, params};

use crate::db::Database;

/// Where a report is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportStatus {
    /// Filed, and not yet sent on by an admin.
    WaitingForReview,
    /// The issue is being created now.
    Sending,
    /// Sent to GitHub, exactly once.
    Sent,
}

impl ReportStatus {
    fn from_column(text: &str) -> Self {
        match text {
            "sent" => Self::Sent,
            "sending" => Self::Sending,
            _ => Self::WaitingForReview,
        }
    }
}

fn kind_column(kind: ReportKind) -> &'static str {
    match kind {
        ReportKind::BugReport => "bug_report",
        ReportKind::Suggestion => "suggestion",
    }
}

fn kind_from_column(text: &str) -> ReportKind {
    if text == "suggestion" {
        ReportKind::Suggestion
    } else {
        ReportKind::BugReport
    }
}

/// What the server attached to a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentContent {
    /// A fact such as the app version.
    Fact {
        /// The name of the fact.
        label: String,
        /// Its value.
        value: String,
    },
    /// One line of the recent logs.
    LogLine(String),
}

/// One attachment of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredAttachment {
    /// The place in the report, from 0.
    pub position: i64,
    /// What it holds.
    pub content: AttachmentContent,
    /// Whether an admin removed it. It is then left out of the issue.
    pub removed: bool,
}

/// A report as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredReport {
    /// The key.
    pub report_key: String,
    /// What kind of report it is.
    pub kind: ReportKind,
    /// The title, as an admin edited it when one did.
    pub title: String,
    /// The person's own words, or an admin's edit of them.
    pub words: String,
    /// The person, none for a guest.
    pub filed_by_person_key: Option<String>,
    /// The name shown in the issue.
    pub filed_by_name: String,
    /// The device it was filed from.
    pub filed_from_device_key: String,
    /// When it was filed, in milliseconds since 1970.
    pub filed_at: i64,
    /// Where it is in its life.
    pub status: ReportStatus,
    /// Goes up on every removal and undo.
    pub review_revision: i64,
    /// The attachments, in order.
    pub attachments: Vec<StoredAttachment>,
    /// The pictures, in order.
    pub pictures: Vec<StoredPicture>,
}

/// One picture of a report. Its file is in the data folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPicture {
    /// The place in the report, from 0.
    pub position: i64,
    /// The name of the JPEG file.
    pub file_name: String,
    /// In pixels.
    pub width: u32,
    /// In pixels.
    pub height: u32,
    /// Whether an admin removed it. It is then left out of the issue.
    pub removed: bool,
}

/// A picture to store, whose file is written already.
pub struct NewPicture {
    pub file_name: String,
    pub width: u32,
    pub height: u32,
}

/// A report in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportSummary {
    /// The key.
    pub report_key: String,
    /// What kind of report it is.
    pub kind: ReportKind,
    /// The title.
    pub title: String,
    /// The name shown in the issue.
    pub filed_by_name: String,
    /// When it was filed, in milliseconds since 1970.
    pub filed_at: i64,
    /// Where it is in its life.
    pub status: ReportStatus,
    /// It is sent, but its pictures could not be put into the issue.
    pub is_missing_pictures: bool,
}

/// How it went to put the pictures of a sent report into its issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureUpload {
    /// It runs now.
    Running,
    /// They are in the issue.
    Added,
    /// They are not, for this reason.
    Failed(String),
}

/// What came of a change to a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportEdit {
    /// The change is made.
    Done,
    /// There is no such report or attachment.
    NotFound,
    /// The report is being sent, or is sent.
    NotWaiting,
    /// The report is not at the revision that was looked at.
    ReportChanged,
}

/// The last step that took log lines out of a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogRemoval {
    /// "Remove all logs".
    AllLogs,
    /// One line, at this place.
    OneLine(i64),
}

/// The issue a report was sent as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentIssue {
    /// The issue number.
    pub number: u64,
    /// The address of the issue.
    pub url: String,
}

/// A report to store.
pub struct NewReport<'a> {
    pub report_key: &'a str,
    pub kind: ReportKind,
    pub title: &'a str,
    pub words: &'a str,
    pub filed_by_person_key: Option<&'a str>,
    pub filed_by_name: &'a str,
    pub filed_from_device_key: &'a str,
    pub filed_at: i64,
}

/// The reports, their attachments and the edits of their text.
pub struct SqliteFeedbackStore {
    db: Database,
}

impl SqliteFeedbackStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Store a report with its attachments, waiting for review, in the caller's
    /// transaction. A report whose key is already stored is left as it is. Says
    /// whether it was new.
    pub fn insert_report(
        transaction: &Transaction<'_>,
        report: &NewReport<'_>,
        attachments: &[AttachmentContent],
        pictures: &[NewPicture],
    ) -> rusqlite::Result<bool> {
        let added = transaction.execute(
            "INSERT INTO feedback_reports \
             (report_key, report_kind, title, words, filed_by_person_key, filed_by_name, \
              filed_from_device_key, filed_at, report_status) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'waiting_for_review') \
             ON CONFLICT (report_key) DO NOTHING",
            params![
                report.report_key,
                kind_column(report.kind),
                report.title,
                report.words,
                report.filed_by_person_key,
                report.filed_by_name,
                report.filed_from_device_key,
                report.filed_at,
            ],
        )?;
        if added == 0 {
            return Ok(false);
        }
        for (position, attachment) in attachments.iter().enumerate() {
            let (kind, label, text) = match attachment {
                AttachmentContent::Fact { label, value } => ("fact", Some(label), value),
                AttachmentContent::LogLine(line) => ("log_line", None, line),
            };
            transaction.execute(
                "INSERT INTO feedback_attachments \
                 (report_key, attachment_position, attachment_kind, fact_label, attachment_text) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![report.report_key, position as i64, kind, label, text],
            )?;
        }
        for (position, picture) in pictures.iter().enumerate() {
            transaction.execute(
                "INSERT INTO feedback_report_pictures \
                 (report_key, picture_position, picture_file_name, width_pixels, height_pixels) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    report.report_key,
                    position as i64,
                    picture.file_name,
                    picture.width,
                    picture.height
                ],
            )?;
        }
        Ok(true)
    }

    /// Every report, the newest first.
    pub fn summaries(&self) -> Result<Vec<ReportSummary>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT report_key, report_kind, coalesce(edit.edited_title, title), \
                 filed_by_name, filed_at, report_status, \
                 coalesce(upload.upload_state = 'failed', 0) FROM feedback_reports \
                 LEFT JOIN feedback_report_text_edits AS edit USING (report_key) \
                 LEFT JOIN feedback_picture_uploads AS upload USING (report_key) \
                 ORDER BY filed_at DESC, report_key",
            )?;
            statement
                .query_map([], |row| {
                    Ok(ReportSummary {
                        report_key: row.get(0)?,
                        kind: kind_from_column(&row.get::<_, String>(1)?),
                        title: row.get(2)?,
                        filed_by_name: row.get(3)?,
                        filed_at: row.get(4)?,
                        status: ReportStatus::from_column(&row.get::<_, String>(5)?),
                        is_missing_pictures: row.get(6)?,
                    })
                })?
                .collect()
        })
    }

    /// One report with its attachments.
    pub fn report(&self, report_key: &str) -> Result<Option<StoredReport>, PortError> {
        self.db.with(|connection| {
            let found = connection
                .query_row(
                    "SELECT report_key, report_kind, coalesce(edit.edited_title, title), \
                     coalesce(edit.edited_words, words), filed_by_person_key, \
                     filed_by_name, filed_from_device_key, filed_at, report_status, \
                     review_revision FROM feedback_reports \
                     LEFT JOIN feedback_report_text_edits AS edit USING (report_key) \
                     WHERE report_key = ?1",
                    params![report_key],
                    |row| {
                        Ok(StoredReport {
                            report_key: row.get(0)?,
                            kind: kind_from_column(&row.get::<_, String>(1)?),
                            title: row.get(2)?,
                            words: row.get(3)?,
                            filed_by_person_key: row.get(4)?,
                            filed_by_name: row.get(5)?,
                            filed_from_device_key: row.get(6)?,
                            filed_at: row.get(7)?,
                            status: ReportStatus::from_column(&row.get::<_, String>(8)?),
                            review_revision: row.get(9)?,
                            attachments: Vec::new(),
                            pictures: Vec::new(),
                        })
                    },
                )
                .optional()?;
            let Some(mut report) = found else {
                return Ok(None);
            };
            let mut statement = connection.prepare(
                "SELECT attachment_position, attachment_kind, fact_label, attachment_text, \
                 removed_at FROM feedback_attachments WHERE report_key = ?1 \
                 ORDER BY attachment_position",
            )?;
            report.attachments = statement
                .query_map(params![report_key], attachment_from_row)?
                .collect::<rusqlite::Result<_>>()?;
            let mut statement = connection.prepare(
                "SELECT picture_position, picture_file_name, width_pixels, height_pixels, \
                 removed_at IS NOT NULL FROM feedback_report_pictures WHERE report_key = ?1 \
                 ORDER BY picture_position",
            )?;
            report.pictures = statement
                .query_map(params![report_key], |row| {
                    Ok(StoredPicture {
                        position: row.get(0)?,
                        file_name: row.get(1)?,
                        width: row.get(2)?,
                        height: row.get(3)?,
                        removed: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Some(report))
        })
    }

    /// The address of the issue a report was sent as.
    pub fn issue_url(&self, report_key: &str) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT issue_url FROM feedback_reports WHERE report_key = ?1",
                    params![report_key],
                    |row| row.get::<_, Option<String>>(0),
                )
                .optional()
                .map(Option::flatten)
        })
    }

    /// The last step that removed log lines which are still removed.
    pub fn last_log_removal(&self, report_key: &str) -> Result<Option<LogRemoval>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT attachment_position, removed_with_all_logs FROM feedback_attachments \
                     WHERE report_key = ?1 AND attachment_kind = 'log_line' \
                     AND removed_at IS NOT NULL \
                     ORDER BY removed_at DESC, removed_with_all_logs DESC, \
                     attachment_position DESC LIMIT 1",
                    params![report_key],
                    |row| {
                        Ok(if row.get::<_, bool>(1)? {
                            LogRemoval::AllLogs
                        } else {
                            LogRemoval::OneLine(row.get(0)?)
                        })
                    },
                )
                .optional()
        })
    }

    /// Keep an admin's edit of the title and the words, in place of an earlier one.
    pub fn edit_text(
        &self,
        report_key: &str,
        review_revision: i64,
        title: &str,
        words: &str,
        edited_by_person_key: &str,
        edited_at: i64,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            transaction.execute(
                "INSERT INTO feedback_report_text_edits \
                 (report_key, edited_title, edited_words, edited_by_person_key, edited_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (report_key) DO UPDATE SET \
                 edited_title = excluded.edited_title, edited_words = excluded.edited_words, \
                 edited_by_person_key = excluded.edited_by_person_key, \
                 edited_at = excluded.edited_at",
                params![report_key, title, words, edited_by_person_key, edited_at],
            )?;
            Ok(true)
        })
    }

    /// Leave a picture out of the issue, by this admin at this time, or with
    /// `None` put it back.
    pub fn set_picture_removed(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
        removed: Option<(&str, i64)>,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            let changed = transaction.execute(
                "UPDATE feedback_report_pictures SET removed_by_person_key = ?3, removed_at = ?4 \
                 WHERE report_key = ?1 AND picture_position = ?2",
                params![
                    report_key,
                    position,
                    removed.map(|(person, _)| person),
                    removed.map(|(_, at)| at)
                ],
            )?;
            Ok(changed > 0)
        })
    }

    /// Mark one attachment removed.
    pub fn remove_attachment(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
        removed_by_person_key: &str,
        removed_at: i64,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            let changed = transaction.execute(
                "UPDATE feedback_attachments SET removed_by_person_key = ?3, removed_at = ?4, \
                 removed_with_all_logs = 0 \
                 WHERE report_key = ?1 AND attachment_position = ?2",
                params![report_key, position, removed_by_person_key, removed_at],
            )?;
            Ok(changed > 0)
        })
    }

    /// Mark every log line of a report removed.
    pub fn remove_all_logs(
        &self,
        report_key: &str,
        review_revision: i64,
        removed_by_person_key: &str,
        removed_at: i64,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            transaction.execute(
                "UPDATE feedback_attachments SET removed_by_person_key = ?2, removed_at = ?3, \
                 removed_with_all_logs = 1 \
                 WHERE report_key = ?1 AND attachment_kind = 'log_line' AND removed_at IS NULL",
                params![report_key, removed_by_person_key, removed_at],
            )?;
            Ok(true)
        })
    }

    /// Put a removed attachment back.
    pub fn undo_removal(
        &self,
        report_key: &str,
        review_revision: i64,
        position: i64,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            let changed = transaction.execute(
                "UPDATE feedback_attachments SET removed_by_person_key = NULL, removed_at = NULL, \
                 removed_with_all_logs = 0 \
                 WHERE report_key = ?1 AND attachment_position = ?2",
                params![report_key, position],
            )?;
            Ok(changed > 0)
        })
    }

    /// Put back the log lines "remove all logs" removed. A line removed on its own
    /// before stays removed.
    pub fn undo_remove_all_logs(
        &self,
        report_key: &str,
        review_revision: i64,
    ) -> Result<ReportEdit, PortError> {
        self.edit(report_key, review_revision, |transaction| {
            transaction.execute(
                "UPDATE feedback_attachments SET removed_by_person_key = NULL, removed_at = NULL, \
                 removed_with_all_logs = 0 \
                 WHERE report_key = ?1 AND removed_with_all_logs = 1",
                params![report_key],
            )?;
            Ok(true)
        })
    }

    /// Make one change to a report that waits for review and is still at the
    /// revision the admin looked at, checked in the change's own transaction.
    /// `change` answers whether there was something to change.
    fn edit(
        &self,
        report_key: &str,
        review_revision: i64,
        change: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> Result<ReportEdit, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let found = transaction
                .query_row(
                    "SELECT report_status, review_revision FROM feedback_reports \
                     WHERE report_key = ?1",
                    params![report_key],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()?;
            let Some((status, revision)) = found else {
                return Ok(ReportEdit::NotFound);
            };
            if ReportStatus::from_column(&status) != ReportStatus::WaitingForReview {
                return Ok(ReportEdit::NotWaiting);
            }
            if revision != review_revision {
                return Ok(ReportEdit::ReportChanged);
            }
            if !change(&transaction)? {
                return Ok(ReportEdit::NotFound);
            }
            bump_revision(&transaction, report_key)?;
            transaction.commit()?;
            Ok(ReportEdit::Done)
        })
    }

    /// Take the report for sending: only when it waits for review and its revision is
    /// the one the admin looked at. Returns whether it was taken.
    pub fn claim_for_sending(
        &self,
        report_key: &str,
        review_revision: i64,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_reports SET report_status = 'sending' \
                     WHERE report_key = ?1 AND report_status = 'waiting_for_review' \
                     AND review_revision = ?2",
                    params![report_key, review_revision],
                )
                .map(|changed| changed > 0)
        })
    }

    /// Give a report taken for sending back to review, after the issue was not created.
    pub fn release_claim(&self, report_key: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_reports SET report_status = 'waiting_for_review' \
                     WHERE report_key = ?1 AND report_status = 'sending'",
                    params![report_key],
                )
                .map(|_| ())
        })
    }

    /// Record that an admin filed a report by hand: it counts as sent, without
    /// an issue the server knows of. False when it was sent already.
    pub fn mark_reported(
        &self,
        report_key: &str,
        reported_by_person_key: &str,
        reported_at: i64,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_reports SET report_status = 'sent', sent_by_person_key = ?2, \
                     sent_at = ?3 WHERE report_key = ?1 AND report_status != 'sent'",
                    params![report_key, reported_by_person_key, reported_at],
                )
                .map(|changed| changed > 0)
        })
    }

    /// Record that a report was sent as an issue. With pictures, their upload is
    /// recorded as running in the same transaction.
    pub fn mark_sent(
        &self,
        report_key: &str,
        sent_by_person_key: &str,
        sent_at: i64,
        repository: &str,
        issue: &SentIssue,
        has_pictures: bool,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE feedback_reports SET report_status = 'sent', sent_by_person_key = ?2, \
                 sent_at = ?3, issue_number = ?4, issue_url = ?5, issue_repository = ?6 \
                 WHERE report_key = ?1",
                params![
                    report_key,
                    sent_by_person_key,
                    sent_at,
                    issue.number as i64,
                    issue.url,
                    repository
                ],
            )?;
            if has_pictures {
                transaction.execute(
                    "INSERT INTO feedback_picture_uploads (report_key, upload_state, changed_at) \
                     VALUES (?1, 'running', ?2)",
                    params![report_key, sent_at],
                )?;
            }
            transaction.commit()
        })
    }

    /// The repository and the issue a report was sent as.
    pub fn sent_issue(&self, report_key: &str) -> Result<Option<(String, SentIssue)>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT issue_repository, issue_number, issue_url FROM feedback_reports \
                     WHERE report_key = ?1 AND issue_number IS NOT NULL",
                    params![report_key],
                    |row| {
                        let issue = SentIssue {
                            number: row.get::<_, i64>(1)? as u64,
                            url: row.get(2)?,
                        };
                        Ok((row.get(0)?, issue))
                    },
                )
                .optional()
        })
    }

    /// Record how it goes to put the pictures of a sent report into its issue.
    pub fn set_picture_upload(
        &self,
        report_key: &str,
        upload: &PictureUpload,
        changed_at: i64,
    ) -> Result<(), PortError> {
        let (state, failure) = match upload {
            PictureUpload::Running => ("running", None),
            PictureUpload::Added => ("added", None),
            PictureUpload::Failed(failure) => ("failed", Some(failure)),
        };
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_picture_uploads SET upload_state = ?2, failure_text = ?3, \
                     changed_at = ?4 WHERE report_key = ?1",
                    params![report_key, state, failure, changed_at],
                )
                .map(|_| ())
        })
    }

    /// Why the pictures of a sent report are not in its issue. `None` when they are,
    /// when they are on their way, and when an admin left it at that.
    pub fn pictures_problem(&self, report_key: &str) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT coalesce(failure_text, '') FROM feedback_picture_uploads \
                     WHERE report_key = ?1 AND upload_state = 'failed'",
                    params![report_key],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// Leave an issue without the pictures that could not be put into it. Says
    /// whether there was one.
    pub fn leave_pictures_out(&self, report_key: &str, changed_at: i64) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_picture_uploads SET upload_state = 'left_out', \
                     changed_at = ?2 WHERE report_key = ?1 AND upload_state = 'failed'",
                    params![report_key, changed_at],
                )
                .map(|changed| changed > 0)
        })
    }

    /// The uploads that ran when the server stopped have failed.
    pub fn fail_stopped_uploads(&self, failure: &str, changed_at: i64) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE feedback_picture_uploads SET upload_state = 'failed', \
                     failure_text = ?1, changed_at = ?2 WHERE upload_state = 'running'",
                    params![failure, changed_at],
                )
                .map(|_| ())
        })
    }

    /// The name of every picture file that belongs to a report.
    pub fn picture_file_names(&self) -> Result<HashSet<String>, PortError> {
        self.db.with(|connection| {
            connection
                .prepare("SELECT picture_file_name FROM feedback_report_pictures")?
                .query_map([], |row| row.get(0))?
                .collect()
        })
    }
}

fn bump_revision(
    transaction: &rusqlite::Transaction<'_>,
    report_key: &str,
) -> rusqlite::Result<()> {
    transaction
        .execute(
            "UPDATE feedback_reports SET review_revision = review_revision + 1 \
             WHERE report_key = ?1",
            params![report_key],
        )
        .map(|_| ())
}

fn attachment_from_row(row: &Row<'_>) -> rusqlite::Result<StoredAttachment> {
    let kind: String = row.get(1)?;
    let label: Option<String> = row.get(2)?;
    let text: String = row.get(3)?;
    let content = match (kind.as_str(), label) {
        ("fact", Some(label)) => AttachmentContent::Fact { label, value: text },
        _ => AttachmentContent::LogLine(text),
    };
    let removed_at: Option<i64> = row.get(4)?;
    Ok(StoredAttachment {
        position: row.get(0)?,
        content,
        removed: removed_at.is_some(),
    })
}
