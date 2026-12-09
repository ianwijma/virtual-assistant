//! The approval service: asks, answers, expires and stops.

use std::sync::Arc;

use heem_core::approvals::{
    Answerer, ApprovalAnswer, ApprovalItems, ApprovalRequest, ApprovalTurns, SettledApproval,
    Settlement, answer_fits_form, is_expired, may_answer, server_kind,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::DeviceId;

use super::store::{SqliteApprovalStore, StoredApproval};
use crate::db::Database;
use crate::identity::secrets::new_id;

/// Keeps the approvals and settles them.
///
/// Every settlement is stored first, then the Notifications item is settled,
/// then a new turn is started.
pub struct ApprovalService {
    store: SqliteApprovalStore,
    clock: Arc<dyn Clock>,
    items: Arc<dyn ApprovalItems>,
    turns: Arc<dyn ApprovalTurns>,
}

impl ApprovalService {
    /// A service over the database. A new one on the same database loses nothing.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        items: Arc<dyn ApprovalItems>,
        turns: Arc<dyn ApprovalTurns>,
    ) -> Self {
        Self {
            store: SqliteApprovalStore::new(db),
            clock,
            items,
            turns,
        }
    }

    /// Keep a request and post its item. Returns the approval's id.
    ///
    /// The caller says it has asked and ends the turn.
    pub async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError> {
        let kind = server_kind(request.kind, request.touches_admin_matters);
        let approval_id = new_id();
        self.store
            .insert(&approval_id, kind, &request, self.clock.now())?;
        self.items.post(&approval_id, &request, kind).await?;
        Ok(approval_id)
    }

    /// A person answers. Returns how it was settled.
    ///
    /// Refused when it is already settled, when the answerer may not answer, or
    /// when the answer does not fit the form. When the time has passed, it is
    /// settled as expired and the answer is refused.
    pub async fn answer(
        &self,
        approval_id: &str,
        answerer: &Answerer,
        device: &DeviceId,
        answer: ApprovalAnswer,
    ) -> Result<Settlement, PortError> {
        let stored = self
            .store
            .get(approval_id)?
            .ok_or_else(|| PortError::not_found("no such approval"))?;
        if self.store.settlement_of(approval_id)?.is_some() {
            return Err(PortError::refused("the approval is already settled"));
        }
        if is_expired(stored.request.answer_needed_by, self.clock.now()) {
            self.finish(&stored, Settlement::Expired, None, None)
                .await?;
            return Err(PortError::refused("the approval has expired"));
        }
        if !may_answer(stored.request.kind, &stored.request.for_person, answerer) {
            return Err(PortError::refused("this person may not answer it"));
        }
        if !answer_fits_form(stored.request.form, &answer) {
            return Err(PortError::refused("the answer does not fit the question"));
        }
        let settlement = Settlement::from_answer(answer);
        self.finish(
            &stored,
            settlement.clone(),
            answerer.person.as_ref(),
            Some(device),
        )
        .await?;
        Ok(settlement)
    }

    /// Settle every pending approval whose time has passed as expired.
    /// The waiting tool is not run. Returns their ids.
    pub async fn settle_expired(&self) -> Result<Vec<String>, PortError> {
        let expired = self.store.list_pending_expired(self.clock.now())?;
        self.finish_all(expired, Settlement::Expired).await
    }

    /// A conversation stopped. Its pending personal approvals count as No,
    /// without a word. Returns their ids.
    pub async fn conversation_stopped(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<String>, PortError> {
        let ignored = self
            .store
            .list_pending_personal_in_conversation(conversation_id)?;
        self.finish_all(ignored, Settlement::CountedAsNo).await
    }

    /// The approvals that wait for an answer.
    pub fn pending(&self) -> Result<Vec<StoredApproval>, PortError> {
        self.store.list_pending()
    }

    async fn finish_all(
        &self,
        approvals: Vec<StoredApproval>,
        settlement: Settlement,
    ) -> Result<Vec<String>, PortError> {
        let mut ids = Vec::new();
        for stored in &approvals {
            self.finish(stored, settlement.clone(), None, None).await?;
            ids.push(stored.approval_id.clone());
        }
        Ok(ids)
    }

    async fn finish(
        &self,
        stored: &StoredApproval,
        settlement: Settlement,
        settled_by: Option<&heem_protocol::ids::PersonId>,
        settled_on: Option<&DeviceId>,
    ) -> Result<(), PortError> {
        self.store.settle(
            &stored.approval_id,
            &settlement,
            settled_by,
            settled_on,
            self.clock.now(),
        )?;
        self.items.settle(&stored.approval_id, &settlement).await?;
        self.turns
            .start_turn(SettledApproval {
                approval_id: stored.approval_id.clone(),
                request: stored.request.clone(),
                settlement,
            })
            .await
    }
}
