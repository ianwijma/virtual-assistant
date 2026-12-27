//! The approvals, kept in the server's database.

use heem_core::approvals::{
    ApprovalForm, ApprovalKind, ApprovalOrigin, ApprovalRequest, Settlement, WaitingToolCall,
};
use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use rusqlite::types::Type;
use rusqlite::{Row, params};

use crate::db::Database;

/// An approval as it is kept.
///
/// `request.kind` is the kind the server uses. The kind the tool stated is not
/// kept, so `request.touches_admin_matters` is false.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredApproval {
    /// The approval's id.
    pub approval_id: String,
    /// What was asked.
    pub request: ApprovalRequest,
    /// When it was asked.
    pub asked_at: Timestamp,
}

/// A step after asking or settling that may still be owed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUp {
    /// Post the Notifications item.
    PostItem,
    /// Settle the Notifications item.
    SettleItem,
    /// Start the turn that follows the settlement.
    StartTurn,
}

impl FollowUp {
    fn text(self) -> &'static str {
        match self {
            FollowUp::PostItem => "post_item",
            FollowUp::SettleItem => "settle_item",
            FollowUp::StartTurn => "start_turn",
        }
    }

    fn parse(name: &str) -> rusqlite::Result<Self> {
        Ok(match name {
            "post_item" => FollowUp::PostItem,
            "settle_item" => FollowUp::SettleItem,
            "start_turn" => FollowUp::StartTurn,
            other => return Err(unknown(1, other)),
        })
    }
}

/// The approval tables of the database.
pub struct SqliteApprovalStore {
    db: Database,
}

/// The columns of a stored approval and its waiting tool call.
const SELECT_APPROVALS: &str = "SELECT a.approval_id, a.approval_kind, a.approval_form, \
     a.for_person_id, a.asked_by_assistant_id, a.origin, a.conversation_id, \
     a.asked_on_device_id, a.prompt_text, a.asked_at, a.answer_needed_by, \
     w.call_id, w.tool_name, w.tool_arguments_json, w.tool_description, \
     w.asking_assistant_name \
     FROM approvals a \
     LEFT JOIN approval_waiting_tool_calls w ON w.approval_id = a.approval_id \
     LEFT JOIN approval_settlements s ON s.approval_id = a.approval_id";

