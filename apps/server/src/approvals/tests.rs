//! The approval service against fake items, a fake turn and a fake clock.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::approvals::{
    Answerer, ApprovalAnswer, ApprovalForm, ApprovalKind, ApprovalOrigin, ApprovalRequest,
    FakeApprovalItems, FakeApprovalTurns, Settlement, WaitingToolCall,
};
use heem_core::fakes::{FakeClock, FakeTool};
use heem_core::ports::PortErrorKind;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolSpec};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use serde_json::json;

use super::ApprovalService;
use crate::db::Database;

const START: i64 = 1_000_000;

struct Setup {
    db: Database,
    clock: Arc<FakeClock>,
    items: Arc<FakeApprovalItems>,
    turns: Arc<FakeApprovalTurns>,
    tool: Arc<FakeTool>,
    service: ApprovalService,
}

fn setup() -> Setup {
    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(START)));
    let items = Arc::new(FakeApprovalItems::new());
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "lists.clear".to_string(),
            module: "lists".to_string(),
            description: "Clear a list.".to_string(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({"cleared": true})),
    ));
    let tools: Vec<Arc<dyn Tool>> = vec![tool.clone()];
    let turns = Arc::new(FakeApprovalTurns::with_tools(tools));
    let service =
        ApprovalService::new(db.clone(), clock.clone(), items.clone(), turns.clone()).unwrap();
    Setup {
        db,
        clock,
        items,
        turns,
        tool,
        service,
    }
}

fn person(name: &str) -> PersonId {
    PersonId(name.to_string())
}

fn answerer(name: &str, is_admin: bool) -> Answerer {
    Answerer {
        person: Some(person(name)),
        is_admin,
        on_household_device: false,
    }
}

fn request(kind: ApprovalKind) -> ApprovalRequest {
    ApprovalRequest {
        kind,
        touches_admin_matters: false,
        form: ApprovalForm::Approval,
        for_person: person("anna"),
        asked_by_assistant: AssistantId("assistant".to_string()),
        origin: ApprovalOrigin::Conversation {
            conversation_id: "talk-1".to_string(),
            device: DeviceId("phone".to_string()),
        },
        prompt_text: "May I clear the shopping list?".to_string(),
        answer_needed_by: None,
        waiting_tool_call: Some(WaitingToolCall {
            call_id: "call-1".to_string(),
            tool_name: "lists.clear".to_string(),
            arguments: json!({"list": "shopping"}),
        }),
    }
}

fn phone() -> DeviceId {
    DeviceId("phone".to_string())
}

#[test]
fn tool_waits_until_a_fake_person_answers() {
    let s = setup();
    let id = block_on(s.service.ask(request(ApprovalKind::Personal))).unwrap();
    assert_eq!(s.tool.calls().len(), 0);
    assert_eq!(s.service.pending().unwrap().len(), 1);
    assert_eq!(s.items.posted().len(), 1);

    let settlement =
        block_on(
            s.service
                .answer(&id, &answerer("anna", false), &phone(), ApprovalAnswer::Yes),
        )
        .unwrap();

    assert_eq!(settlement, Settlement::Approved);
    let calls = s.tool.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, json!({"list": "shopping"}));
    assert_eq!(s.items.settled(), vec![(id, Settlement::Approved)]);
    assert!(s.service.pending().unwrap().is_empty());
}

#[test]
fn unanswered_approval_is_settled_as_expired() {
    let s = setup();
    let mut asked = request(ApprovalKind::Household);
    asked.answer_needed_by = Some(Timestamp(START + 60_000));
    let id = block_on(s.service.ask(asked)).unwrap();

    assert!(
        block_on(s.service.settle_expired())
            .unwrap()
            .settled
            .is_empty()
    );
    s.clock.advance(61_000);
    let report = block_on(s.service.settle_expired()).unwrap();
    assert_eq!(report.settled, vec![id.clone()]);
    assert!(report.failed.is_empty());

    assert_eq!(s.tool.calls().len(), 0);
    assert_eq!(s.items.settled(), vec![(id.clone(), Settlement::Expired)]);
    assert_eq!(s.turns.started().len(), 1);
    assert!(s.service.pending().unwrap().is_empty());
    let late =
        block_on(
            s.service
                .answer(&id, &answerer("anna", false), &phone(), ApprovalAnswer::Yes),
        )
        .unwrap_err();
    assert_eq!(late.kind, PortErrorKind::Refused);
    assert_eq!(s.tool.calls().len(), 0);
}

