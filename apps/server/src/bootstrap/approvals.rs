//! The parts that join approvals to the rest of the server: the items in
//! Notifications, the turn that follows an answer and the asker for the turn loop.

use std::sync::Arc;

use heem_core::approvals::{
    ApprovalForm, ApprovalItems, ApprovalKind, ApprovalOrigin, ApprovalRequest, ApprovalTurns,
    SettledApproval, Settlement,
};
use heem_core::ports::PortError;
use heem_protocol::Envelope;
use heem_protocol::notifications::{NotificationId, NotificationKind, NotificationOwner};
use heem_protocol::people::Role;
use rusqlite::{OptionalExtension, params};
use tokio::sync::mpsc::UnboundedSender;

use super::AppState;
use crate::approvals::ApprovalService;
use crate::connection::Registry;
use crate::conversation::{ApprovalAsker, ReplySink, TurnOrigin};
use crate::db::Database;
use crate::identity::Identity;
use crate::notifications::NotificationService;

/// The Notifications items of the approvals. The link from an approval to its
/// item is kept in the `approval_notifications` table.
pub struct NotificationApprovalItems {
    db: Database,
    notifications: Arc<NotificationService>,
    identity: Identity,
}

impl NotificationApprovalItems {
    /// Items over the notification service. The identity tells who the admins are.
    pub fn new(db: Database, notifications: Arc<NotificationService>, identity: Identity) -> Self {
        Self {
            db,
            notifications,
            identity,
        }
    }

    /// The approval an item shows, if it shows one.
    pub fn approval_of(&self, notification_id: &NotificationId) -> Option<String> {
        let result = self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT approval_id FROM approval_notifications WHERE notification_id = ?1",
                    params![notification_id.0],
                    |row| row.get(0),
                )
                .optional()
        });
        result.unwrap_or_else(|error| {
            tracing::error!("cannot read the approval of an item: {error}");
            None
        })
    }

    fn notifications_of(&self, approval_id: &str) -> Result<Vec<NotificationId>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT notification_id FROM approval_notifications WHERE approval_id = ?1",
            )?;
            let rows = statement.query_map(params![approval_id], |row| row.get(0))?;
            rows.map(|row| row.map(NotificationId)).collect()
        })
    }

    fn link(&self, approval_id: &str, id: &NotificationId) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT OR IGNORE INTO approval_notifications (approval_id, notification_id) \
                 VALUES (?1, ?2)",
                params![approval_id, id.0],
            )
        })?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl ApprovalItems for NotificationApprovalItems {
    async fn post(&self, approval_id: &str, request: &ApprovalRequest) -> Result<(), PortError> {
        let linked = self.notifications_of(approval_id)?;
        if request.kind != ApprovalKind::Admin && !linked.is_empty() {
            return Ok(());
        }
        let kind = match request.form {
            ApprovalForm::Approval => NotificationKind::Approval,
            ApprovalForm::Question => NotificationKind::Question,
        };
        if request.kind == ApprovalKind::Admin {
            // An admin matter goes to every admin, following the routing, and
            // never to a household device. The first answer settles all of them.
            // The asker only has the assistant's words that it has asked.
            let admins = self
                .identity
                .list_people()?
                .into_iter()
                .filter(|person| person.role == Role::Admin && !person.removed);
            // Only an admin without a linked item gets one, so a retry after a
            // failed link finishes the rest.
            let served: Vec<NotificationOwner> = linked
                .iter()
                .filter_map(|id| self.notifications.notification(id))
                .map(|item| item.owner)
                .collect();
            for admin in admins {
                let owner = NotificationOwner::Person { person: admin.id };
                if served.contains(&owner) {
                    continue;
                }
                let id =
                    self.notifications
                        .post_answer_item(owner, kind, &request.prompt_text, None);
                self.link(approval_id, &id)?;
            }
            return Ok(());
        }
        let owner = match request.kind {
            ApprovalKind::Household => NotificationOwner::Household,
            ApprovalKind::Personal | ApprovalKind::Admin => NotificationOwner::Person {
                person: request.for_person.clone(),
            },
        };
        // Asked in a conversation: it arrives on the device the person talks to.
        let device = match &request.origin {
            ApprovalOrigin::Conversation { device, .. } => Some(device.clone()),
            ApprovalOrigin::Background => None,
        };
        let id = self
            .notifications
            .post_answer_item(owner, kind, &request.prompt_text, device);
        self.link(approval_id, &id)
    }

    async fn settle(&self, approval_id: &str, settlement: &Settlement) -> Result<(), PortError> {
        let ids = self.notifications_of(approval_id)?;
        if ids.is_empty() {
            tracing::warn!("no item to settle for approval {approval_id}");
            return Ok(());
        }
        let (text, remove) = match settlement {
            Settlement::Approved => ("Approved", false),
            Settlement::Refused => ("Refused", false),
            Settlement::Answered(text) => (text.as_str(), false),
            Settlement::Dismissed => ("Dismissed", true),
            Settlement::Expired => ("Expired", false),
            Settlement::CountedAsNo => ("Counted as no", false),
        };
        for id in &ids {
            self.notifications.settle_item(id, text, remove);
        }
        Ok(())
    }
}