impl SqliteApprovalStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Keep a new approval, its waiting tool call and the owed posting of its
    /// item, in one transaction. `request.kind` is the kind the server uses.
    pub fn insert(
        &self,
        approval_id: &str,
        request: &ApprovalRequest,
        asked_at: Timestamp,
    ) -> Result<(), PortError> {
        let (origin, conversation_id, device_id) = match &request.origin {
            ApprovalOrigin::Conversation {
                conversation_id,
                device,
            } => (
                "conversation",
                Some(conversation_id.as_str()),
                Some(device.0.as_str()),
            ),
            ApprovalOrigin::Background => ("background", None, None),
        };
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO approvals (approval_id, approval_kind, approval_form, \
                 for_person_id, asked_by_assistant_id, origin, conversation_id, \
                 asked_on_device_id, prompt_text, asked_at, answer_needed_by) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    approval_id,
                    kind_text(request.kind),
                    form_text(request.form),
                    request.for_person.0,
                    request.asked_by_assistant.0,
                    origin,
                    conversation_id,
                    device_id,
                    request.prompt_text,
                    asked_at.0,
                    request.answer_needed_by.map(|time| time.0),
                ],
            )?;
            if let Some(call) = &request.waiting_tool_call {
                transaction.execute(
                    "INSERT INTO approval_waiting_tool_calls \
                     (approval_id, call_id, tool_name, tool_arguments_json, tool_description, \
                     asking_assistant_name) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        approval_id,
                        call.call_id,
                        call.tool_name,
                        call.arguments.to_string(),
                        call.tool_description,
                        call.asking_assistant_name,
                    ],
                )?;
            }
            transaction.execute(
                "INSERT INTO approval_owed_follow_ups (approval_id, follow_up) VALUES (?1, ?2)",
                params![approval_id, FollowUp::PostItem.text()],
            )?;
            transaction.commit()
        })
    }

    /// Every follow-up that is still owed, oldest approval first. For one
    /// approval the order is post, settle, start the turn.
    pub fn list_owed_follow_ups(&self) -> Result<Vec<(String, FollowUp)>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT o.approval_id, o.follow_up FROM approval_owed_follow_ups o \
                 JOIN approvals a ON a.approval_id = o.approval_id \
                 ORDER BY a.asked_at, o.approval_id, \
                 CASE o.follow_up WHEN 'post_item' THEN 0 WHEN 'settle_item' THEN 1 ELSE 2 END",
            )?;
            statement
                .query_map([], |row| {
                    let name: String = row.get(1)?;
                    Ok((row.get(0)?, FollowUp::parse(&name)?))
                })?
                .collect()
        })
    }

    /// Whether the step is still owed for this approval.
    pub fn is_owed(&self, approval_id: &str, follow_up: FollowUp) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM approval_owed_follow_ups \
                 WHERE approval_id = ?1 AND follow_up = ?2)",
                params![approval_id, follow_up.text()],
                |row| row.get(0),
            )
        })
    }

    /// Claim an owed step for one worker. True when this call claimed it;
    /// false when it is already claimed or no longer owed.
    pub fn claim_owed_follow_up(
        &self,
        approval_id: &str,
        follow_up: FollowUp,
        now: Timestamp,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let changed = connection.execute(
                "UPDATE approval_owed_follow_ups SET claimed_at = ?3 \
                 WHERE approval_id = ?1 AND follow_up = ?2 AND claimed_at IS NULL",
                params![approval_id, follow_up.text(), now.0],
            )?;
            Ok(changed == 1)
        })
    }

    /// Give a claim back after a failed step, so it can be tried again.
    pub fn release_owed_follow_up(
        &self,
        approval_id: &str,
        follow_up: FollowUp,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "UPDATE approval_owed_follow_ups SET claimed_at = NULL \
                 WHERE approval_id = ?1 AND follow_up = ?2",
                params![approval_id, follow_up.text()],
            )?;
            Ok(())
        })
    }

    /// Give back every claim.
    pub fn release_all_claims(&self) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute("UPDATE approval_owed_follow_ups SET claimed_at = NULL", [])?;
            Ok(())
        })
    }

    /// The follow-up is done: it is no longer owed.
    pub fn remove_owed_follow_up(
        &self,
        approval_id: &str,
        follow_up: FollowUp,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM approval_owed_follow_ups WHERE approval_id = ?1 AND follow_up = ?2",
                params![approval_id, follow_up.text()],
            )?;
            Ok(())
        })
    }

    /// One approval, pending or settled.
    pub fn get(&self, approval_id: &str) -> Result<Option<StoredApproval>, PortError> {
        let mut found = self.query(
            &format!("{SELECT_APPROVALS} WHERE a.approval_id = ?1"),
            |s| s.query_map(params![approval_id], read_approval)?.collect(),
        )?;
        Ok(found.pop())
    }

    /// How an approval was settled. None while it is pending.
    pub fn settlement_of(&self, approval_id: &str) -> Result<Option<Settlement>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT settlement, answer_text FROM approval_settlements WHERE approval_id = ?1",
            )?;
            let mut rows = statement.query(params![approval_id])?;
            match rows.next()? {
                Some(row) => {
                    let name: String = row.get(0)?;
                    let text: Option<String> = row.get(1)?;
                    Ok(Some(parse_settlement(&name, text)?))
                }
                None => Ok(None),
            }
        })
    }

    /// Every approval without a settlement, oldest first.
    pub fn list_pending(&self) -> Result<Vec<StoredApproval>, PortError> {
        self.query(
            &format!(
                "{SELECT_APPROVALS} WHERE s.approval_id IS NULL ORDER BY a.asked_at, a.approval_id"
            ),
            |statement| statement.query_map([], read_approval)?.collect(),
        )
    }

    /// Pending approvals whose time to answer has passed.
    pub fn list_pending_expired(&self, now: Timestamp) -> Result<Vec<StoredApproval>, PortError> {
        self.query(
            &format!(
                "{SELECT_APPROVALS} WHERE s.approval_id IS NULL \
                 AND a.answer_needed_by IS NOT NULL AND a.answer_needed_by <= ?1 \
                 ORDER BY a.asked_at, a.approval_id"
            ),
            |statement| {
                statement
                    .query_map(params![now.0], read_approval)?
                    .collect()
            },
        )
    }

    /// Pending approvals of every kind asked in this conversation.
    pub fn list_pending_in_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<StoredApproval>, PortError> {
        self.query(
            &format!(
                "{SELECT_APPROVALS} WHERE s.approval_id IS NULL \
                 AND a.origin = 'conversation' AND a.conversation_id = ?1 \
                 ORDER BY a.asked_at, a.approval_id"
            ),
            |statement| {
                statement
                    .query_map(params![conversation_id], read_approval)?
                    .collect()
            },
        )
    }

    /// Settle an approval and owe its follow-ups, in one transaction: its item is
    /// settled and a turn starts. Refused when it is already settled: an answer
    /// is final.
    pub fn settle(
        &self,
        approval_id: &str,
        settlement: &Settlement,
        settled_by: Option<&PersonId>,
        settled_on: Option<&DeviceId>,
        settled_at: Timestamp,
    ) -> Result<(), PortError> {
        self.settle_and_owe(
            approval_id,
            settlement,
            settled_by,
            settled_on,
            settled_at,
            &[FollowUp::SettleItem, FollowUp::StartTurn],
        )
    }

    /// [`Self::settle`] for an approval nobody answered, without a turn.
    pub fn settle_silently(
        &self,
        approval_id: &str,
        settlement: &Settlement,
        settled_at: Timestamp,
    ) -> Result<(), PortError> {
        self.settle_and_owe(
            approval_id,
            settlement,
            None,
            None,
            settled_at,
            &[FollowUp::SettleItem],
        )
    }

    fn settle_and_owe(
        &self,
        approval_id: &str,
        settlement: &Settlement,
        settled_by: Option<&PersonId>,
        settled_on: Option<&DeviceId>,
        settled_at: Timestamp,
        owed: &[FollowUp],
    ) -> Result<(), PortError> {
        let answer_text = match settlement {
            Settlement::Answered(text) => Some(text.as_str()),
            _ => None,
        };
        let inserted = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let inserted = transaction.execute(
                "INSERT OR IGNORE INTO approval_settlements (approval_id, settlement, \
                 answer_text, settled_by_person_id, settled_on_device_id, settled_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    approval_id,
                    settlement_text(settlement),
                    answer_text,
                    settled_by.map(|person| person.0.as_str()),
                    settled_on.map(|device| device.0.as_str()),
                    settled_at.0,
                ],
            )?;
            if inserted == 1 {
                for follow_up in owed {
                    transaction.execute(
                        "INSERT INTO approval_owed_follow_ups (approval_id, follow_up) \
                         VALUES (?1, ?2)",
                        params![approval_id, follow_up.text()],
                    )?;
                }
            }
            transaction.commit()?;
            Ok(inserted)
        })?;
        if inserted == 0 {
            return Err(PortError::refused("the approval is already settled"));
        }
        Ok(())
    }

    fn query(
        &self,
        sql: &str,
        run: impl FnOnce(&mut rusqlite::Statement<'_>) -> rusqlite::Result<Vec<StoredApproval>>,
    ) -> Result<Vec<StoredApproval>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(sql)?;
            run(&mut statement)
        })
    }
}

