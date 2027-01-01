//! The parts that join approvals to the rest of the server: the items in
//! Notifications, the turn that follows an answer and the asker for the turn loop.

use std::sync::{Arc, Mutex};

use heem_core::approvals::{
    Answerer, ApprovalForm, ApprovalItems, ApprovalKind, ApprovalOrigin, ApprovalRequest,
    ApprovalTurns, SettledApproval, Settlement, approval_view, may_answer, server_kind,
};
use heem_core::approvals::{ReminderOptions, ReminderTracker};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{NotificationId, NotificationKind, NotificationOwner};
use heem_protocol::people::Role;
use heem_protocol::signin::DeviceKind;
use heem_protocol::{Envelope, MessageId};
use rusqlite::{OptionalExtension, params};
use tokio::sync::mpsc::UnboundedSender;

use super::AppState;
use crate::a2ui::CardService;
use crate::approvals::ApprovalService;
use crate::approvals::reminders::{
    APPROVAL_REMINDER_AFTER_ANSWERS_SETTING, APPROVAL_REMINDER_ON_SILENCE_SETTING,
    ReminderCounterStore, reminder_sentence,
};
use crate::connection::Registry;
use crate::conversation::{ApprovalAsker, ReminderHook, ReplySink, TurnOrigin};
use crate::db::Database;
use crate::enrolment::wrong_match_reported_since;
use crate::identity::Identity;
use crate::notifications::NotificationService;
use crate::settings::SqliteSettingStore;

/// The Notifications items of the approvals. The link from an approval to its
/// item is kept in the `approval_notifications` table.
pub struct NotificationApprovalItems {
    db: Database,
    notifications: Arc<NotificationService>,
    identity: Identity,
    cards: Arc<CardService>,
}

impl NotificationApprovalItems {
    /// Items over the notification service. The identity tells who the admins
    /// are, and the cards show the prompt in the conversation that asked.
    pub fn new(
        db: Database,
        notifications: Arc<NotificationService>,
        identity: Identity,
        cards: Arc<CardService>,
    ) -> Self {
        Self {
            db,
            notifications,
            identity,
            cards,
        }
    }