#[test]
fn pending_approval_survives_a_restart() {
    let s = setup();
    let mut asked = request(ApprovalKind::Personal);
    asked.answer_needed_by = Some(Timestamp(START + 60_000));
    let id = block_on(s.service.ask(asked)).unwrap();

    let restarted = ApprovalService::new(
        s.db.clone(),
        s.clock.clone(),
        s.items.clone(),
        s.turns.clone(),
    )
    .unwrap();
    let pending = restarted.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].approval_id, id);
    assert_eq!(
        pending[0].request.answer_needed_by,
        Some(Timestamp(START + 60_000))
    );
    let call = pending[0].request.waiting_tool_call.as_ref().unwrap();
    assert_eq!(call.tool_name, "lists.clear");
    assert_eq!(call.arguments, json!({"list": "shopping"}));
}

#[test]
fn only_the_right_person_may_answer() {
    let s = setup();
    let personal = block_on(s.service.ask(request(ApprovalKind::Personal))).unwrap();
    let refused = block_on(s.service.answer(
        &personal,
        &answerer("bo", true),
        &phone(),
        ApprovalAnswer::Yes,
    ))
    .unwrap_err();
    assert_eq!(refused.kind, PortErrorKind::Refused);

    let mut admin_matter = request(ApprovalKind::Household);
    admin_matter.touches_admin_matters = true;
    let admin = block_on(s.service.ask(admin_matter)).unwrap();
    assert_eq!(s.items.posted()[1].1.kind, ApprovalKind::Admin);
    let refused = block_on(s.service.answer(
        &admin,
        &answerer("anna", false),
        &phone(),
        ApprovalAnswer::Yes,
    ))
    .unwrap_err();
    assert_eq!(refused.kind, PortErrorKind::Refused);
    assert_eq!(s.tool.calls().len(), 0);
    assert_eq!(s.service.pending().unwrap().len(), 2);
}

#[test]
fn ignored_personal_approval_counts_as_no_when_conversation_stops() {
    let s = setup();
    let personal = block_on(s.service.ask(request(ApprovalKind::Personal))).unwrap();
    let household = block_on(s.service.ask(request(ApprovalKind::Household))).unwrap();

    let report = block_on(s.service.conversation_stopped("talk-1")).unwrap();

    assert_eq!(report.settled, vec![personal.clone()]);
    assert!(report.failed.is_empty());
    assert_eq!(s.items.settled(), vec![(personal, Settlement::CountedAsNo)]);
    // Counted as No is silent: no turn is started.
    assert!(s.turns.started().is_empty());
    assert_eq!(s.tool.calls().len(), 0);
    let pending = s.service.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].approval_id, household);
}

#[test]
fn owed_follow_up_is_completed_after_a_failure() {
    let s = setup();
    let id = block_on(s.service.ask(request(ApprovalKind::Personal))).unwrap();
    s.turns.fail_next_call();

    let settlement =
        block_on(
            s.service
                .answer(&id, &answerer("anna", false), &phone(), ApprovalAnswer::Yes),
        )
        .unwrap();

    assert_eq!(settlement, Settlement::Approved);
    assert_eq!(s.tool.calls().len(), 0);

    let restarted = ApprovalService::new(
        s.db.clone(),
        s.clock.clone(),
        s.items.clone(),
        s.turns.clone(),
    )
    .unwrap();
    let report = block_on(restarted.complete_owed_follow_ups()).unwrap();

    assert_eq!(report.completed.len(), 1);
    assert!(report.failed.is_empty());
    assert_eq!(s.tool.calls().len(), 1);
    assert_eq!(s.items.settled(), vec![(id, Settlement::Approved)]);
    let still_owed: i64 =
        s.db.with(|connection| {
            connection.query_row("SELECT COUNT(*) FROM approval_owed_follow_ups", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
    assert_eq!(still_owed, 0);
}

#[test]
fn two_concurrent_passes_start_the_turn_once() {
    let s = setup();
    let id = block_on(s.service.ask(request(ApprovalKind::Personal))).unwrap();
    s.turns.fail_next_call();
    block_on(
        s.service
            .answer(&id, &answerer("anna", false), &phone(), ApprovalAnswer::Yes),
    )
    .unwrap();
    assert_eq!(s.tool.calls().len(), 0);

    let (first, second) = block_on(async {
        futures::join!(
            s.service.complete_owed_follow_ups(),
            s.service.complete_owed_follow_ups()
        )
    });

    assert_eq!(
        first.unwrap().completed.len() + second.unwrap().completed.len(),
        1
    );
    assert_eq!(s.tool.calls().len(), 1);
    assert_eq!(s.turns.started().len(), 1);
    let still_owed: i64 =
        s.db.with(|connection| {
            connection.query_row("SELECT COUNT(*) FROM approval_owed_follow_ups", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
    assert_eq!(still_owed, 0);
}
