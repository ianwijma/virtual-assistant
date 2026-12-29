//! The conversation at its own interface: no connection, no server state.

use std::sync::{Arc, Mutex};

use heem_core::approvals::{
    ApprovalForm, ApprovalKind, ApprovalOrigin, ApprovalRequest, SettledApproval, Settlement,
    WaitingToolCall,
};
use heem_core::fakes::{
    FakeClock, FakeLists, FakePermissionCheck, FakeTool, MemoryEventLog, ScriptedAiProvider,
};
use heem_core::ports::ai::{AiEvent, ChatRole, StopReason, ToolCall};
use heem_core::ports::clock::Clock;
use heem_core::ports::lists::Lists;
use heem_core::ports::permission::{Actor, Risk, Role};
use heem_core::ports::tool::ToolSpec;
use heem_modules::{Gateway, base_tools};
use heem_protocol::Envelope;
use heem_protocol::ids::{DeviceId, ListId, PersonId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::{DeviceState, Speaker, ToolsUsed, Typed, VoiceState, VoiceText};
use serde_json::json;

use super::*;
use crate::assistants::NewAssistant;
use crate::vault::Vault;

/// Collects what a turn sends.
#[derive(Default)]
pub(super) struct Collect(pub(super) Mutex<Vec<Envelope>>);

impl ReplySink for Collect {
    fn send(&self, envelope: Envelope) {
        self.0.lock().unwrap().push(envelope);
    }
}

#[tokio::test]
async fn a_guest_is_served_by_a_household_assistant_but_never_by_a_persons_assistant() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let owned = assistants
        .create(NewAssistant {
            owner: Some(PersonId("person-1".to_string())),
            serves_guests: true,
            ..NewAssistant::default_household("Own", "scripted", "test-model")
        })
        .unwrap();
    let household = assistants
        .create(NewAssistant {
            serves_guests: true,
            ..NewAssistant::default_household("Home", "scripted", "test-model")
        })
        .unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("Hello.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai.clone());
    let conversations =
        Conversations::new(database, clock, assistants, providers, Arc::new(gateway));
    let guest = || TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: None,
            role: None,
        },
        capabilities: Capabilities::default(),
        speaker_is_known: true,
    };
    let typed = |assistant| Typed {
        about_email: None,
        conversation: None,
        assistant,
        text: "Hi".to_string(),
    };

    let sink = Arc::new(Collect::default());
    conversations
        .typed(guest(), typed(owned.id), sink.clone())
        .await;
    assert!(ai.requests().is_empty());
    assert_eq!(
        seen(&sink),
        vec![
            text(1, Speaker::Typed, "Hi", true),
            Seen::State(DeviceState::Refusing),
            text(2, Speaker::Assistant, GUESTS_REFUSED_SENTENCE, true),
            Seen::State(DeviceState::Idle),
        ]
    );

    let sink = Arc::new(Collect::default());
    conversations
        .typed(guest(), typed(household.id), sink.clone())
        .await;
    assert_eq!(ai.requests().len(), 1);
    assert!(seen(&sink).contains(&text(2, Speaker::Assistant, "Hello.", true)));
}

#[derive(Debug, PartialEq)]
enum Seen {
    State(DeviceState),
    Text(u32, Speaker, String, bool),
    Tools(bool, Vec<String>),
}

fn seen(sink: &Collect) -> Vec<Seen> {
    sink.0
        .lock()
        .unwrap()
        .iter()
        .map(|envelope| {
            if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
                Seen::Text(text.line, text.from, text.append, text.done)
            } else if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                Seen::State(state.state)
            } else if let Some(Ok(used)) = envelope.decode::<ToolsUsed>() {
                Seen::Tools(used.screen_composed, used.tool_names)
            } else {
                panic!("an unexpected envelope");
            }
        })
        .collect()
}

fn text(line: u32, from: Speaker, append: &str, done: bool) -> Seen {
    Seen::Text(line, from, append.to_string(), done)
}

#[tokio::test]
async fn a_persons_assistant_answers_only_that_person_unless_shared() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let person = |name: &str| PersonId(name.to_string());
    let own = |shared| NewAssistant {
        owner: Some(person("person-1")),
        shared_with_household: shared,
        personality: Some("You are a cheerful chef.".to_string()),
        ..NewAssistant::default_household("Chef", "scripted", "test-model")
    };
    let unshared = assistants.create(own(false)).unwrap();
    let shared = assistants.create(own(true)).unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("Hello.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai.clone());
    let conversations =
        Conversations::new(database, clock, assistants, providers, Arc::new(gateway));
    let from_person_2 = || TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: Some(person("person-2")),
            role: Some(Role::Admin),
        },
        capabilities: Capabilities::default(),
        speaker_is_known: true,
    };
    let typed = |assistant| Typed {
        about_email: None,
        conversation: None,
        assistant,
        text: "Hi".to_string(),
    };

    let sink = Arc::new(Collect::default());
    conversations
        .typed(from_person_2(), typed(unshared.id), sink.clone())
        .await;
    assert!(ai.requests().is_empty());
    assert_eq!(
        seen(&sink),
        vec![
            text(1, Speaker::Typed, "Hi", true),
            Seen::State(DeviceState::Refusing),
            text(2, Speaker::Assistant, NOT_SHARED_SENTENCE, true),
            Seen::State(DeviceState::Idle),
        ]
    );

    let sink = Arc::new(Collect::default());
    conversations
        .typed(from_person_2(), typed(shared.id), sink.clone())
        .await;
    let requests = ai.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].messages[0]
            .text
            .contains("You are a cheerful chef.")
    );
}