    /// Show the item as a prompt on the device the approval was asked on, when
    /// that device can draw it and a tap there may answer. A tap carries only
    /// the device's own person, so no one else gets a prompt.
    fn show_prompt(&self, request: &ApprovalRequest, id: &NotificationId) -> Result<(), PortError> {
        // A question takes words, not the yes or no of the prompt.
        if request.form != ApprovalForm::Approval {
            return Ok(());
        }
        let ApprovalOrigin::Conversation { device, .. } = &request.origin else {
            return Ok(());
        };
        let Some(record) = self.identity.device_record(device)? else {
            return Ok(());
        };
        if !record
            .capabilities
            .a2ui_catalog
            .is_some_and(|version| version >= 2)
        {
            return Ok(());
        }
        let is_admin = match &record.person {
            Some(person) => self
                .identity
                .person_by_id(person)?
                .is_some_and(|found| found.role == Role::Admin && !found.removed),
            None => false,
        };
        let answerer = Answerer {
            person: record.person,
            is_admin,
            on_household_device: record.kind == DeviceKind::Household,
        };
        if may_answer(request.kind, &request.for_person, &answerer) {
            // The card shows the item, which the routing or quiet hours may
            // not have brought to this device.
            self.notifications.show_on_device(id, device);
            self.cards
                .show_approval(device, &request.asked_by_assistant, id);
        }
        Ok(())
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
        // A tool without a read-back of its own: the rows of its call, under
        // the name the assistant had when it asked.
        let view = request.waiting_tool_call.as_ref().and_then(approval_view);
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
                // The admin who asked sees the prompt, with their own item.
                let asked = admin.id == request.for_person;
                let owner = NotificationOwner::Person { person: admin.id };
                if served.contains(&owner) {
                    continue;
                }
                let id = self.notifications.post_answer_item(
                    owner,
                    kind,
                    &request.prompt_text,
                    None,
                    view.clone(),
                    false,
                );
                self.link(approval_id, &id)?;
                if asked {
                    self.show_prompt(request, &id)?;
                }
            }
            return Ok(());
        }
        let owner = match request.kind {
            ApprovalKind::Household => NotificationOwner::Household,
            ApprovalKind::Personal | ApprovalKind::Admin => NotificationOwner::Person {
                person: request.for_person.clone(),
            },
        };
        // Asked in a conversation: it arrives on the device the person talks to. A
        // personal one is not answered on a household device (decision 2200), so it goes
        // to the person's own devices, as from background work.
        let device = match &request.origin {
            ApprovalOrigin::Conversation { device, .. } => {
                let shared = self
                    .identity
                    .device_record(device)?
                    .is_none_or(|record| record.kind == DeviceKind::Household);
                (request.kind != ApprovalKind::Personal || !shared).then(|| device.clone())
            }
            ApprovalOrigin::Background => None,
        };
        let to_own_devices = request.kind == ApprovalKind::Personal && device.is_none();
        let id = self.notifications.post_answer_item(
            owner,
            kind,
            &request.prompt_text,
            device,
            view,
            to_own_devices,
        );
        self.link(approval_id, &id)?;
        self.show_prompt(request, &id)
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
        // The owed step stays until every item's settled state is stored.
        for id in &ids {
            self.notifications.settle_item(id, text, remove)?;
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

/// Asks the approvals of the turn loop.
pub struct TurnApprovalAsker {
    approvals: Arc<ApprovalService>,
    identity: Identity,
}

impl TurnApprovalAsker {
    /// An asker over the approvals. The identity tells whose the devices are.
    pub fn new(approvals: Arc<ApprovalService>, identity: Identity) -> Self {
        Self {
            approvals,
            identity,
        }
    }
}

#[async_trait::async_trait]
impl ApprovalAsker for TurnApprovalAsker {
    async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError> {
        self.approvals.ask(request).await
    }

    fn answered_on_own_device(&self, request: &ApprovalRequest) -> Result<bool, PortError> {
        let ApprovalOrigin::Conversation { device, .. } = &request.origin else {
            return Ok(false);
        };
        let kind = server_kind(request.kind, request.touches_admin_matters);
        let on_household_device = self
            .identity
            .device_record(device)?
            .is_some_and(|record| record.kind == DeviceKind::Household);
        if kind != ApprovalKind::Personal || !on_household_device {
            return Ok(false);
        }
        let has_own_device = self.identity.list_devices()?.into_iter().any(|record| {
            !record.revoked
                && !record.signed_out
                && record.person.as_ref() == Some(&request.for_person)
        });
        if !has_own_device {
            return Err(PortError::refused(
                "it needs the person's approval, and they have no device of their own to \
                 approve it on. Tell them so",
            ));
        }
        Ok(true)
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

/// Whether what comes of a turn with this person's permissions, asked at `since`, may
/// still go to the device. On a household device the person's chip must show, and that
/// device must not have reported them as the wrong person since: the turn was then
/// someone else's, also when the person is recognised there again.
fn may_go_to_device(
    state: &AppState,
    device: &DeviceId,
    person: &PersonId,
    since: Timestamp,
) -> bool {
    if !state.voice.may_show_person(device, person) {
        return false;
    }
    match wrong_match_reported_since(&state.database, device, person, since) {
        Ok(reported) => !reported,
        Err(error) => {
            tracing::warn!(%error, "cannot read the wrong match reports of a device");
            false
        }
    }
}

/// Sends the messages of the turn after an approval to the device it was asked on, for as
/// long as they may go there. Once one may not, none after it is sent: the answer is in
/// the person's own conversation.
struct ApprovalTurnSink {
    state: AppState,
    inner: DeviceSink,
    person: PersonId,
    asked_at: Timestamp,
    progress: Mutex<SinkProgress>,
}

/// What the device got of the turn.
#[derive(Clone, Copy, PartialEq)]
enum SinkProgress {
    Nothing,
    Started,
    /// The device may not get the rest.
    Withheld,
}

impl ReplySink for ApprovalTurnSink {
    fn send(&self, envelope: Envelope) {
        let mut progress = self.progress.lock().unwrap();
        if *progress == SinkProgress::Withheld {
            return;
        }
        if may_go_to_device(&self.state, &self.inner.device, &self.person, self.asked_at) {
            *progress = SinkProgress::Started;
            self.inner.send(envelope);
            return;
        }
        // A device that saw the turn start must not be left thinking.
        if *progress == SinkProgress::Started
            && let Ok(state) = Envelope::new(
                MessageId(0),
                &self.state.voice.state_message(&self.inner.device),
            )
        {
            self.inner.send(state);
        }
        *progress = SinkProgress::Withheld;
    }

    fn events_changed(&self) {
        self.inner.events_changed();
    }
}

/// Counts the answers and the silence of conversations that wait for an answer,
/// and says when to remind. The counters are in the table `approval_reminder_counters`.
pub struct ApprovalReminders {
    approvals: Arc<ApprovalService>,
    identity: Identity,
    settings: SqliteSettingStore,
    counters: ReminderCounterStore,
    clock: Arc<dyn Clock>,
}

impl ApprovalReminders {
    /// Reminders over the approvals. Each person's two settings are read on every
    /// call, so a change holds at once.
    pub fn new(
        db: Database,
        approvals: Arc<ApprovalService>,
        identity: Identity,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            approvals,
            identity,
            settings: SqliteSettingStore::new(db.clone()),
            counters: ReminderCounterStore::new(db),
            clock,
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.clock.now().0).unwrap_or(0)
    }

    /// A person setting that is a boolean, on when missing or not a boolean.
    fn person_flag(&self, person: &PersonId, key: &str) -> bool {
        match self
            .settings
            .value(&SettingOwner::Person(person.clone()), key)
        {
            Ok(found) => found.and_then(|value| value.as_bool()).unwrap_or(true),
            Err(error) => {
                tracing::warn!(%error, "cannot read the setting {key}");
                true
            }
        }
    }

    fn options(&self, person: &PersonId) -> ReminderOptions {
        ReminderOptions {
            after_answers: self.person_flag(person, APPROVAL_REMINDER_AFTER_ANSWERS_SETTING),
            on_silence: self.person_flag(person, APPROVAL_REMINDER_ON_SILENCE_SETTING),
        }
    }

    /// What the person may still answer in the conversation, as the sentence that
    /// reminds. None when nothing is left; then the counters are removed.
    fn sentence_or_forget(
        &self,
        conversation_id: &str,
        person: Option<&PersonId>,
    ) -> Option<&'static str> {
        let sentence = person.and_then(|person| {
            let pending = match self.approvals.pending() {
                Ok(pending) => pending,
                Err(error) => {
                    tracing::warn!(%error, "cannot read the pending approvals to remind");
                    return None;
                }
            };
            let is_admin = matches!(
                self.identity.person_by_id(person),
                Ok(Some(found)) if found.role == Role::Admin && !found.removed
            );
            reminder_sentence(&pending, conversation_id, person, is_admin)
        });
        if sentence.is_none()
            && let Err(error) = self.counters.delete(conversation_id)
        {
            tracing::warn!(%error, "cannot remove the reminder counters");
        }
        sentence
    }

    /// Run `step` on the counters of the conversation and write them back. True
    /// when it says to remind.
    fn count(
        &self,
        conversation_id: &str,
        person: &PersonId,
        step: impl FnOnce(&mut ReminderTracker, u64) -> bool,
    ) -> bool {
        let now = self.now_ms();
        let result = self
            .counters
            .get(conversation_id, self.options(person))
            .and_then(|found| {
                let Some(mut tracker) = found else {
                    return Ok(false);
                };
                let fires = step(&mut tracker, now);
                self.counters.put(conversation_id, &tracker)?;
                Ok(fires)
            });
        result.unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot count the reminders");
            false
        })
    }
}

