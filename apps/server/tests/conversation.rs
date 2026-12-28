//! The typed conversation, end to end: a device types, the assistant calls a tool
//! and answers, and the reply streams back.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest, ChatRole, StopReason, ToolCall};
use heem_core::ports::lists::Lists;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::conversations::{
    ChosenConversation, ConversationEntered, ConversationLines, ConversationRead,
    ConversationsList, ConversationsPage,
};
use heem_protocol::email::{AboutEmail, EmailReference, EmailSummarise, EmailWordsPurpose};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{ConversationId, ListId};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{Assistant, NewAssistant};
use serde_json::json;
use tokio::sync::Notify;

/// What the device saw of one turn, in order.
#[derive(Debug, PartialEq)]
enum Seen {
    State(DeviceState),
    Text(u32, Speaker, String, bool),
}

struct Setup {
    server: RunningServer,
    client: TestClient,
    granted: Granted,
    assistant: Assistant,
    provider: Arc<ScriptedAiProvider>,
    _folder: tempfile::TempDir,
    _sink: SmtpSink,
}

/// A server with a signed-in admin device, the default assistant and a scripted model.
async fn setup(turns: Vec<Vec<AiEvent>>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let granted = client.sign_in_personal(&sink, "admin@example.org").await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(turns));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider.clone());
    Setup {
        server,
        client,
        granted,
        assistant,
        provider,
        _folder: folder,
        _sink: sink,
    }
}

/// Type a text and collect what comes back until the device is idle again. Each
/// envelope is its own message, and none answers the typed message.
async fn type_and_wait(setup: &mut Setup, text: &str) -> Vec<Seen> {
    setup
        .client
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: text.to_string(),
        })
        .await;
    let mut seen = Vec::new();
    loop {
        let envelope: Envelope = setup.client.next_envelope().await.expect("still connected");
        if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
            assert_eq!(envelope.re, None);
            seen.push(Seen::Text(text.line, text.from, text.append, text.done));
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
            assert_eq!(envelope.re, None);
            seen.push(Seen::State(state.state));
            if state.state == DeviceState::Idle {
                return seen;
            }
        }
    }
}

#[tokio::test]
async fn an_email_that_is_gone_is_answered_and_starts_no_turn() {
    let mut setup = setup(Vec::new()).await;
    let email = EmailReference::Email {
        email_id: "no-such-email".into(),
    };
    let assistant = setup.assistant.id.clone();
    setup
        .client
        .send(&EmailSummarise {
            assistant: assistant.clone(),
            email: email.clone(),
        })
        .await;
    setup
        .client
        .send(&Typed {
            assistant,
            text: "Who sent it?".into(),
            about_email: Some(AboutEmail {
                email,
                purpose: EmailWordsPurpose::Question,
            }),
            conversation: None,
        })
        .await;
    let mut answered = 0;
    while answered < 2 {
        let envelope = setup.client.next_envelope().await.expect("still connected");
        // No line and no state comes first: no turn started.
        assert!(!envelope.kind.starts_with("voice."), "{}", envelope.kind);
        if envelope.kind == "email.email" {
            assert_eq!(envelope.body["email"], serde_json::Value::Null);
            answered += 1;
        }
    }
    assert!(setup.provider.requests().is_empty());
}

fn text(line: u32, from: Speaker, append: &str, done: bool) -> Seen {
    Seen::Text(line, from, append.to_string(), done)
}

fn tool_call() -> AiEvent {
    AiEvent::ToolCall(ToolCall {
        id: "call-1".to_string(),
        name: "lists.add_item".to_string(),
        args: json!({ "list": "Shopping", "text": "eggs" }),
    })
}

fn done(stop: StopReason) -> AiEvent {
    AiEvent::Done { stop }
}

fn say(piece: &str) -> AiEvent {
    AiEvent::Text(piece.to_string())
}