fn kind_text(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Personal => "personal",
        ApprovalKind::Household => "household",
        ApprovalKind::Admin => "admin",
    }
}

fn form_text(form: ApprovalForm) -> &'static str {
    match form {
        ApprovalForm::Approval => "approval",
        ApprovalForm::Question => "question",
    }
}

fn settlement_text(settlement: &Settlement) -> &'static str {
    match settlement {
        Settlement::Approved => "approved",
        Settlement::Refused => "refused",
        Settlement::Answered(_) => "answered",
        Settlement::Dismissed => "dismissed",
        Settlement::Expired => "expired",
        Settlement::CountedAsNo => "counted_as_no",
    }
}

/// A stored text that is not a known value.
fn unknown(column: usize, text: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        format!("unknown value: {text}").into(),
    )
}

fn parse_settlement(name: &str, answer_text: Option<String>) -> rusqlite::Result<Settlement> {
    Ok(match name {
        "approved" => Settlement::Approved,
        "refused" => Settlement::Refused,
        "answered" => Settlement::Answered(answer_text.unwrap_or_default()),
        "dismissed" => Settlement::Dismissed,
        "expired" => Settlement::Expired,
        "counted_as_no" => Settlement::CountedAsNo,
        other => return Err(unknown(0, other)),
    })
}

fn read_approval(row: &Row<'_>) -> rusqlite::Result<StoredApproval> {
    let kind_name: String = row.get(1)?;
    let kind = match kind_name.as_str() {
        "personal" => ApprovalKind::Personal,
        "household" => ApprovalKind::Household,
        "admin" => ApprovalKind::Admin,
        other => return Err(unknown(1, other)),
    };
    let form_name: String = row.get(2)?;
    let form = match form_name.as_str() {
        "approval" => ApprovalForm::Approval,
        "question" => ApprovalForm::Question,
        other => return Err(unknown(2, other)),
    };
    let origin_name: String = row.get(5)?;
    let conversation_id: Option<String> = row.get(6)?;
    let device_id: Option<String> = row.get(7)?;
    let origin = match (origin_name.as_str(), conversation_id, device_id) {
        ("conversation", Some(conversation_id), Some(device)) => ApprovalOrigin::Conversation {
            conversation_id,
            device: DeviceId(device),
        },
        ("background", _, _) => ApprovalOrigin::Background,
        (other, _, _) => return Err(unknown(5, other)),
    };
    let call_id: Option<String> = row.get(11)?;
    let tool_name: Option<String> = row.get(12)?;
    let arguments_json: Option<String> = row.get(13)?;
    let waiting_tool_call = match (call_id, tool_name, arguments_json) {
        (Some(call_id), Some(tool_name), Some(json)) => Some(WaitingToolCall {
            call_id,
            tool_name,
            arguments: serde_json::from_str(&json).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(13, Type::Text, Box::new(error))
            })?,
            tool_description: row.get(14)?,
            asking_assistant_name: row.get(15)?,
        }),
        _ => None,
    };
    let answer_needed_by: Option<i64> = row.get(10)?;
    Ok(StoredApproval {
        approval_id: row.get(0)?,
        request: ApprovalRequest {
            kind,
            touches_admin_matters: false,
            form,
            for_person: PersonId(row.get(3)?),
            asked_by_assistant: AssistantId(row.get(4)?),
            origin,
            prompt_text: row.get(8)?,
            answer_needed_by: answer_needed_by.map(Timestamp),
            waiting_tool_call,
        },
        asked_at: Timestamp(row.get(9)?),
    })
}