impl ReminderHook for ApprovalReminders {
    fn person_spoke(&self, conversation_id: &str) {
        let result = self
            .counters
            .get(conversation_id, ReminderOptions::default())
            .and_then(|found| match found {
                Some(mut tracker) => {
                    tracker.person_spoke(self.now_ms());
                    self.counters.put(conversation_id, &tracker)
                }
                None => Ok(()),
            });
        if let Err(error) = result {
            tracing::warn!(%error, "cannot restart the silence");
        }
    }

    fn turn_ended(
        &self,
        conversation_id: &str,
        person: Option<&PersonId>,
        asked_approval: bool,
    ) -> Option<&'static str> {
        let sentence = self.sentence_or_forget(conversation_id, person)?;
        let person = person?;
        if asked_approval {
            // The turn that asked is not counted as an answer.
            if let Err(error) = self.counters.start(conversation_id, self.now_ms()) {
                tracing::warn!(%error, "cannot start the reminder counters");
            }
            return None;
        }
        self.count(conversation_id, person, |tracker, now| {
            tracker.answer_ended(now)
        })
        .then_some(sentence)
    }

    fn tick(&self, conversation_id: &str, person: Option<&PersonId>) -> Option<&'static str> {
        let sentence = self.sentence_or_forget(conversation_id, person)?;
        let person = person?;
        self.count(conversation_id, person, |tracker, now| tracker.tick(now))
            .then_some(sentence)
    }
}