#[tokio::test]
async fn a_person_reads_a_kept_conversation_and_cannot_choose_one_that_is_not_theirs() {
    let mut setup = setup(vec![vec![say("Hello."), done(StopReason::Finished)]]).await;
    type_and_wait(&mut setup, "Hi").await;
    let page: ConversationsPage = setup.client.ask(&ConversationsList { after: None }).await;
    assert_eq!(page.conversations.len(), 1, "{page:?}");
    let conversation_id = page.conversations[0].conversation_id.clone();
    let read = |conversation_id| ConversationRead {
        conversation_id,
        before_line: None,
    };
    let kept: ConversationLines = setup.client.ask(&read(conversation_id)).await;
    let words: Vec<_> = kept
        .lines
        .iter()
        .map(|line| (line.line, line.from, line.line_text.as_str()))
        .collect();
    assert_eq!(
        words,
        [(1, Speaker::Typed, "Hi"), (2, Speaker::Assistant, "Hello.")]
    );

    let missing = ConversationId("no-such-conversation".to_string());
    let denied: PermissionDenied = setup.client.ask(&read(missing.clone())).await;
    let typed = Typed {
        assistant: setup.assistant.id.clone(),
        text: "Go on".to_string(),
        about_email: None,
        conversation: Some(ChosenConversation::Kept {
            conversation_id: missing,
        }),
    };
    let refused: PermissionDenied = setup.client.ask(&typed).await;
    assert_eq!(denied.reason, refused.reason);
    assert_eq!(setup.provider.requests().len(), 1);

    // Where words went is the answer to those words: another window may type too.
    let new = Typed {
        conversation: Some(ChosenConversation::New),
        ..typed
    };
    let entered: ConversationEntered = setup.client.ask(&new).await;
    assert_ne!(
        entered.conversation_id,
        page.conversations[0].conversation_id
    );
}

#[tokio::test]
async fn a_typed_message_runs_a_tool_and_the_answer_streams() {
    let mut setup = setup(vec![
        vec![tool_call(), done(StopReason::ToolCalls)],
        vec![
            say("I've added"),
            say(" eggs to"),
            say(" Shopping."),
            done(StopReason::Finished),
        ],
    ])
    .await;

    let seen = type_and_wait(&mut setup, "Add eggs to the shopping list").await;
    assert_eq!(
        seen,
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

    // The list holds the item.
    let state = &setup.server.state;
    let device = state
        .identity
        .actor(&setup.granted.device, setup.granted.person.as_ref())
        .unwrap();
    let lists = state.lists.clone();
    let items = lists
        .items(&device, &ListId("list-shopping".to_string()))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "eggs");

    // The model was asked twice. The second time it had the tool result.
    let requests = setup.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].model, "test-model");
    assert!(
        requests[0]
            .tools
            .iter()
            .any(|tool| tool.name == "lists.add_item")
    );
    let last = requests[1].messages.last().unwrap();
    assert_eq!(last.role, ChatRole::Tool);
    assert_eq!(last.tool_call_id.as_deref(), Some("call-1"));
    assert!(last.text.contains("eggs"));
}

#[tokio::test]
async fn a_second_message_continues_and_a_failure_is_told() {
    let mut setup = setup(vec![
        vec![say("Hello."), done(StopReason::Finished)],
        vec![say("Fine."), done(StopReason::Finished)],
    ])
    .await;

    type_and_wait(&mut setup, "Hi").await;
    let seen = type_and_wait(&mut setup, "How are you?").await;
    assert_eq!(seen[0], text(3, Speaker::Typed, "How are you?", true));
    assert_eq!(seen[3], text(4, Speaker::Assistant, "Fine.", true));
    let second = &setup.provider.requests()[1];
    let said: Vec<_> = second.messages.iter().map(|m| m.text.as_str()).collect();
    // The day and the time come right before the new words. The note of the turn
    // before is gone.
    assert_eq!(&said[1..3], ["Hi", "Hello."]);
    assert!(said[3].starts_with("It is ") && said[3].contains(" at home. Your answer is shown"));
    assert_eq!(&said[4..], ["How are you?"]);

    // The scripted model has no turn left: the provider fails.
    let seen = type_and_wait(&mut setup, "And now?").await;
    assert_eq!(
        seen,
        vec![
            text(5, Speaker::Typed, "And now?", true),
            Seen::State(DeviceState::Thinking),
            Seen::State(DeviceState::Speaking),
            text(6, Speaker::Assistant, "Sorry, something went wrong.", true),
            Seen::State(DeviceState::Idle),
        ]
    );

    // The failed turn was saved whole: the next request alternates user and assistant.
    type_and_wait(&mut setup, "Again?").await;
    let fourth = &setup.provider.requests()[3];
    let roles: Vec<_> = fourth.messages.iter().map(|m| m.role).collect();
    assert_eq!(
        roles,
        [
            ChatRole::System,
            ChatRole::User,
            ChatRole::Assistant,
            ChatRole::User,
            ChatRole::Assistant,
            ChatRole::User,
            ChatRole::Assistant,
            // The note with the time.
            ChatRole::System,
            ChatRole::User,
        ]
    );
    assert_eq!(fourth.messages[6].text, "Sorry, something went wrong.");
}