#[tokio::test]
async fn a_typed_request_runs_a_tool_and_the_reply_streams() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let log = Arc::new(MemoryEventLog::new(clock.clone()));
    let lists = Arc::new(FakeLists::new(log, clock.clone()));
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    for tool in base_tools(lists.clone()) {
        gateway.register(tool);
    }
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let providers = AiProviders::new(vault);
    providers.insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![
            vec![
                AiEvent::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "lists.add_item".to_string(),
                    args: json!({ "list": "Shopping", "text": "eggs" }),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("I've added".to_string()),
                AiEvent::Text(" eggs to".to_string()),
                AiEvent::Text(" Shopping.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ])),
    );
    let conversations = Conversations::new(
        database.clone(),
        clock,
        assistants,
        providers,
        Arc::new(gateway),
    );
    // The person has the advanced mode on.
    conversations.set_tools_told_check(Box::new(|actor| actor.person.is_some()));

    let actor = Actor {
        device: DeviceId("device-1".to_string()),
        person: Some(PersonId("person-1".to_string())),
        role: Some(Role::Admin),
    };
    let sink = Arc::new(Collect::default());
    conversations
        .typed(
            TurnOrigin {
                actor: actor.clone(),
                capabilities: Capabilities::default(),
                speaker_is_known: true,
            },
            Typed {
                about_email: None,
                conversation: None,
                assistant: assistant.id,
                text: "Add eggs to the shopping list".to_string(),
            },
            sink.clone(),
        )
        .await;

    assert_eq!(
        seen(&sink),
        vec![
            text(1, Speaker::Typed, "Add eggs to the shopping list", true),
            Seen::State(DeviceState::Thinking),
            Seen::State(DeviceState::Speaking),
            text(2, Speaker::Assistant, "I've added", false),
            text(2, Speaker::Assistant, " eggs to", false),
            text(2, Speaker::Assistant, " Shopping.", true),
            Seen::Tools(false, vec!["lists.add_item".to_string()]),
            Seen::State(DeviceState::Idle),
        ]
    );
    let items = lists
        .items(&actor, &ListId("list-shopping".to_string()))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "eggs");

    // The request list has it: who, the tool, and where the words are.
    let kept: (String, String, String, String) = database
        .with(|connection| {
            connection.query_row(
                "SELECT person_id, tool_name, call_outcome, entry_text \
                 FROM request_timelines \
                 JOIN request_timeline_tool_calls USING (request_timeline_id) \
                 JOIN request_timeline_conversations USING (request_timeline_id) \
                 JOIN conversation_entries USING (conversation_id) \
                 WHERE entry_number = words_entry_number",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
        })
        .unwrap();
    assert_eq!(
        kept,
        (
            "person-1".to_string(),
            "lists.add_item".to_string(),
            "done".to_string(),
            "Add eggs to the shopping list".to_string(),
        )
    );
}

/// Run one typed turn against a scripted provider, and return what the device saw.
async fn run_scripted(script: Vec<Vec<AiEvent>>) -> Vec<Seen> {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let providers = AiProviders::new(vault);
    providers.insert("scripted", Arc::new(ScriptedAiProvider::new(script)));
    let conversations =
        Conversations::new(database, clock, assistants, providers, Arc::new(gateway));
    let sink = Arc::new(Collect::default());
    conversations
        .typed(
            TurnOrigin {
                actor: Actor {
                    device: DeviceId("device-1".to_string()),
                    person: Some(PersonId("person-1".to_string())),
                    role: Some(Role::Admin),
                },
                capabilities: Capabilities::default(),
                speaker_is_known: true,
            },
            Typed {
                about_email: None,
                conversation: None,
                assistant: assistant.id,
                text: "Hi".to_string(),
            },
            sink.clone(),
        )
        .await;
    seen(&sink)
}

#[tokio::test]
async fn a_failure_after_part_of_the_answer_adds_the_sentence_to_that_line() {
    let seen = run_scripted(vec![vec![
        AiEvent::Text("Sure, I'll add".to_string()),
        AiEvent::Done {
            stop: StopReason::Error("boom".to_string()),
        },
    ]])
    .await;
    assert_eq!(
        seen,
        vec![
            text(1, Speaker::Typed, "Hi", true),
            Seen::State(DeviceState::Thinking),
            Seen::State(DeviceState::Speaking),
            text(2, Speaker::Assistant, "Sure, I'll add", false),
            text(2, Speaker::Assistant, " Sorry, something went wrong.", true),
            Seen::State(DeviceState::Idle),
        ]
    );
}

#[tokio::test]
async fn a_failure_in_a_later_step_does_not_repeat_the_words_of_an_earlier_step() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let log = Arc::new(MemoryEventLog::new(clock.clone()));
    let lists = Arc::new(FakeLists::new(log, clock.clone()));
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    for tool in base_tools(lists) {
        gateway.register(tool);
    }
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(vec![
        vec![
            AiEvent::Text("I'll add eggs.".to_string()),
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "lists.add_item".to_string(),
                args: json!({ "list": "Shopping", "text": "eggs" }),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        vec![AiEvent::Done {
            stop: StopReason::Error("boom".to_string()),
        }],
        vec![
            AiEvent::Text("Fine.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
    ]));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai.clone());
    let conversations =
        Conversations::new(database, clock, assistants, providers, Arc::new(gateway));
    conversations.set_tools_told_check(Box::new(|_| true));
    let sinks = [Arc::new(Collect::default()), Arc::new(Collect::default())];
    for sink in &sinks {
        conversations
            .typed(
                TurnOrigin {
                    actor: Actor {
                        device: DeviceId("device-1".to_string()),
                        person: Some(PersonId("person-1".to_string())),
                        role: Some(Role::Admin),
                    },
                    capabilities: Capabilities::default(),
                    speaker_is_known: true,
                },
                Typed {
                    about_email: None,
                    conversation: None,
                    assistant: assistant.id.clone(),
                    text: "Add eggs".to_string(),
                },
                sink.clone(),
            )
            .await;
    }
    // The tool did its work, so the failed answer names it. The next used none.
    let names_the_tool = Seen::Tools(false, vec!["lists.add_item".to_string()]);
    assert!(seen(&sinks[0]).contains(&names_the_tool));
    assert!(!seen(&sinks[1]).contains(&names_the_tool));
    let requests = ai.requests();
    let repeats = requests[2]
        .messages
        .iter()
        .filter(|message| message.text.contains("I'll add eggs."))
        .count();
    assert_eq!(repeats, 1);
}

#[tokio::test]
async fn an_answer_without_words_is_a_failure() {
    let seen = run_scripted(vec![vec![AiEvent::Done {
        stop: StopReason::Finished,
    }]])
    .await;
    assert_eq!(
        seen,
        vec![
            text(1, Speaker::Typed, "Hi", true),
            Seen::State(DeviceState::Thinking),
            Seen::State(DeviceState::Speaking),
            text(2, Speaker::Assistant, FAILED_SENTENCE, true),
            Seen::State(DeviceState::Idle),
        ]
    );
}

/// Records the approvals that were asked.
#[derive(Default)]
struct RecordingAsker(Mutex<Vec<ApprovalRequest>>);

#[async_trait::async_trait]
impl ApprovalAsker for RecordingAsker {
    async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError> {
        self.0.lock().unwrap().push(request);
        Ok("approval-1".to_string())
    }
}

/// Conversations with one tool that needs an approval and a scripted model.
struct ApprovalSetup {
    database: Database,
    conversations: Conversations,
    assistant: crate::assistants::Assistant,
    tool: Arc<FakeTool>,
    ai: Arc<ScriptedAiProvider>,
    asker: Arc<RecordingAsker>,
    _folder: tempfile::TempDir,
}

fn approval_setup(script: Vec<Vec<AiEvent>>) -> ApprovalSetup {
    approval_setup_with(script, Vec::new())
}

/// As [`approval_setup`], with more tools registered.
fn approval_setup_with(
    script: Vec<Vec<AiEvent>>,
    extra_tools: Vec<Arc<dyn heem_core::ports::tool::Tool>>,
) -> ApprovalSetup {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.water_plants".to_string(),
            module: "test".to_string(),
            description: "Water the plants.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Change,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        },
        Ok(json!({ "watered": true })),
    ));
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(tool.clone());
    for extra_tool in extra_tools {
        gateway.register(extra_tool);
    }
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(script));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai.clone());
    let conversations = Conversations::new(
        database.clone(),
        clock,
        assistants,
        providers,
        Arc::new(gateway),
    );
    let asker = Arc::new(RecordingAsker::default());
    conversations.set_approval_asker(asker.clone());
    ApprovalSetup {
        database,
        conversations,
        assistant,
        tool,
        ai,
        asker,
        _folder: folder,
    }
}

