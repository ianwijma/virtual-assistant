//! The approval service against fake items, a fake turn and a fake clock.

use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use heem_core::approvals::{
    Answerer, ApprovalAnswer, ApprovalForm, ApprovalItems, ApprovalKind, ApprovalOrigin,
    ApprovalRequest, ApprovalTurns, SettledApproval, Settlement, WaitingToolCall,
};
use heem_core::fakes::{FakeClock, FakeTool};
use heem_core::ports::permission::{Actor, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::session::Capabilities;
use serde_json::json;

use super::ApprovalService;
use crate::db::Database;

const START: i64 = 1_000_000;

/// A future that is pending once, then ready.
struct YieldOnce(bool);

impl std::future::Future for YieldOnce {
    type Output = ();

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            std::task::Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    }
}

/// A posted item: the approval id and the request, with the kind the server used.
type PostedItem = (String, ApprovalRequest);

/// An [`ApprovalItems`] that records what was posted and settled.
#[derive(Default)]
struct FakeApprovalItems {
    posted: Mutex<Vec<PostedItem>>,
    settled: Mutex<Vec<(String, Settlement)>>,
}

impl FakeApprovalItems {
    fn new() -> Self {
        Self::default()
    }

    fn posted(&self) -> Vec<PostedItem> {
        self.posted.lock().unwrap().clone()
    }

    fn settled(&self) -> Vec<(String, Settlement)> {
        self.settled.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl ApprovalItems for FakeApprovalItems {
    async fn post(&self, approval_id: &str, request: &ApprovalRequest) -> Result<(), PortError> {
        self.posted
            .lock()
            .unwrap()
            .push((approval_id.to_string(), request.clone()));
        Ok(())
    }

    async fn settle(&self, approval_id: &str, settlement: &Settlement) -> Result<(), PortError> {
        self.settled
            .lock()
            .unwrap()
            .push((approval_id.to_string(), settlement.clone()));
        Ok(())
    }
}

/// An [`ApprovalTurns`] that records the settled approvals.
///
/// When tools are given, it stands in for the new turn: an approved approval
/// runs its waiting tool with the stored arguments.
#[derive(Default)]
struct FakeApprovalTurns {
    tools: Vec<Arc<dyn Tool>>,
    started: Mutex<Vec<SettledApproval>>,
    fail_next_call: Mutex<bool>,
}

impl FakeApprovalTurns {
    /// A fake that also runs the waiting tool, found by name among `tools`.
    fn with_tools(tools: Vec<Arc<dyn Tool>>) -> Self {
        Self {
            tools,
            started: Mutex::new(Vec::new()),
            fail_next_call: Mutex::new(false),
        }
    }

    /// Make the next `start_turn` fail once, without recording or running anything.
    fn fail_next_call(&self) {
        *self.fail_next_call.lock().unwrap() = true;
    }

    fn started(&self) -> Vec<SettledApproval> {
        self.started.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl ApprovalTurns for FakeApprovalTurns {
    async fn start_turn(&self, settled: SettledApproval) -> Result<(), PortError> {
        if std::mem::take(&mut *self.fail_next_call.lock().unwrap()) {
            return Err(PortError::unavailable("the turn could not be started"));
        }
        // Give other tasks a turn before this one records and runs the tool.
        YieldOnce(false).await;
        self.started.lock().unwrap().push(settled.clone());
        if settled.settlement.runs_tool()
            && let Some(call) = &settled.request.waiting_tool_call
            && let Some(tool) = self
                .tools
                .iter()
                .find(|tool| tool.spec().name == call.tool_name)
        {
            let device = match &settled.request.origin {
                ApprovalOrigin::Conversation { device, .. } => device.clone(),
                ApprovalOrigin::Background => DeviceId(String::new()),
            };
            let ctx = ToolContext {
                actor: Actor {
                    device,
                    person: Some(settled.request.for_person.clone()),
                    role: None,
                },
                assistant: settled.request.asked_by_assistant.clone(),
                capabilities: Capabilities::default(),
            };
            tool.call(&ctx, call.arguments.clone()).await?;
        }
        Ok(())
    }
}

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
            tool_description: Some("Clear a list.".to_string()),
            asking_assistant_name: "Juno".to_string(),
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
fn ignored_approvals_of_every_kind_run_out_when_the_conversation_stops() {
    let s = setup();
    let ask = |request| block_on(s.service.ask(request)).unwrap();
    let personal = ask(request(ApprovalKind::Personal));
    let household = ask(request(ApprovalKind::Household));
    let admin = ask(request(ApprovalKind::Admin));
    let background = ask(ApprovalRequest {
        origin: ApprovalOrigin::Background,
        ..request(ApprovalKind::Admin)
    });
    let conversation = |id: &str| s.service.conversation_of_pending(id).unwrap();
    assert_eq!(conversation(&household).as_deref(), Some("talk-1"));
    assert_eq!(conversation(&background), None);

    // Asked by a turn that saved nothing for long: each keeps its two minutes.
    s.clock.advance(120_000);
    let report = block_on(s.service.conversation_stopped("talk-1")).unwrap();
    assert!(report.settled.is_empty());

    s.clock.advance(1);
    let report = block_on(s.service.conversation_stopped("talk-1")).unwrap();

    assert!(report.failed.is_empty());
    assert_eq!(report.settled.len(), 3);
    let settled = s.items.settled();
    assert_eq!(settled.len(), 3);
    assert!(settled.contains(&(personal, Settlement::CountedAsNo)));
    assert!(settled.contains(&(household.clone(), Settlement::Expired)));
    assert!(settled.contains(&(admin, Settlement::Expired)));
    // The conversation is over: no turn is started.
    assert!(s.turns.started().is_empty());
    assert_eq!(s.tool.calls().len(), 0);
    assert_eq!(conversation(&household), None);
    let late = block_on(s.service.answer(
        &household,
        &answerer("anna", true),
        &phone(),
        ApprovalAnswer::Yes,
    ))
    .unwrap_err();
    assert_eq!(late.kind, PortErrorKind::Refused);
    let pending = s.service.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].approval_id, background);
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
    assert_eq!(s.items.settled(), vec![(id.clone(), Settlement::Approved)]);
    // The step that starts the turn stays until the turn has run the tool.
    assert_eq!(owed_count(&s), 1);
    restarted.turn_finished(&id).unwrap();
    assert_eq!(owed_count(&s), 0);
}

fn owed_count(s: &Setup) -> i64 {
    s.db.with(|connection| {
        connection.query_row("SELECT COUNT(*) FROM approval_owed_follow_ups", [], |row| {
            row.get(0)
        })
    })
    .unwrap()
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
    s.service.turn_finished(&id).unwrap();
    assert_eq!(owed_count(&s), 0);
}