#[tokio::test]
async fn messages_typed_back_to_back_are_answered_in_order() {
    let mut setup = setup(vec![
        vec![say("one"), done(StopReason::Finished)],
        vec![say("two"), done(StopReason::Finished)],
    ])
    .await;
    for text in ["first", "second"] {
        setup
            .client
            .send(&Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: text.to_string(),
            })
            .await;
    }

    let mut lines = Vec::new();
    let mut idles = 0;
    while idles < 2 {
        let envelope: Envelope = setup.client.next_envelope().await.expect("still connected");
        if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
            lines.push((text.line, text.append));
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            idles += 1;
        }
    }
    assert_eq!(
        lines,
        vec![
            (1, "first".to_string()),
            (2, "one".to_string()),
            (3, "second".to_string()),
            (4, "two".to_string()),
        ]
    );
}

/// A model that holds every request open until released, and counts the requests.
struct HoldingProvider {
    requests: AtomicUsize,
    release: Notify,
    /// Set when a held request was dropped (its turn was stopped).
    dropped: Arc<AtomicBool>,
}

struct SetOnDrop(Arc<AtomicBool>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl AiProvider for HoldingProvider {
    async fn stream(&self, _request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let _guard = SetOnDrop(self.dropped.clone());
        self.release.notified().await;
        Ok(boxed(futures::stream::iter(vec![
            say("late"),
            done(StopReason::Finished),
        ])))
    }
}

/// Wait until a condition holds, for at most five seconds.
async fn wait_until(mut condition: impl FnMut() -> bool) {
    for _ in 0..500 {
        if condition() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the condition did not hold in time");
}

#[tokio::test]
async fn queued_turns_stop_when_the_connection_ends() {
    let mut setup = setup(Vec::new()).await;
    let provider = Arc::new(HoldingProvider {
        requests: AtomicUsize::new(0),
        release: Notify::new(),
        dropped: Arc::new(AtomicBool::new(false)),
    });
    setup
        .server
        .state
        .conversations
        .providers()
        .insert("scripted", provider.clone());

    for text in ["first", "second"] {
        setup
            .client
            .send(&Typed {
                about_email: None,
                conversation: None,
                assistant: setup.assistant.id.clone(),
                text: text.to_string(),
            })
            .await;
        if text == "first" {
            wait_until(|| provider.requests.load(Ordering::SeqCst) == 1).await;
        }
    }
    // The second message was read by the server: it answers the ping after it.
    let _: Pong = setup.client.ask(&Ping {}).await;
    drop(setup.client);

    // The server notices: the turn that hangs is stopped.
    wait_until(|| provider.dropped.load(Ordering::SeqCst)).await;
    provider.release.notify_one();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(provider.requests.load(Ordering::SeqCst), 1);
}

#[tokio::test]
#[ignore = "calls OpenRouter; needs OPENROUTER_API_KEY"]
async fn live_openrouter_adds_an_item_to_the_list() {
    let key = std::env::var("OPENROUTER_API_KEY").expect("OPENROUTER_API_KEY is set");
    let mut setup = setup(Vec::new()).await;
    setup
        .server
        .state
        .vault
        .set(
            heem_server::conversation::OPENROUTER_VAULT_SECRET_NAME,
            &key,
        )
        .unwrap();
    setup.assistant = setup
        .server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "openrouter",
            "openai/gpt-4o-mini",
        ))
        .unwrap();

    let seen = tokio::time::timeout(
        std::time::Duration::from_secs(90),
        type_and_wait(&mut setup, "Add eggs to the shopping list"),
    )
    .await
    .expect("the turn ends within 90 seconds");

    let says: Vec<_> = seen
        .iter()
        .filter_map(|seen| match seen {
            Seen::Text(_, Speaker::Assistant, append, done) => Some((append.as_str(), *done)),
            _ => None,
        })
        .collect();
    println!("the model said: {says:?}");
    assert!(
        matches!(seen[0], Seen::Text(1, Speaker::Typed, _, true)),
        "{seen:?}"
    );
    let (last, done) = says.last().expect("an assistant line");
    assert!(*done, "{seen:?}");
    let whole: String = says.iter().map(|(append, _)| *append).collect();
    assert!(!whole.trim().is_empty() && !last.is_empty(), "{seen:?}");
    assert_eq!(seen.last(), Some(&Seen::State(DeviceState::Idle)));

    let state = &setup.server.state;
    let device = state
        .identity
        .actor(&setup.granted.device, setup.granted.person.as_ref())
        .unwrap();
    let lists = state.lists.clone();
    let items = lists
        .items(&device, &ListId("list-shopping".to_string()))
        .await
        .unwrap();
    assert!(
        items
            .iter()
            .any(|item| item.text.to_lowercase().contains("eggs")),
        "{items:?}"
    );
}
