//! The conversation at its own interface: no connection, no server state.

use std::sync::{Arc, Mutex};

use heem_core::fakes::{
    FakeClock, FakeLists, FakePermissionCheck, MemoryEventLog, ScriptedAiProvider,
};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::clock::Clock;
use heem_core::ports::lists::Lists;
use heem_core::ports::permission::{Actor, Role};
use heem_modules::{Gateway, base_tools};
use heem_protocol::Envelope;
use heem_protocol::ids::{DeviceId, ListId, PersonId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use serde_json::json;

use super::*;
use crate::assistants::NewAssistant;
use crate::vault::Vault;

/// Collects what a turn sends.
#[derive(Default)]
struct Collect(Mutex<Vec<Envelope>>);

impl ReplySink for Collect {
    fn send(&self, envelope: Envelope) {
        self.0.lock().unwrap().push(envelope);
    }
}

/// Maps persons to roles. A person that is not listed is unknown.
struct FakeRoles(Vec<(PersonId, Role)>);

impl PersonRoles for FakeRoles {
    fn role_of(&self, person: &PersonId) -> Result<Option<Role>, PortError> {
        Ok(self
            .0
            .iter()
            .find(|(id, _)| id == person)
            .map(|(_, role)| *role))
    }
}

fn roles(listed: &[(&str, Role)]) -> Arc<dyn PersonRoles> {
    Arc::new(FakeRoles(
        listed
            .iter()
            .map(|(name, role)| (PersonId(name.to_string()), *role))
            .collect(),
    ))
}

#[tokio::test]
async fn a_guest_is_served_by_a_persons_assistant_only_when_the_owner_is_an_admin() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(folder.path().join("test.db")).unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
    let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
    let own = |owner: &str| NewAssistant {
        owner: Some(PersonId(owner.to_string())),
        serves_guests: true,
        ..NewAssistant::default_household("Own", "scripted", "test-model")
    };
    let members = assistants.create(own("member")).unwrap();
    let admins = assistants.create(own("admin")).unwrap();
    let ai = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("Hello.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    let providers = AiProviders::new(vault);
    providers.insert("scripted", ai.clone());
    let conversations = Conversations::new(
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
        roles(&[("member", Role::Member), ("admin", Role::Admin)]),
    );
    let guest = || TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: None,
            role: None,
        },
        capabilities: Capabilities::default(),
    };
    let typed = |assistant| Typed {
        assistant,
        text: "Hi".to_string(),
    };

    let sink = Arc::new(Collect::default());
    conversations
        .typed(guest(), typed(members.id), sink.clone())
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
        .typed(guest(), typed(admins.id), sink.clone())
        .await;
    assert_eq!(ai.requests().len(), 1);
    assert!(seen(&sink).contains(&text(2, Speaker::Assistant, "Hello.", true)));
}

#[derive(Debug, PartialEq)]
enum Seen {
    State(DeviceState),
    Text(u32, Speaker, String, bool),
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
    let conversations = Conversations::new(
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
        roles(&[]),
    );
    let from_person_2 = || TurnOrigin {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: Some(person("person-2")),
            role: Some(Role::Admin),
        },
        capabilities: Capabilities::default(),
    };
    let typed = |assistant| Typed {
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
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
        roles(&[]),
    );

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
            },
            Typed {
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
            Seen::State(DeviceState::Idle),
        ]
    );
    let items = lists
        .items(&actor, &ListId("list-shopping".to_string()))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "eggs");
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
    let conversations = Conversations::new(
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
        roles(&[]),
    );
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
            },
            Typed {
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
    let conversations = Conversations::new(
        database,
        clock,
        assistants,
        providers,
        Arc::new(gateway),
        roles(&[]),
    );
    for _ in 0..2 {
        conversations
            .typed(
                TurnOrigin {
                    actor: Actor {
                        device: DeviceId("device-1".to_string()),
                        person: Some(PersonId("person-1".to_string())),
                        role: Some(Role::Admin),
                    },
                    capabilities: Capabilities::default(),
                },
                Typed {
                    assistant: assistant.id.clone(),
                    text: "Add eggs".to_string(),
                },
                Arc::new(Collect::default()),
            )
            .await;
    }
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