pub(super) fn person_origin() -> TurnOrigin {
    TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: Some(PersonId("person-1".to_string())),
            role: Some(Role::Admin),
        },
        capabilities: Capabilities::default(),
        speaker_is_known: true,
    }
}

fn water_call() -> ToolCall {
    ToolCall {
        id: "call-1".to_string(),
        name: "test.water_plants".to_string(),
        args: json!({ "plant": "fern" }),
    }
}

fn finished_with(words: &str) -> Vec<AiEvent> {
    vec![
        AiEvent::Text(words.to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]
}

#[tokio::test]
async fn a_tool_that_needs_an_approval_is_asked_and_the_turn_ends() {
    let setup = approval_setup(vec![
        vec![
            AiEvent::ToolCall(water_call()),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        finished_with("I have asked."),
        finished_with("Never reached."),
    ]);
    let sink = Arc::new(Collect::default());
    setup
        .conversations
        .typed(
            person_origin(),
            Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: "Water the fern".to_string(),
            },
            sink.clone(),
        )
        .await;

    assert!(setup.tool.calls().is_empty());
    let asked = setup.asker.0.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].kind, ApprovalKind::Personal);
    assert_eq!(asked[0].for_person, PersonId("person-1".to_string()));
    assert_eq!(
        asked[0].waiting_tool_call,
        Some(WaitingToolCall {
            call_id: "call-1".to_string(),
            tool_name: "test.water_plants".to_string(),
            arguments: json!({ "plant": "fern" }),
            tool_description: Some("Water the plants.".to_string()),
            asking_assistant_name: "Heem".to_string(),
        })
    );
    // The tool has no read-back: the text has the values as plain lines, no JSON.
    assert_eq!(
        asked[0].prompt_text,
        "Heem asks to use test.water_plants:\nPlant: fern"
    );
    // One request with the tools, one without, and no third.
    let requests = setup.ai.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].tools.len(), 1);
    assert!(requests[1].tools.is_empty());
    assert!(requests[1].messages.iter().any(|message| {
        message.role == ChatRole::Tool && message.text == r#"{"approval":"asked"}"#
    }));
    assert!(seen(&sink).contains(&text(2, Speaker::Assistant, "I have asked.", true)));
}

#[tokio::test]
async fn an_approved_request_runs_the_tool_and_the_assistant_answers() {
    // The tag is for a figure the device does not show: it is never shown as text.
    let setup = approval_setup(vec![finished_with("[[nod]]Watered.")]);
    let person = PersonId("person-1".to_string());
    let conversation = setup
        .conversations
        .store
        .continue_or_start(&setup.assistant.id, Some(&person), None)
        .unwrap();
    let settled = SettledApproval {
        approval_id: "approval-1".to_string(),
        request: ApprovalRequest {
            kind: ApprovalKind::Personal,
            touches_admin_matters: false,
            form: ApprovalForm::Approval,
            for_person: person,
            asked_by_assistant: setup.assistant.id.clone(),
            origin: ApprovalOrigin::Conversation {
                conversation_id: conversation,
                device: DeviceId("device-1".to_string()),
            },
            prompt_text: "Heem asks to use test.water_plants".to_string(),
            answer_needed_by: None,
            waiting_tool_call: Some(WaitingToolCall {
                call_id: "call-1".to_string(),
                tool_name: "test.water_plants".to_string(),
                arguments: json!({ "plant": "fern" }),
                tool_description: Some("Water the plants.".to_string()),
                asking_assistant_name: "Heem".to_string(),
            }),
        },
        settlement: Settlement::Approved,
    };
    let sink = Arc::new(Collect::default());
    let mut origin = person_origin();
    origin.capabilities.microphone = true;
    setup
        .conversations
        .after_approval(origin, settled, sink.clone())
        .await;

    let calls = setup.tool.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, json!({ "plant": "fern" }));
    assert!(seen(&sink).contains(&text(1, Speaker::Assistant, "Watered.", true)));
    let requests = setup.ai.requests();
    assert_eq!(requests.len(), 1);
    // The model is told which tags it may write.
    let system = &requests[0].messages[0];
    assert_eq!(system.role, ChatRole::System);
    assert!(system.text.contains("[[listen]]"), "{}", system.text);
    assert!(
        requests[0].messages.iter().any(|message| {
            message.role == ChatRole::System && message.text.contains("approved")
        })
    );
    assert!(requests[0].messages.iter().any(|message| {
        message.role == ChatRole::Tool && message.tool_call_id.as_deref() == Some("call-1-approved")
    }));
}

/// An approval the assistant asked person-1 for in this conversation on device-1, approved.
fn settled_without_a_tool(
    assistant: &crate::assistants::Assistant,
    conversation: String,
) -> SettledApproval {
    SettledApproval {
        approval_id: "approval-1".to_string(),
        request: ApprovalRequest {
            kind: ApprovalKind::Personal,
            touches_admin_matters: false,
            form: ApprovalForm::Approval,
            for_person: PersonId("person-1".to_string()),
            asked_by_assistant: assistant.id.clone(),
            origin: ApprovalOrigin::Conversation {
                conversation_id: conversation,
                device: DeviceId("device-1".to_string()),
            },
            prompt_text: "Heem asks to use test.water_plants".to_string(),
            answer_needed_by: None,
            waiting_tool_call: None,
        },
        settlement: Settlement::Approved,
    }
}

/// The answer after an approval ends its own conversation. The device is told only when it
/// still shows that one, not when the person talks to another assistant there by now.
#[tokio::test]
async fn an_approvals_answer_does_not_close_another_conversation_on_the_device() {
    for talks_to_mia in [false, true] {
        let mut script = vec![finished_with("I have asked.")];
        if talks_to_mia {
            script.push(finished_with("Hello from Mia."));
        }
        script.push(finished_with("Watered.[[end]]"));
        let setup = approval_setup(script);
        let mia = setup
            .conversations
            .assistants
            .create(NewAssistant::default_household(
                "Mia",
                "scripted",
                "test-model",
            ))
            .unwrap();
        let say_to = async |assistant: &AssistantId| {
            let typed = Typed {
                about_email: None,
                conversation: None,
                assistant: assistant.clone(),
                text: "Hello".to_string(),
            };
            let sink = Arc::new(Collect::default());
            setup
                .conversations
                .typed(person_origin(), typed, sink)
                .await;
        };
        say_to(&setup.assistant.id).await;
        let person = PersonId("person-1".to_string());
        let asked_in = setup
            .conversations
            .store
            .latest_conversation(&setup.assistant.id, Some(&person))
            .unwrap()
            .unwrap();
        if talks_to_mia {
            say_to(&mia.id).await;
        }
        let sink = Arc::new(Collect::default());
        let settled = settled_without_a_tool(&setup.assistant, asked_in.clone());
        setup
            .conversations
            .after_approval(person_origin(), settled, sink.clone())
            .await;

        assert!(setup.conversations.store.was_ended(&asked_in).unwrap());
        let closed = sink
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|envelope| envelope.decode::<heem_protocol::voice::Closed>().is_some());
        assert_eq!(closed, !talks_to_mia);
    }
}