/// Hands a settled approval to the task that starts its turn. The channel
/// breaks the cycle between the conversations and the approvals.
pub struct ConversationApprovalTurns {
    sender: UnboundedSender<SettledApproval>,
}

impl ConversationApprovalTurns {
    /// Turns that send over `sender`.
    pub fn new(sender: UnboundedSender<SettledApproval>) -> Self {
        Self { sender }
    }
}

#[async_trait::async_trait]
impl ApprovalTurns for ConversationApprovalTurns {
    async fn start_turn(&self, settled: SettledApproval) -> Result<(), PortError> {
        self.sender
            .send(settled)
            .map_err(|_| PortError::unavailable("the server is stopping"))
    }
}

#[async_trait::async_trait]
impl ApprovalAsker for ApprovalService {
    async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError> {
        ApprovalService::ask(self, request).await
    }
}

/// Sends a turn's messages to one device through the live connections.
struct DeviceSink {
    connections: Arc<Registry>,
    device: heem_protocol::ids::DeviceId,
}

impl ReplySink for DeviceSink {
    fn send(&self, envelope: Envelope) {
        self.connections.send_to_device(&self.device, envelope);
    }

    fn events_changed(&self) {
        self.connections.wake_all();
    }
}

/// Start the turn that follows a settled approval, in the conversation it was asked in.
pub async fn run_approval_turn(state: AppState, settled: SettledApproval) {
    let ApprovalOrigin::Conversation { device, .. } = &settled.request.origin else {
        tracing::info!("approval {} came from background work", settled.approval_id);
        finish_turn_step(&state, &settled.approval_id);
        return;
    };
    let device = device.clone();
    let person = settled.request.for_person.clone();
    let person_here = matches!(
        state.identity.person_by_id(&person),
        Ok(Some(found)) if !found.removed
    );
    // Only an assistant that is known to be gone closes the step.
    let assistant_here = !matches!(
        state.assistants.get(&settled.request.asked_by_assistant),
        Ok(None)
    );
    let (actor, known) = match (
        state.identity.actor(&device, Some(&person)),
        state.identity.device_by_id(&device),
    ) {
        (Ok(actor), Ok(Some(known))) if person_here && assistant_here => (actor, known),
        // An error reading identity is not a reason to close the step.
        (Err(_), _) | (_, Err(_)) => {
            tracing::warn!(
                "cannot start the turn after approval {}: its step stays owed",
                settled.approval_id
            );
            return;
        }
        _ => {
            close_unrunnable(&state, &settled, person_here);
            return;
        }
    };
    let origin = TurnOrigin {
        actor,
        capabilities: known.capabilities,
    };
    let sink = Arc::new(DeviceSink {
        connections: state.connections.clone(),
        device,
    });
    let approval_id = settled.approval_id.clone();
    state
        .conversations
        .after_approval(origin, settled, sink)
        .await;
    // The turn has run, with its tool when it was approved: the step is done.
    finish_turn_step(&state, &approval_id);
}

/// The turn of an approved tool can never start (the device or the person is
/// gone). Close the step without running anything, and tell the person, when
/// there still is one, that the approved action did not happen.
fn close_unrunnable(state: &AppState, settled: &SettledApproval, person_here: bool) {
    finish_turn_step(state, &settled.approval_id);
    let Some(call) = &settled.request.waiting_tool_call else {
        return;
    };
    if !person_here || settled.settlement != Settlement::Approved {
        return;
    }
    state.notifications.post_to_person(
        settled.request.for_person.clone(),
        "An approved action did not happen",
        &format!(
            "You approved {}, but it could not run any more.",
            call.tool_name
        ),
    );
}

/// Remove the owed step that starts the turn of this approval.
fn finish_turn_step(state: &AppState, approval_id: &str) {
    if let Err(error) = state.approvals.turn_finished(approval_id) {
        tracing::error!("cannot finish the turn step of approval {approval_id}: {error}");
    }
}