/// The reminder step that runs every few seconds, and once at start: a
/// conversation that stopped loses its counters, and one that is silent gets its
/// reminder. Public so a test can run the step at once.
pub fn send_due_approval_reminders(state: &AppState) {
    let counters = ReminderCounterStore::new(state.database.clone());
    let counted = match counters.list() {
        Ok(counted) => counted,
        Err(error) => {
            tracing::error!("cannot read the reminder counters: {error}");
            return;
        }
    };
    for conversation_id in counted {
        match state.conversations.has_stopped(&conversation_id) {
            Ok(false) => {}
            Ok(true) => {
                if let Err(error) = counters.delete(&conversation_id) {
                    tracing::error!("cannot remove the reminder counters: {error}");
                }
                continue;
            }
            Err(error) => {
                tracing::error!("cannot tell if conversation {conversation_id} stopped: {error}");
                continue;
            }
        }
        let device = match state
            .conversations
            .speaker_and_last_device(&conversation_id)
        {
            // A household device where the person is no longer the recognised one gets no
            // reminder of theirs.
            Ok(Some((Some(person), device))) if !state.voice.may_show_person(&device, &person) => {
                continue;
            }
            Ok(Some((_, device))) => device,
            Ok(None) => continue,
            Err(error) => {
                tracing::error!("cannot find the device to remind on: {error}");
                continue;
            }
        };
        let sink = Arc::new(DeviceSink {
            connections: state.connections.clone(),
            device,
        });
        state
            .conversations
            .send_silence_reminder(&conversation_id, sink);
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
    let approval_id = settled.approval_id.clone();
    let asked_at = match state.approvals.asked_at(&approval_id) {
        Ok(Some(asked_at)) => asked_at,
        // It cannot be told whether a wrong match was reported since: the step stays owed.
        Ok(None) | Err(_) => {
            tracing::warn!("cannot read when approval {approval_id} was asked");
            return;
        }
    };
    let mut capabilities = known.capabilities;
    if !may_go_to_device(&state, &device, &person, asked_at) {
        // Nothing of the turn goes to the device, so no card is made for it either.
        capabilities.a2ui_catalog = None;
    }
    let origin = TurnOrigin {
        actor,
        capabilities,
        speaker_is_known: true,
    };
    let sink = Arc::new(ApprovalTurnSink {
        state: state.clone(),
        inner: DeviceSink {
            connections: state.connections.clone(),
            device,
        },
        person,
        asked_at,
        progress: Mutex::new(SinkProgress::Nothing),
    });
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