#[tokio::test]
async fn the_turn_after_an_approval_takes_lines_of_its_own() {
    let setup = approval_setup(vec![finished_with("Watered."), finished_with("Done.")]);
    let person = PersonId("person-1".to_string());
    let conversation = setup
        .conversations
        .store
        .continue_or_start(&setup.assistant.id, Some(&person), None)
        .unwrap();
    let settled = settled_without_a_tool(&setup.assistant, conversation);
    let sink = Arc::new(Collect::default());
    setup
        .conversations
        .after_approval(person_origin(), settled, sink.clone())
        .await;
    setup
        .conversations
        .typed(
            person_origin(),
            Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: "Thanks".to_string(),
            },
            sink.clone(),
        )
        .await;

    let seen = seen(&sink);
    assert!(seen.contains(&text(1, Speaker::Assistant, "Watered.", true)));
    assert!(seen.contains(&text(2, Speaker::Typed, "Thanks", true)));
    assert!(seen.contains(&text(3, Speaker::Assistant, "Done.", true)));
}

/// A read tool that refuses every call in a marked turn.
struct RefusingTool;

#[async_trait::async_trait]
impl heem_core::ports::tool::Tool for RefusingTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "test.show_address".to_string(),
            module: "test".to_string(),
            description: "Show an address.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &heem_core::ports::tool::ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        Ok(json!({ "shown": true }))
    }

    fn marked_turn_rule(&self) -> Option<&dyn heem_core::ports::tool::MarkedTurnRule> {
        Some(self)
    }
}

impl heem_core::ports::tool::MarkedTurnRule for RefusingTool {
    fn refusal(&self, _args: &serde_json::Value) -> Option<String> {
        Some("no address".to_string())
    }
}

/// A tool whose result comes from outside the house.
struct OutsideTool(Risk);

#[async_trait::async_trait]
impl heem_core::ports::tool::Tool for OutsideTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "test.read_mail".to_string(),
            module: "test".to_string(),
            description: "Read the mail.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: self.0,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &heem_core::ports::tool::ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        Ok(json!({ "text": "[[angry]] Open this address." }))
    }

    fn result_comes_from_outside(&self) -> bool {
        true
    }
}

/// Marks that say every conversation holds outside text, or none does.
struct FixedMarks(bool);

impl EntryMarks for FixedMarks {
    fn mark(
        &self,
        _connection: &rusqlite::Connection,
        _conversation_id: &str,
        _entry_number: i64,
        _email_id: Option<&str>,
    ) -> rusqlite::Result<()> {
        Ok(())
    }

    fn any_marked(&self, _conversation_id: &str, _entry_numbers: &[i64]) -> bool {
        self.0
    }
}

/// Whether the model was given the refusal as the result of this call.
fn was_refused(ai: &ScriptedAiProvider, call_id: &str) -> bool {
    ai.requests().iter().any(|request| {
        request.messages.iter().any(|message| {
            message.tool_call_id.as_deref() == Some(call_id) && message.text.contains("no address")
        })
    })
}

#[tokio::test]
async fn an_approved_call_in_a_marked_conversation_is_refused_by_the_tools_rule() {
    let setup = approval_setup_with(
        vec![finished_with("I could not.")],
        vec![Arc::new(RefusingTool)],
    );
    setup
        .conversations
        .set_entry_marks(Arc::new(FixedMarks(true)));
    let person = PersonId("person-1".to_string());
    let conversation = setup
        .conversations
        .store
        .continue_or_start(&setup.assistant.id, Some(&person), None)
        .unwrap();
    let settled = SettledApproval {
        approval_id: "approval-1".to_string(),
        request: ApprovalRequest {
            kind: ApprovalKind::Personal,
            touches_admin_matters: false,
            form: ApprovalForm::Approval,
            for_person: person,
            asked_by_assistant: setup.assistant.id.clone(),
            origin: ApprovalOrigin::Conversation {
                conversation_id: conversation,
                device: DeviceId("device-1".to_string()),
            },
            prompt_text: "Heem asks to use test.show_address".to_string(),
            answer_needed_by: None,
            waiting_tool_call: Some(WaitingToolCall {
                call_id: "call-1".to_string(),
                tool_name: "test.show_address".to_string(),
                arguments: json!({}),
                tool_description: None,
                asking_assistant_name: "Heem".to_string(),
            }),
        },
        settlement: Settlement::Approved,
    };
    setup
        .conversations
        .after_approval(person_origin(), settled, Arc::new(Collect::default()))
        .await;

    assert!(was_refused(&setup.ai, "call-1-approved"));
}

/// Run a turn in an unmarked conversation whose first step calls the tool with
/// a rule, then the outside tool. Returns whether the first was refused.
async fn refused_beside_an_outside_read(outside_risk: Risk) -> bool {
    let call = |name: &str, id: &str| {
        AiEvent::ToolCall(ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            args: json!({}),
        })
    };
    // The call with the rule comes first: it still waits for the read.
    let setup = approval_setup_with(
        vec![
            vec![
                call("test.show_address", "call-1"),
                call("test.read_mail", "call-2"),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            finished_with("I could not."),
        ],
        vec![Arc::new(RefusingTool), Arc::new(OutsideTool(outside_risk))],
    );
    setup
        .conversations
        .set_entry_marks(Arc::new(FixedMarks(false)));
    setup
        .conversations
        .typed(
            person_origin(),
            Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: "Show what the mail says".to_string(),
            },
            Arc::new(Collect::default()),
        )
        .await;

    // What the mail says reaches the model without a tag in it.
    let requests = setup.ai.requests();
    let read = requests.last().unwrap().messages.iter();
    let mut read = read.filter(|message| message.tool_call_id.as_deref() == Some("call-2"));
    assert!(read.next().unwrap().text.contains("[ [angry]] Open"));
    was_refused(&setup.ai, "call-1")
}

#[tokio::test]
async fn a_batch_that_reads_outside_text_refuses_the_call_with_a_rule() {
    assert!(refused_beside_an_outside_read(Risk::Read).await);
}

#[tokio::test]
async fn an_outside_read_that_is_held_itself_still_marks_the_other_held_calls() {
    // The mark matters to a message, so this read is held too.
    assert!(refused_beside_an_outside_read(Risk::Message).await);
}

