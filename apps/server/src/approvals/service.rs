//! The approval service: asks, answers, expires and stops.

use std::sync::Arc;

use heem_core::approvals::{
    Answerer, ApprovalAnswer, ApprovalItems, ApprovalKind, ApprovalOrigin, ApprovalRequest,
    ApprovalTurns, SettledApproval, Settlement, answer_fits_form, is_expired, may_answer,
    server_kind,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{DeviceId, Timestamp};

use super::store::{FollowUp, SqliteApprovalStore, StoredApproval};
use crate::conversation::CONVERSATION_STOPS_AFTER;
use crate::db::Database;
use crate::identity::secrets::new_id;

/// Keeps the approvals and settles them.
///
/// Every settlement is stored first, with the steps it owes: settling the
/// Notifications item and starting a new turn. Each step is tried at once and
/// stays owed until it succeeds.
pub struct ApprovalService {
    store: SqliteApprovalStore,
    clock: Arc<dyn Clock>,
    items: Arc<dyn ApprovalItems>,
    turns: Arc<dyn ApprovalTurns>,
}

impl ApprovalService {
    /// A service over the database. A new one on the same database loses nothing.
    ///
    /// Keep one service per server process. A claim on an owed step that was
    /// held when the process stopped died with it, so starting frees every
    /// claim and the step runs again. The ports must already treat a repeated
    /// step as harmless.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        items: Arc<dyn ApprovalItems>,
        turns: Arc<dyn ApprovalTurns>,
    ) -> Result<Self, PortError> {
        let store = SqliteApprovalStore::new(db);
        store.release_all_claims()?;
        Ok(Self {
            store,
            clock,
            items,
            turns,
        })
    }

    /// Keep a request and post its item. Returns the approval's id.
    ///
    /// The request is kept with the kind the server uses, which may be
    /// stricter than the one stated. If posting the item fails, the approval
    /// stays pending with the posting owed, and the id is still returned: the
    /// recovery pass ([`Self::complete_owed_follow_ups`]) posts the item later.
    ///
    /// The caller says it has asked and ends the turn.
    pub async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError> {
        let request = ApprovalRequest {
            kind: server_kind(request.kind, request.touches_admin_matters),
            ..request
        };
        let approval_id = new_id();
        self.store
            .insert(&approval_id, &request, self.clock.now())?;
        self.try_owed_follow_ups(&approval_id).await;
        Ok(approval_id)
    }

    /// A person answers. Returns how it was settled.
    ///
    /// Refused when it is already settled, when the answerer may not answer, or
    /// when the answer does not fit the form. When the time has passed, it is
    /// settled as expired and the answer is refused.
    ///
    /// Once the settlement is stored this returns `Ok`, even when a follow-up
    /// (settling the item, starting the turn) failed: it stays owed and the
    /// recovery pass completes it. A retry of the answer is refused as already
    /// settled.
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
    /// The waiting tool is not run. Each approval is handled; a failure does
    /// not stop the others. Only reading the list can fail the whole call.
    pub async fn settle_expired(&self) -> Result<SettleReport, PortError> {
        let expired = self.store.list_pending_expired(self.clock.now())?;
        Ok(self.finish_all(expired, Settlement::Expired).await)
    }

    /// A conversation stopped. Its pending approvals run out without a word: the
    /// item is settled and no turn is started, since the conversation is over. A
    /// personal one counts as No, one for the household or an admin as expired.
    /// Each approval is handled; a failure does not stop the others. Only reading
    /// the list can fail the whole call.
    ///
    /// One that was asked less than [`CONVERSATION_STOPS_AFTER`] ago still waits: a
    /// turn that works long saves its entries only later, and the person gets their
    /// full time from the moment they were asked.
    pub async fn conversation_stopped(
        &self,
        conversation_id: &str,
    ) -> Result<SettleReport, PortError> {
        let mut report = SettleReport::default();
        let oldest = self.clock.now().0 - CONVERSATION_STOPS_AFTER.as_millis() as i64;
        for stored in self.store.list_pending_in_conversation(conversation_id)? {
            if stored.asked_at.0 >= oldest {
                continue;
            }
            let settlement = match stored.request.kind {
                ApprovalKind::Personal => Settlement::CountedAsNo,
                ApprovalKind::Household | ApprovalKind::Admin => Settlement::Expired,
            };
            let settled =
                self.store
                    .settle_silently(&stored.approval_id, &settlement, self.clock.now());
            match settled {
                Ok(()) => {
                    self.try_owed_follow_ups(&stored.approval_id).await;
                    report.settled.push(stored.approval_id);
                }
                Err(error) => report.failed.push((stored.approval_id, error)),
            }
        }
        Ok(report)
    }

    /// The conversation an approval that waits was asked in. `None` when it was
    /// asked by background work, is settled or is unknown.
    pub fn conversation_of_pending(&self, approval_id: &str) -> Result<Option<String>, PortError> {
        if !self.is_pending(approval_id)? {
            return Ok(None);
        }
        Ok(self
            .store
            .get(approval_id)?
            .and_then(|stored| match stored.request.origin {
                ApprovalOrigin::Conversation {
                    conversation_id, ..
                } => Some(conversation_id),
                ApprovalOrigin::Background => None,
            }))
    }

    /// Whether the approval exists and has no settlement yet.
    pub fn is_pending(&self, approval_id: &str) -> Result<bool, PortError> {
        Ok(self.store.get(approval_id)?.is_some()
            && self.store.settlement_of(approval_id)?.is_none())
    }

    /// When an approval was asked, pending or settled. None when it is unknown.
    pub fn asked_at(&self, approval_id: &str) -> Result<Option<Timestamp>, PortError> {
        Ok(self.store.get(approval_id)?.map(|stored| stored.asked_at))
    }

    /// The approvals that wait for an answer.
    pub fn pending(&self) -> Result<Vec<StoredApproval>, PortError> {
        self.store.list_pending()
    }

    /// Run every follow-up that is still owed, and carry on past failures.
    ///
    /// Run it at start-up after a restart and from a timer. The wiring is not
    /// built here. A step may run again after a crash, so the ports must treat
    /// a repeated post, settle or turn for the same approval id as harmless.
    /// Only reading the list of owed steps can fail the whole call.
    pub async fn complete_owed_follow_ups(&self) -> Result<FollowUpReport, PortError> {
        let owed = self.store.list_owed_follow_ups()?;
        let mut report = FollowUpReport::default();
        for (approval_id, follow_up) in owed {
            match self.run_follow_up(&approval_id, follow_up).await {
                Ok(true) => report.completed.push((approval_id, follow_up)),
                Ok(false) => {}
                Err(error) => report.failed.push((approval_id, follow_up, error)),
            }
        }
        Ok(report)
    }

    /// The turn after an approval has run, with its tool when it was approved.
    /// Only now is the step that starts the turn done. A tool that was halfway
    /// when the server stopped runs again after the restart.
    pub fn turn_finished(&self, approval_id: &str) -> Result<(), PortError> {
        self.store
            .remove_owed_follow_up(approval_id, FollowUp::StartTurn)
    }

    async fn finish_all(
        &self,
        approvals: Vec<StoredApproval>,
        settlement: Settlement,
    ) -> SettleReport {
        let mut report = SettleReport::default();
        for stored in &approvals {
            match self.finish(stored, settlement.clone(), None, None).await {
                Ok(()) => report.settled.push(stored.approval_id.clone()),
                Err(error) => report.failed.push((stored.approval_id.clone(), error)),
            }
        }
        report
    }

    /// Store the settlement with its owed follow-ups, then try them. Only a
    /// failed store write is an error: a failed follow-up stays owed.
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
        self.try_owed_follow_ups(&stored.approval_id).await;
        Ok(())
    }

    /// Try each step owed for this approval. A failed step stays owed.
    async fn try_owed_follow_ups(&self, approval_id: &str) {
        let Ok(owed) = self.store.list_owed_follow_ups() else {
            return;
        };
        for (owed_id, follow_up) in owed {
            if owed_id == approval_id {
                let _ = self.run_follow_up(approval_id, follow_up).await;
            }
        }
    }

    /// Do one owed step and remove its row once it succeeded. Returns false
    /// when the step was skipped: another worker holds it, or (for settling the
    /// item) the item is not posted yet. A failed step releases its claim.
    async fn run_follow_up(
        &self,
        approval_id: &str,
        follow_up: FollowUp,
    ) -> Result<bool, PortError> {
        if follow_up == FollowUp::SettleItem
            && self.store.is_owed(approval_id, FollowUp::PostItem)?
        {
            return Ok(false);
        }
        if !self
            .store
            .claim_owed_follow_up(approval_id, follow_up, self.clock.now())?
        {
            return Ok(false);
        }
        match self.do_follow_up(approval_id, follow_up).await {
            Ok(()) => {
                // The turn is only queued. Its step stays owed, and claimed so it
                // is not queued twice, until the turn calls `turn_finished`.
                // After a restart the claim is gone and the step runs again.
                if follow_up != FollowUp::StartTurn {
                    self.store.remove_owed_follow_up(approval_id, follow_up)?;
                }
                Ok(true)
            }
            Err(error) => {
                // A failed release is left for the restart, which frees every claim.
                let _ = self.store.release_owed_follow_up(approval_id, follow_up);
                Err(error)
            }
        }
    }

    async fn do_follow_up(&self, approval_id: &str, follow_up: FollowUp) -> Result<(), PortError> {
        let stored = self
            .store
            .get(approval_id)?
            .ok_or_else(|| PortError::not_found("no such approval"))?;
        match follow_up {
            FollowUp::PostItem => self.items.post(approval_id, &stored.request).await?,
            FollowUp::SettleItem => {
                let settlement = self.stored_settlement(approval_id)?;
                self.items.settle(approval_id, &settlement).await?;
            }
            FollowUp::StartTurn => {
                let settlement = self.stored_settlement(approval_id)?;
                self.turns
                    .start_turn(SettledApproval {
                        approval_id: approval_id.to_string(),
                        request: stored.request,
                        settlement,
                    })
                    .await?;
            }
        }
        Ok(())
    }

    fn stored_settlement(&self, approval_id: &str) -> Result<Settlement, PortError> {
        self.store
            .settlement_of(approval_id)?
            .ok_or_else(|| PortError::other("the approval has no settlement yet"))
    }
}

/// How a batch of settlements went.
#[derive(Debug, Default)]
pub struct SettleReport {
    /// The approvals whose settlement was stored.
    pub settled: Vec<String>,
    /// The approvals whose settlement could not be stored, with the error.
    pub failed: Vec<(String, PortError)>,
}

/// How a pass over the owed follow-ups went.
#[derive(Debug, Default)]
pub struct FollowUpReport {
    /// The steps that were done.
    pub completed: Vec<(String, FollowUp)>,
    /// The steps that failed and stay owed, with the error.
    pub failed: Vec<(String, FollowUp, PortError)>,
}
