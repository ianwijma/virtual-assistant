//! The reminder counters of conversations that wait for an answer, and who may be
//! reminded about what.

use heem_core::approvals::{
    APPROVAL_REMINDER_SENTENCE, ApprovalForm, ApprovalKind, ApprovalOrigin,
    QUESTION_REMINDER_SENTENCE, ReminderOptions, ReminderTracker,
};
use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use rusqlite::{OptionalExtension, params};

use super::StoredApproval;
use crate::db::Database;

/// The person setting: remind at the end of every third answer. A JSON boolean, on by default.
pub const APPROVAL_REMINDER_AFTER_ANSWERS_SETTING: &str = "approval_reminder_after_answers";

/// The person setting: remind after a while of silence. A JSON boolean, on by default.
pub const APPROVAL_REMINDER_ON_SILENCE_SETTING: &str = "approval_reminder_on_silence";

/// The counters in the table `approval_reminder_counters`: one row for each
/// conversation that has an approval the person may still answer.
#[derive(Clone)]
pub struct ReminderCounterStore {
    db: Database,
}

impl ReminderCounterStore {
    /// Counters over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Start counting from now, at the end of a turn that asked. A conversation
    /// that already counts starts again: both counters restart (decision 1275).
    pub fn start(&self, conversation_id: &str, now_ms: u64) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT INTO approval_reminder_counters
                    (conversation_id, answers_since_reminder, last_activity_at)
                 VALUES (?1, 0, ?2)
                 ON CONFLICT (conversation_id) DO UPDATE SET
                    answers_since_reminder = 0,
                    last_activity_at = excluded.last_activity_at",
                params![conversation_id, to_i64(now_ms)],
            )
        })?;
        Ok(())
    }

    /// The counters of a conversation, as a tracker. None when it has no row.
    pub fn get(
        &self,
        conversation_id: &str,
        options: ReminderOptions,
    ) -> Result<Option<ReminderTracker>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT answers_since_reminder, last_activity_at
                     FROM approval_reminder_counters WHERE conversation_id = ?1",
                    params![conversation_id],
                    |row| {
                        let answers: i64 = row.get(0)?;
                        let last: i64 = row.get(1)?;
                        Ok(ReminderTracker::from_counts(
                            options,
                            u32::try_from(answers).unwrap_or(0),
                            u64::try_from(last).unwrap_or(0),
                        ))
                    },
                )
                .optional()
        })
    }

    /// Write the counters of a tracker back.
    pub fn put(&self, conversation_id: &str, tracker: &ReminderTracker) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "UPDATE approval_reminder_counters
                 SET answers_since_reminder = ?2, last_activity_at = ?3
                 WHERE conversation_id = ?1",
                params![
                    conversation_id,
                    tracker.answers_since_reminder(),
                    to_i64(tracker.last_activity_ms())
                ],
            )
        })?;
        Ok(())
    }

    /// Stop counting a conversation.
    pub fn delete(&self, conversation_id: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM approval_reminder_counters WHERE conversation_id = ?1",
                params![conversation_id],
            )
        })?;
        Ok(())
    }

    /// The conversations that are counted.
    pub fn list(&self) -> Result<Vec<String>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT conversation_id FROM approval_reminder_counters ORDER BY conversation_id",
            )?;
            let rows = statement.query_map([], |row| row.get(0))?;
            rows.collect()
        })
    }
}

fn to_i64(ms: u64) -> i64 {
    i64::try_from(ms).unwrap_or(i64::MAX)
}

/// The sentence that reminds a person of what they may still answer in this
/// conversation, or None when nothing is left. Personal and household ones
/// always count, admin ones only when the person is an admin. An approval
/// wins over a question.
pub fn reminder_sentence(
    pending: &[StoredApproval],
    conversation_id: &str,
    person: &PersonId,
    is_admin: bool,
) -> Option<&'static str> {
    let mut found = None;
    for approval in pending {
        let here = matches!(
            &approval.request.origin,
            ApprovalOrigin::Conversation { conversation_id: id, .. } if id == conversation_id
        );
        let allowed = match approval.request.kind {
            ApprovalKind::Personal => &approval.request.for_person == person,
            ApprovalKind::Household => true,
            ApprovalKind::Admin => is_admin,
        };
        if !here || !allowed {
            continue;
        }
        match approval.request.form {
            ApprovalForm::Approval => return Some(APPROVAL_REMINDER_SENTENCE),
            ApprovalForm::Question => found = Some(QUESTION_REMINDER_SENTENCE),
        }
    }
    found
}