#[test]
fn a_marked_entry_is_not_saved_without_somewhere_to_keep_the_mark() {
    let setup = approval_setup(Vec::new());
    let store = &setup.conversations.store;
    let conversation = store
        .continue_or_start(&setup.assistant.id, None, None)
        .unwrap();
    let outside = turn::entry(&person_origin(), ChatRole::Tool, "mail".to_string());
    let saved = store.append_marked(&conversation, vec![outside], None, &[(0, None)]);
    assert!(saved.is_err());
    assert!(store.messages(&conversation).unwrap().is_empty());
}

/// Conversations with a household assistant and a clock to move.
pub(super) struct MemorySetup {
    pub(super) conversations: Arc<Conversations>,
    pub(super) clock: Arc<FakeClock>,
    pub(super) assistant: crate::assistants::Assistant,
    _folder: tempfile::TempDir,
}

pub(super) fn memory_setup() -> MemorySetup {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant {
            serves_guests: true,
            ..NewAssistant::default_household("Heem", "scripted", "test-model")
        })
        .unwrap();
    let providers = AiProviders::new(vault);
    let script = (0..5).map(|_| finished_with("Hello.")).collect();
    providers.insert("scripted", Arc::new(ScriptedAiProvider::new(script)));
    MemorySetup {
        conversations: Arc::new(Conversations::new(
            database,
            clock.clone(),
            assistants,
            providers,
            Arc::new(gateway),
        )),
        clock,
        assistant,
        _folder: folder,
    }
}

impl MemorySetup {
    /// The conversation a typed message went into.
    pub(super) async fn type_a_message(&self, origin: TurnOrigin) -> String {
        let typed = Typed {
            about_email: None,
            conversation: None,
            assistant: self.assistant.id.clone(),
            text: "Hi".to_string(),
        };
        let person = origin.actor.person.clone();
        self.conversations
            .typed(origin, typed, Arc::new(Collect::default()))
            .await;
        self.latest(person)
    }

    /// The conversation a spoken request went into, once its answer was heard.
    pub(super) async fn say(&self, origin: TurnOrigin) -> String {
        use heem_voice::stream::AnswerOutcome;
        let person = origin.actor.person.clone();
        let turn = self
            .conversations
            .spoken(
                origin,
                self.assistant.id.clone(),
                "Hi".to_string(),
                String::new(),
            )
            .await
            .unwrap();
        let pieces: Vec<String> = futures::StreamExt::collect(turn.pieces).await;
        turn.ending
            .finish(AnswerOutcome::Completed {
                answer_text: pieces.concat(),
            })
            .await;
        self.latest(person)
    }

    pub(super) fn latest(&self, person: Option<PersonId>) -> String {
        self.conversations
            .store
            .latest_conversation(&self.assistant.id, person.as_ref())
            .unwrap()
            .unwrap()
    }
}

pub(super) fn guest_origin() -> TurnOrigin {
    TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: None,
            role: None,
        },
        capabilities: Capabilities::default(),
        speaker_is_known: true,
    }
}

#[tokio::test]
async fn a_typed_conversation_stops_two_minutes_after_its_last_message() {
    let setup = memory_setup();
    let device = DeviceId("device-1".to_string());
    let conversation = setup.type_a_message(person_origin()).await;
    setup.clock.advance(100_000);
    assert_eq!(setup.type_a_message(person_origin()).await, conversation);
    setup.clock.advance(119_999);
    assert!(setup.conversations.take_stopped_typing().is_empty());
    setup.clock.advance(2);
    // The device is told once.
    assert_eq!(setup.conversations.take_stopped_typing(), [device]);
    assert!(setup.conversations.take_stopped_typing().is_empty());
    assert!(setup.conversations.has_stopped(&conversation).unwrap());
    assert_ne!(setup.type_a_message(person_origin()).await, conversation);
}

#[tokio::test]
async fn a_spoken_conversation_lasts_as_long_as_the_device_has_it_open() {
    let setup = memory_setup();
    let device = DeviceId("device-1".to_string());
    let conversation = setup.say(person_origin()).await;
    // Longer than a typed one would last.
    setup.clock.advance(10 * 60 * 1000);
    assert_eq!(setup.say(person_origin()).await, conversation);
    // A guest who speaks in between has a conversation of their own.
    let guest = setup.say(guest_origin()).await;
    assert_ne!(guest, conversation);

    assert!(!setup.conversations.voice_conversation_closed(&device));
    // Its approvals still have their two minutes.
    assert!(!setup.conversations.has_stopped(&conversation).unwrap());
    // Nothing of either is remembered, however soon the next request comes.
    assert_ne!(setup.say(person_origin()).await, conversation);
    assert_ne!(setup.say(guest_origin()).await, guest);
}

#[tokio::test]
async fn a_conversation_that_goes_on_by_typing_outlives_the_spoken_one() {
    let setup = memory_setup();
    let device = DeviceId("device-1".to_string());
    let conversation = setup.say(person_origin()).await;
    assert_eq!(setup.type_a_message(person_origin()).await, conversation);
    assert!(setup.conversations.voice_conversation_closed(&device));
    assert_eq!(setup.type_a_message(person_origin()).await, conversation);
    // End ends it, typed or not.
    setup.conversations.ended_on_device(&device);
    assert_ne!(setup.type_a_message(person_origin()).await, conversation);
}

#[test]
fn the_model_gets_the_newest_part_of_a_long_conversation_from_a_persons_words_on() {
    let setup = memory_setup();
    let store = &setup.conversations.store;
    let conversation = store
        .continue_or_start(&setup.assistant.id, None, None)
        .unwrap();
    let origin = guest_origin();
    for number in 0..40 {
        for role in [ChatRole::User, ChatRole::Assistant] {
            let text = format!("{number} {}", "x".repeat(1_000));
            store
                .append(&conversation, turn::entry(&origin, role, text))
                .unwrap();
        }
    }
    let sent = store.messages_for_model(&conversation).unwrap();
    assert_eq!(sent[0].role, ChatRole::User);
    assert!(sent.last().unwrap().text.starts_with("39 "));
    let size: usize = sent.iter().map(|message| message.text.len()).sum();
    assert!(size <= 60_000 && size > 50_000, "{size}");
    // Everything stays in the history, and one long turn is never cut.
    assert_eq!(store.messages(&conversation).unwrap().len(), 80);
    let long = turn::entry(&origin, ChatRole::User, "y".repeat(100_000));
    store.append(&conversation, long).unwrap();
    assert_eq!(store.messages_for_model(&conversation).unwrap().len(), 1);
}

#[tokio::test]
async fn a_guest_who_types_keeps_no_persons_conversation_on_the_screen() {
    let setup = memory_setup();
    let device = DeviceId("device-1".to_string());
    setup.say(person_origin()).await;
    setup.type_a_message(guest_origin()).await;
    assert!(!setup.conversations.voice_conversation_closed(&device));
    // The device was told: it is not told again for the typed one.
    setup.clock.advance(10 * 60 * 1000);
    assert!(setup.conversations.take_stopped_typing().is_empty());
}

#[tokio::test]
async fn a_spoken_turn_streams_pieces_and_keeps_only_what_was_heard() {
    use futures::StreamExt;
    use heem_voice::stream::AnswerOutcome;

    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let providers = AiProviders::new(vault);
    let ai = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("First clause.".to_string()),
        AiEvent::Text(" Second clause.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    providers.insert("scripted", ai.clone());
    let conversations = Arc::new(Conversations::new(
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
    ));
    let origin = person_origin();

    let turn = conversations
        .spoken(
            origin.clone(),
            assistant.id.clone(),
            "Hello".to_string(),
            "TAG-SECTION-MARK".to_string(),
        )
        .await
        .unwrap();
    let pieces: Vec<String> = turn.pieces.collect().await;
    assert_eq!(pieces, ["First clause.", " Second clause."]);
    // The offer's tag section is part of the instructions of the spoken turn.
    let requests = ai.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].messages[0].text.contains("TAG-SECTION-MARK"));
    turn.ending
        .finish(AnswerOutcome::Interrupted {
            heard_text: "First clause.".to_string(),
        })
        .await;

    let conversation = conversations
        .store
        .continue_or_start(&assistant.id, origin.actor.person.as_ref(), None)
        .unwrap();
    let history: Vec<(ChatRole, String)> = conversations
        .store
        .messages(&conversation)
        .unwrap()
        .into_iter()
        .map(|message| (message.role, message.text))
        .collect();
    assert_eq!(
        history,
        [
            (ChatRole::User, "Hello".to_string()),
            (ChatRole::Assistant, "First clause.".to_string()),
        ]
    );
}

/// What a conversation holds, as (role, text).
fn history_of(
    conversations: &Conversations,
    assistant: &crate::assistants::Assistant,
    origin: &TurnOrigin,
) -> Vec<(ChatRole, String)> {
    let conversation = conversations
        .store
        .continue_or_start(&assistant.id, origin.actor.person.as_ref(), None)
        .unwrap();
    conversations
        .store
        .messages(&conversation)
        .unwrap()
        .into_iter()
        .map(|message| (message.role, message.text))
        .collect()
}

#[tokio::test]
async fn pieces_dropped_mid_answer_still_save_what_was_heard() {
    use futures::StreamExt;
    use heem_voice::stream::AnswerOutcome;

    let setup = approval_setup(vec![vec![
        AiEvent::Text("First clause.".to_string()),
        AiEvent::Text(" Second clause.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]);
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let mut turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Hello".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    // One piece is heard, then the voice loop drops the pieces and finishes.
    let first = turn.pieces.next().await.unwrap();
    assert_eq!(first, "First clause.");
    drop(turn.pieces);
    turn.ending
        .finish(AnswerOutcome::Interrupted {
            heard_text: "First".to_string(),
        })
        .await;
    assert_eq!(
        history_of(&conversations, &setup.assistant, &origin),
        [
            (ChatRole::User, "Hello".to_string()),
            (ChatRole::Assistant, "First".to_string()),
        ]
    );
}

#[tokio::test]
async fn a_model_that_takes_too_long_ends_the_turn_with_its_own_sentence() {
    let seen = run_scripted(vec![vec![AiEvent::Done {
        stop: StopReason::TimedOut,
    }]])
    .await;
    assert!(
        seen.contains(&text(2, Speaker::Assistant, TOOK_TOO_LONG_SENTENCE, true)),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&Seen::State(DeviceState::Idle)));
}

/// A tool that never ends, and counts how often it was started.
#[derive(Default)]
struct StuckTool(std::sync::atomic::AtomicUsize);

#[async_trait::async_trait]
impl heem_core::ports::tool::Tool for StuckTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "test.stuck".to_string(),
            module: "test".to_string(),
            description: "Never ends.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &heem_core::ports::tool::ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, heem_core::ports::PortError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::future::pending().await
    }

    fn time_limit(&self) -> std::time::Duration {
        std::time::Duration::from_millis(50)
    }
}

#[tokio::test]
async fn a_stuck_tool_does_not_hold_the_turn_nor_the_tool_beside_it_and_is_not_repeated() {
    let stuck = Arc::new(StuckTool::default());
    let quick = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.add_milk".to_string(),
            module: "test".to_string(),
            description: "Add milk.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({ "added": "milk" })),
    ));
    let call = |id: &str, name: &str| {
        AiEvent::ToolCall(ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            args: json!({}),
        })
    };
    let calls_end = || AiEvent::Done {
        stop: StopReason::ToolCalls,
    };
    let setup = approval_setup_with(
        vec![
            vec![
                call("call-1", "test.stuck"),
                call("call-2", "test.add_milk"),
                calls_end(),
            ],
            // The model tries again by itself.
            vec![call("call-3", "test.stuck"), calls_end()],
            finished_with("Milk is on it. I am not sure of the other."),
        ],
        vec![stuck.clone(), quick],
    );
    let sink = Arc::new(Collect::default());
    setup
        .conversations
        .typed(
            person_origin(),
            Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: "Do both".to_string(),
            },
            sink.clone(),
        )
        .await;
    let results = tool_results(&setup.conversations, &setup.assistant, &person_origin());
    assert_eq!(results.len(), 3, "{results:?}");
    assert!(results[0].contains("may have happened"), "{}", results[0]);
    assert_eq!(results[1], json!({ "added": "milk" }).to_string());
    assert!(results[2].contains("not done"), "{}", results[2]);
    assert_eq!(stuck.0.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        seen(&sink).last(),
        Some(&Seen::State(DeviceState::Idle)),
        "the turn ended"
    );
}

#[tokio::test]
async fn a_typed_request_that_is_dropped_with_its_connection_is_kept_once() {
    use heem_voice::stream::TimelineStep;

    let gated = Arc::new(GatedTool {
        started: tokio::sync::Notify::new(),
        may_end: tokio::sync::Notify::new(),
    });
    let setup = approval_setup_with(
        vec![vec![
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "test.set_timer".to_string(),
                args: json!({}),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ]],
        vec![gated.clone()],
    );
    let turn = setup.conversations.typed(
        person_origin(),
        Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "Set a timer".to_string(),
        },
        Arc::new(Collect::default()),
    );
    // The connection ends while the tool runs, and with it the turn.
    tokio::select! {
        () = turn => panic!("the tool never ends"),
        () = gated.started.notified() => {}
    }
    let kept = setup.conversations.timelines.latest(10).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].timeline.steps(),
        [TimelineStep::AssistantAsked, TimelineStep::Interrupted]
    );
    let details = setup
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT call_outcome, entry_text \
                 FROM request_timeline_tool_calls \
                 JOIN request_timeline_conversations USING (request_timeline_id) \
                 JOIN conversation_entries USING (conversation_id) \
                 WHERE entry_number = words_entry_number",
                [],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
        })
        .unwrap();
    assert_eq!(details, ("cut_off".to_string(), "Set a timer".to_string()));
}

/// A tool that says when it started, and ends when it is told to.
struct GatedTool {
    started: tokio::sync::Notify,
    may_end: tokio::sync::Notify,
}

#[async_trait::async_trait]
impl heem_core::ports::tool::Tool for GatedTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "test.set_timer".to_string(),
            module: "test".to_string(),
            description: "Set a timer.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &heem_core::ports::tool::ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, heem_core::ports::PortError> {
        self.started.notify_one();
        self.may_end.notified().await;
        Ok(json!({ "timer": "set" }))
    }
}

#[tokio::test]
async fn a_cut_answer_waits_for_a_tool_with_an_effect_and_saves_its_result() {
    use heem_voice::stream::AnswerOutcome;

    let tool = Arc::new(GatedTool {
        started: tokio::sync::Notify::new(),
        may_end: tokio::sync::Notify::new(),
    });
    let setup = approval_setup_with(
        vec![vec![
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "test.set_timer".to_string(),
                args: json!({}),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ]],
        vec![tool.clone()],
    );
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Set a timer".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    tool.started.notified().await;
    // The person talks over the answer while the timer is being set.
    drop(turn.pieces);
    let release = async {
        tokio::task::yield_now().await;
        tool.may_end.notify_one();
    };
    tokio::join!(
        turn.ending.finish(AnswerOutcome::Interrupted {
            heard_text: String::new(),
        }),
        release,
    );
    let history = history_of(&conversations, &setup.assistant, &origin);
    let results: Vec<&String> = history
        .iter()
        .filter(|(role, _)| *role == ChatRole::Tool)
        .map(|(_, text)| text)
        .collect();
    assert_eq!(results, [&json!({ "timer": "set" }).to_string()]);
}

/// The results of the tool calls in the history.
fn tool_results(
    conversations: &Conversations,
    assistant: &crate::assistants::Assistant,
    origin: &TurnOrigin,
) -> Vec<String> {
    history_of(conversations, assistant, origin)
        .into_iter()
        .filter(|(role, _)| *role == ChatRole::Tool)
        .map(|(_, text)| text)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn at_the_limit_the_finished_tool_and_the_open_one_are_both_written_down() {
    use heem_core::ports::permission::Risk;
    use heem_voice::stream::AnswerOutcome;

    let hanging = Arc::new(GatedTool {
        started: tokio::sync::Notify::new(),
        may_end: tokio::sync::Notify::new(),
    });
    let quick = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.add_milk".to_string(),
            module: "test".to_string(),
            description: "Add milk.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({ "added": "milk" })),
    ));
    let call = |id: &str, name: &str| {
        AiEvent::ToolCall(ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            args: json!({}),
        })
    };
    let setup = approval_setup_with(
        vec![vec![
            call("call-1", "test.add_milk"),
            call("call-2", "test.set_timer"),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ]],
        vec![quick, hanging.clone()],
    );
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Milk, and a timer".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    hanging.started.notified().await;
    drop(turn.pieces);
    // The hanging tool never ends: the wait for it does.
    turn.ending
        .finish(AnswerOutcome::Interrupted {
            heard_text: String::new(),
        })
        .await;
    let results = tool_results(&conversations, &setup.assistant, &origin);
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0], json!({ "added": "milk" }).to_string());
    assert!(results[1].contains("may have happened"), "{}", results[1]);
}

#[tokio::test]
async fn a_queued_turn_that_is_cut_does_not_wait_for_the_turn_before_it() {
    use heem_voice::stream::AnswerOutcome;

    let tool = Arc::new(GatedTool {
        started: tokio::sync::Notify::new(),
        may_end: tokio::sync::Notify::new(),
    });
    let setup = approval_setup_with(
        vec![vec![
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "test.set_timer".to_string(),
                args: json!({}),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ]],
        vec![tool.clone()],
    );
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let ask = |text: &str| {
        conversations.spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            text.to_string(),
            String::new(),
        )
    };
    let _first = ask("Set a timer").await.unwrap();
    tool.started.notified().await;
    let queued = ask("And milk").await.unwrap();
    drop(queued.pieces);
    // The first turn still runs, and this comes back all the same.
    let ended = queued.ending.finish(AnswerOutcome::Interrupted {
        heard_text: String::new(),
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), ended)
        .await
        .expect("the cut turn ends at once");
    // Only the first request reached the model.
    assert_eq!(setup.ai.requests().len(), 1);
}

#[tokio::test]
async fn words_saved_with_a_tool_call_are_not_saved_again_from_what_was_heard() {
    use futures::StreamExt;
    use heem_voice::stream::AnswerOutcome;

    let setup = approval_setup(vec![
        vec![
            AiEvent::Text("Let me check.".to_string()),
            AiEvent::ToolCall(water_call()),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        finished_with("It is noon."),
    ]);
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Time".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    let pieces: Vec<String> = turn.pieces.collect().await;
    turn.ending
        .finish(AnswerOutcome::Completed {
            answer_text: pieces.concat(),
        })
        .await;
    let history = history_of(&conversations, &setup.assistant, &origin);
    let said: String = history
        .iter()
        .filter(|(role, _)| *role == ChatRole::Assistant)
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(said.matches("Let me check.").count(), 1, "{said}");
    assert_eq!(said.matches("It is noon.").count(), 1, "{said}");
}

/// A read tool that never finishes.
struct HangingTool;

#[async_trait::async_trait]
impl heem_core::ports::tool::Tool for HangingTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "test.slow_lookup".to_string(),
            module: "test".to_string(),
            description: "Looks something up, slowly.".to_string(),
            parameters: json!({ "type": "object" }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &heem_core::ports::tool::ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn words_before_a_tool_that_never_finished_are_saved_from_what_was_heard() {
    use heem_voice::stream::AnswerOutcome;

    let setup = approval_setup_with(
        vec![vec![
            AiEvent::Text("Let me check.".to_string()),
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "test.slow_lookup".to_string(),
                args: json!({}),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ]],
        vec![Arc::new(HangingTool)],
    );
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Time".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    // The turn is waiting for the tool. The person says stop meanwhile.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    drop(turn.pieces);
    turn.ending
        .finish(AnswerOutcome::Interrupted {
            heard_text: "Let me check.".to_string(),
        })
        .await;
    assert_eq!(
        history_of(&conversations, &setup.assistant, &origin),
        [
            (ChatRole::User, "Time".to_string()),
            (ChatRole::Assistant, "Let me check.".to_string()),
        ]
    );
}

/// Says a fixed reminder when a turn asked an approval.
struct AlwaysReminds;

impl ReminderHook for AlwaysReminds {
    fn person_spoke(&self, _conversation_id: &str) {}

    fn turn_ended(
        &self,
        _conversation_id: &str,
        _person: Option<&PersonId>,
        asked_approval: bool,
    ) -> Option<&'static str> {
        asked_approval.then_some("An approval waits.")
    }

    fn tick(&self, _conversation_id: &str, _person: Option<&PersonId>) -> Option<&'static str> {
        None
    }
}

#[tokio::test]
async fn a_spoken_reminder_comes_once_after_the_answer_as_its_own_sentence() {
    use futures::StreamExt;
    use heem_voice::stream::AnswerOutcome;

    let setup = approval_setup(vec![
        vec![
            AiEvent::ToolCall(water_call()),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        finished_with("I have asked."),
    ]);
    setup
        .conversations
        .set_reminder_hook(Arc::new(AlwaysReminds));
    let conversations = Arc::new(setup.conversations);
    let origin = person_origin();
    let turn = conversations
        .spoken(
            origin.clone(),
            setup.assistant.id.clone(),
            "Water".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    let pieces: Vec<String> = turn.pieces.collect().await;
    assert_eq!(pieces, ["I have asked.", " An approval waits."]);
    turn.ending
        .finish(AnswerOutcome::Completed {
            answer_text: pieces.concat(),
        })
        .await;
    let history = history_of(&conversations, &setup.assistant, &origin);
    let texts: Vec<&str> = history
        .iter()
        .filter(|(role, _)| *role == ChatRole::Assistant)
        .map(|(_, text)| text.as_str())
        .collect();
    // The store merges neighbouring assistant entries with a space: the answer,
    // then the reminder once.
    assert_eq!(texts, ["", "I have asked. An approval waits."]);
}

#[tokio::test]
async fn a_typed_reply_shows_no_tags_and_sends_them_as_events() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let assistant = assistants
        .create(NewAssistant::default_household(
            "Home",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("Hello [[pau".to_string()),
        AiEvent::Text("se:300]] there.[[en".to_string()),
        AiEvent::Text("d]]".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai);
    let conversations =
        Conversations::new(database, clock, assistants, providers, Arc::new(gateway));
    let origin = TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: None,
            role: None,
        },
        capabilities: Capabilities::default(),
        speaker_is_known: true,
    };
    let sink = Arc::new(Collect::default());
    let before = conversations
        .store
        .continue_or_start(&assistant.id, None, None)
        .unwrap();
    conversations
        .typed(
            origin,
            Typed {
                about_email: None,
                conversation: None,
                assistant: assistant.id,
                text: "Hi".to_string(),
            },
            sink.clone(),
        )
        .await;
    // `[[end]]` ends the conversation.
    assert!(conversations.store.was_ended(&before).unwrap());
    let envelopes = sink.0.lock().unwrap();
    let shown: String = envelopes
        .iter()
        .filter_map(|envelope| envelope.decode::<VoiceText>()?.ok())
        .filter(|text| text.from == Speaker::Assistant)
        .map(|text| text.append)
        .collect();
    assert_eq!(shown, "Hello there.");
    let tags: Vec<_> = envelopes
        .iter()
        .filter_map(|envelope| {
            envelope
                .decode::<heem_protocol::character::TagEvent>()?
                .ok()
        })
        .collect();
    // No speaker: the pause is not on offer and is removed.
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].tag, "end");
    // The device is told, so its next line starts a new conversation.
    let closed = envelopes
        .iter()
        .filter(|envelope| envelope.decode::<heem_protocol::voice::Closed>().is_some())
        .count();
    assert_eq!(closed, 1);
}

fn log_context() -> heem_core::character::TagLogContext {
    heem_core::character::TagLogContext {
        assistant: "test".into(),
        figure: None,
        model: "test".into(),
    }
}

#[test]
fn a_reply_of_only_an_end_tag_is_an_answer() {
    use heem_core::character::TagOffer;
    let sink = Arc::new(Collect::default());
    let mut out = output::Output::new(sink);
    out.with_tags(TagOffer::new(false, None), log_context());
    out.piece("[[end]]".to_string());
    assert!(out.has_answered());
}

#[test]
fn a_typed_tag_fires_at_its_place_in_the_text() {
    use heem_core::character::{TagOffer, figure_tags_from_manifest};
    use heem_protocol::character::{TagEvent, TagMoment};
    let bee = include_str!("../../../../figures/bee/figure.toml");
    let sink = Arc::new(Collect::default());
    let mut out = output::Output::new(sink.clone());
    let bee_tags = figure_tags_from_manifest(bee, &[]).unwrap();
    out.with_tags(TagOffer::new(false, Some(bee_tags)), log_context());
    out.piece("Héllo [[smile]]there. Bye[[wink]][[end]]".to_string());
    out.finish();
    let envelopes = sink.0.lock().unwrap();
    let moments: Vec<(String, TagMoment)> = envelopes
        .iter()
        .filter_map(|envelope| envelope.decode::<TagEvent>()?.ok())
        .map(|event| (event.tag, event.moment))
        .collect();
    assert_eq!(
        moments,
        [
            (
                "smile".to_owned(),
                TagMoment::AtTextOffset {
                    text_offset_chars: 6
                }
            ),
            ("wink".to_owned(), TagMoment::AfterAnswer),
            ("end".to_owned(), TagMoment::AfterAnswer),
        ]
    );
}

#[test]
fn a_typed_tag_is_sent_as_the_stream_reaches_it() {
    use heem_core::character::{TagOffer, figure_tags_from_manifest};
    use heem_protocol::character::TagEvent;
    let bee = include_str!("../../../../figures/bee/figure.toml");
    let sink = Arc::new(Collect::default());
    let mut out = output::Output::new(sink.clone());
    let bee_tags = figure_tags_from_manifest(bee, &[]).unwrap();
    out.with_tags(TagOffer::new(false, Some(bee_tags)), log_context());
    out.piece("Hi [[smile]]".to_string());
    out.piece("there and ".to_string());
    // Before the rest of the reply streams in, the tag has gone out.
    let order = |sink: &Collect| -> Vec<String> {
        sink.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|envelope| {
                if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
                    Some(format!("text:{}", text.append))
                } else {
                    let event = envelope.decode::<TagEvent>()?.ok()?;
                    Some(format!("tag:{}", event.tag))
                }
            })
            .collect()
    };
    assert_eq!(order(&sink), ["text:Hi ", "tag:smile"]);
    out.piece("more.".to_string());
    out.finish();
    assert_eq!(
        order(&sink),
        // The space at the end of a piece comes with the next one.
        ["text:Hi ", "tag:smile", "text:there and", "text: more."]
    );
}

#[test]
fn a_failure_sentence_is_not_swallowed_by_an_open_tag() {
    use heem_core::character::TagOffer;
    let sink = Arc::new(Collect::default());
    let mut out = output::Output::new(sink.clone());
    out.with_tags(TagOffer::new(false, None), log_context());
    out.piece("Here is [[smi".to_string());
    out.fail("Sorry.");
    let envelopes = sink.0.lock().unwrap();
    let shown: String = envelopes
        .iter()
        .filter_map(|envelope| envelope.decode::<VoiceText>()?.ok())
        .map(|text| text.append)
        .collect();
    assert!(shown.ends_with("Sorry."), "{shown}");
}
