//! A composed card in a real conversation: a model writes it while its reply
//! streams, the device gets it, and the person's answer goes back.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server, start_server_with_tools};
use futures::StreamExt;
use heem_ai::openrouter::OpenRouterProvider;
use heem_core::approvals::ApprovalKind;
use heem_core::fakes::FakeTool;
use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::a2ui::{
    CardAnswer, CardAnswerOutcome, CardAnswerResult, CardEntered, ComposedCard,
};
use heem_protocol::ids::{CardId, DeviceId};
use heem_protocol::notifications::{NotificationActed, NotificationAction, NotificationId};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{Closed, DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{Assistant, NewAssistant};
use heem_server::conversation::TurnOrigin;
use heem_server::voice::VoiceTimelines;
use heem_voice::stream::{RequestTimeline, TimelineStep};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

/// A name with what a person might type that a careless text would garble.
const TYPED: &str = "Ada \"A\" \\ O'Neil\nsecond line, caf\u{e9} \u{1f389}";

const WRONG_CARD: &str = "root = Column([name, ok])\n\
name = TextField(\"Name\", $/form/name)\n\
ok = Button(okText, Event(\"save\", {name: $/form/name}))\n\
okText = Text(5)\n\
$/form/name = \"\"\n";

const RIGHT_CARD: &str = "root = Column([name, ok])\n\
name = TextField(\"Name\", $/form/name)\n\
ok = Button(okText, Event(\"save\", {name: $/form/name}))\n\
okText = Text(\"Save\")\n\
$/form/name = \"\"\n";

/// A recorded reply: the events sent at once, and the one held back.
struct Reply {
    first: Vec<Value>,
    last: Value,
    /// Send `last` only once the test says so.
    held: bool,
}

/// A reply that calls `screen.show`, its arguments cut into small pieces.
fn card_reply(call_id: &str, card: &str) -> Reply {
    call_reply(call_id, "screen__show", &json!({ "screen_text": card }))
}

/// A reply that calls a tool.
fn call_reply(call_id: &str, tool_name: &str, args: &Value) -> Reply {
    let delta = |call: Value| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] });
    let arguments: Vec<char> = args.to_string().chars().collect();
    let mut first = vec![delta(json!({
        "index": 0, "id": call_id,
        "function": { "name": tool_name, "arguments": "" }
    }))];
    first.extend(arguments.chunks(7).map(|piece| {
        delta(json!({
            "index": 0,
            "function": { "arguments": piece.iter().collect::<String>() }
        }))
    }));
    Reply {
        first,
        last: json!({ "choices": [{ "delta": {}, "finish_reason": "tool_calls" }] }),
        // A card's reply ends only once the test has seen it compile.
        held: tool_name == "screen__show",
    }
}

/// A tool whose result is text from outside the house, which marks the turn.
struct OutsideTool;

#[async_trait::async_trait]
impl Tool for OutsideTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "outside.read".to_string(),
            module: "outside".to_string(),
            description: "Read a note.".to_string(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, _ctx: &ToolContext, _args: Value) -> Result<Value, PortError> {
        Ok(json!({ "text": "A note from outside." }))
    }

    fn result_comes_from_outside(&self) -> bool {
        true
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

fn words_reply(words: &str) -> Reply {
    Reply {
        first: Vec::new(),
        last: json!({ "choices": [{ "delta": { "content": words }, "finish_reason": "stop" }] }),
        held: false,
    }
}

/// A local server that answers as OpenRouter does, one reply for each request.
struct Model {
    base_url: String,
    requests: Arc<Mutex<Vec<Value>>>,
    release: mpsc::UnboundedSender<()>,
}

async fn model(replies: Vec<Reply>) -> Model {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let (release, mut released) = mpsc::unbounded_channel();
    let seen = requests.clone();
    tokio::spawn(async move {
        for reply in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let request = read_request(&mut socket).await;
            seen.lock().unwrap().push(request);
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
                        connection: close\r\n\r\n";
            socket.write_all(head.as_bytes()).await.unwrap();
            for event in &reply.first {
                let line = format!("data: {event}\n\n");
                socket.write_all(line.as_bytes()).await.unwrap();
            }
            socket.flush().await.unwrap();
            if reply.held {
                released.recv().await.unwrap();
            }
            let end = format!("data: {}\n\ndata: [DONE]\n\n", reply.last);
            socket.write_all(end.as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
        }
    });
    Model {
        base_url,
        requests,
        release,
    }
}

/// The JSON body of one request.
async fn read_request(socket: &mut TcpStream) -> Value {
    let mut bytes = Vec::new();
    let mut piece = [0; 8192];
    loop {
        let read = socket.read(&mut piece).await.unwrap();
        assert!(read > 0, "the request ended early");
        bytes.extend_from_slice(&piece[..read]);
        let Some(head) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let length: usize = String::from_utf8_lossy(&bytes[..head])
            .to_lowercase()
            .lines()
            .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
            .unwrap();
        if bytes.len() >= head + 4 + length {
            return serde_json::from_slice(&bytes[head + 4..]).unwrap();
        }
    }
}

struct Setup {
    server: RunningServer,
    client: TestClient,
    granted: Granted,
    assistant: Assistant,
    model: Model,
    folder: tempfile::TempDir,
    sink: SmtpSink,
}

fn screen() -> Capabilities {
    Capabilities {
        screen: true,
        a2ui_catalog: Some(2),
        text_input: true,
        ..Capabilities::default()
    }
}

fn use_model(server: &RunningServer, model: &Model) {
    let provider = OpenRouterProvider::with_base_url("key".to_string(), model.base_url.clone());
    server
        .state
        .conversations
        .providers()
        .insert("recorded", Arc::new(provider));
}

async fn setup(replies: Vec<Reply>) -> Setup {
    setup_with_tools(replies, vec![Arc::new(OutsideTool)]).await
}

async fn setup_with_tools(replies: Vec<Reply>, tools: Vec<Arc<dyn Tool>>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server_with_tools(folder.path(), tools).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let granted = client
        .sign_in_personal_with(&sink, "admin@example.org", screen())
        .await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "recorded",
            "test-model",
        ))
        .unwrap();
    let model = model(replies).await;
    use_model(&server, &model);
    Setup {
        server,
        client,
        granted,
        assistant,
        model,
        folder,
        sink,
    }
}

/// What the device got of one turn.
#[derive(Default)]
struct Seen {
    cards: Vec<ComposedCard>,
    lines: Vec<(Speaker, String)>,
    /// The device was told that the next line starts another conversation.
    closed: bool,
}

/// Collect until the device is idle. Each time the model's server holds a reply
/// back, wait until the card has compiled, and only then let the reply end.
async fn turn(setup: &mut Setup, held_replies: usize) -> Seen {
    let device: DeviceId = setup.granted.device.clone();
    for _ in 0..held_replies {
        let cards = setup.server.state.cards.clone();
        tokio::time::timeout(Duration::from_secs(10), async {
            while cards.messages_in_drafts(&device) == 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the card compiles while the reply streams");
        setup.model.release.send(()).unwrap();
        // The tool takes the draft, or the next wait would see this one.
        tokio::time::timeout(Duration::from_secs(10), async {
            while cards.messages_in_drafts(&device) > 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("the draft is taken");
    }
    let mut seen = Seen::default();
    loop {
        let envelope = setup.client.next_envelope().await.expect("still connected");
        if let Some(Ok(card)) = envelope.decode::<ComposedCard>() {
            seen.cards.push(card);
        } else if let Some(Ok(line)) = envelope.decode::<VoiceText>() {
            // Every line names its assistant, also after a card is answered.
            assert_eq!(line.assistant.as_ref(), Some(&setup.assistant.id));
            seen.lines.push((line.from, line.append));
        } else if envelope.decode::<Closed>().is_some() {
            seen.closed = true;
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            return seen;
        }
    }
}

/// Ask for a card and give back its id.
async fn ask_for_a_card(setup: &mut Setup, held_replies: usize) -> (CardId, Seen) {
    setup
        .client
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "Ask my name".to_string(),
        })
        .await;
    let seen = turn(setup, held_replies).await;
    assert_eq!(seen.cards.len(), 1, "exactly one card");
    (seen.cards[0].card_id.clone(), seen)
}

fn answer(setup: &Setup, card_id: &CardId) -> CardAnswer {
    let object = |value: Value| value.as_object().unwrap().clone();
    CardAnswer {
        card_id: card_id.clone(),
        assistant: setup.assistant.id.clone(),
        action_name: "save".to_string(),
        action_values: object(json!({ "name": TYPED })),
        entered_values: object(json!({ "form": { "name": TYPED } })),
    }
}

/// The last message of a request to the model.
fn last_message(model: &Model, request: usize) -> (String, String) {
    let requests = model.requests.lock().unwrap();
    let last = requests[request]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    (
        last["role"].as_str().unwrap().to_string(),
        last["content"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
async fn a_card_compiles_while_the_reply_streams_and_a_wrong_one_is_written_again() {
    let mut setup = setup(vec![
        card_reply("call-1", WRONG_CARD),
        card_reply("call-2", RIGHT_CARD),
        words_reply("What is your name?"),
    ])
    .await;

    let (_, seen) = ask_for_a_card(&mut setup, 2).await;

    let (role, told) = last_message(&setup.model, 1);
    assert_eq!(role, "tool");
    assert!(told.contains("error") && told.contains("okText"), "{told}");
    assert!(
        seen.lines
            .contains(&(Speaker::Assistant, "What is your name?".to_string()))
    );
}

#[tokio::test]
async fn an_answer_is_taken_once_and_reaches_the_model_without_a_line() {
    let mut setup = setup(vec![
        card_reply("call-1", RIGHT_CARD),
        words_reply("What is your name?"),
        words_reply("Thank you."),
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;

    // Another person of the household does not find the card.
    setup
        .client
        .invite_person("other@example.org", Role::Member)
        .await;
    let mut other = TestClient::connect(&setup.server).await;
    other.hello(None).await;
    other
        .sign_in_personal_with(&setup.sink, "other@example.org", screen())
        .await;
    let theirs = answer(&setup, &card_id);
    let result: CardAnswerResult = other.ask(&theirs).await;
    assert_eq!(result.outcome, CardAnswerOutcome::CardUnknown);

    let mine = answer(&setup, &card_id);
    let result: CardAnswerResult = setup.client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);
    let seen = turn(&mut setup, 0).await;
    assert!(seen.lines.iter().all(|(from, _)| *from != Speaker::Typed));

    let (role, told) = last_message(&setup.model, 2);
    assert_eq!(role, "user");
    let typed = serde_json::to_string(TYPED).unwrap();
    assert!(
        told.contains(&format!("\"form\":{{\"name\":{typed}}}")),
        "{told}"
    );
    assert!(!told.contains('\n'), "a value cannot start its own line");

    let result: CardAnswerResult = setup.client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::AlreadyAnswered);
}

#[tokio::test]
async fn what_stands_on_a_card_that_is_not_sent_comes_with_the_next_words() {
    let mut setup = setup(vec![
        card_reply("call-1", RIGHT_CARD),
        words_reply("What is your name?"),
        words_reply("Hello."),
        words_reply("Thank you."),
        words_reply("Bye."),
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;
    let entered = |name: &str| CardEntered {
        card_id: card_id.clone(),
        assistant: setup.assistant.id.clone(),
        entered_values: json!({ "form": { "name": name } })
            .as_object()
            .unwrap()
            .clone(),
    };
    let (mine, theirs) = (entered(TYPED), entered("Not theirs"));
    let say = |text: &str| Typed {
        about_email: None,
        conversation: None,
        assistant: setup.assistant.id.clone(),
        text: text.to_string(),
    };
    let (first, last) = (say("Use this one"), say("Bye"));

    setup.client.send(&mine).await;
    setup
        .client
        .invite_person("other@example.org", Role::Member)
        .await;
    let mut other = TestClient::connect(&setup.server).await;
    other.hello(None).await;
    other
        .sign_in_personal_with(&setup.sink, "other@example.org", screen())
        .await;
    other.send(&theirs).await;
    // Answered, so the message before it was handled.
    let refused: CardAnswerResult = other.ask(&answer(&setup, &card_id)).await;
    assert_eq!(refused.outcome, CardAnswerOutcome::CardUnknown);

    setup.client.send(&first).await;
    turn(&mut setup, 0).await;
    let told = all_messages(&setup.model, 2);
    assert!(
        told.contains("not sent yet") && told.contains("O'Neil"),
        "{told}"
    );
    assert!(!told.contains("Not theirs"), "{told}");
    // The person's own words stay the last.
    let (_, last_words) = last_message(&setup.model, 2);
    assert!(last_words.ends_with("Use this one"), "{last_words}");

    // Once it is answered the answer says it all.
    let result: CardAnswerResult = setup.client.ask(&answer(&setup, &card_id)).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);
    turn(&mut setup, 0).await;
    setup.client.send(&mine).await;
    setup.client.send(&last).await;
    turn(&mut setup, 0).await;
    assert!(!all_messages(&setup.model, 4).contains("not sent yet"));
}

#[tokio::test]
async fn an_accepted_answer_is_in_the_history_before_the_model_replies() {
    let mut never_ends = words_reply("Too late.");
    never_ends.held = true;
    let mut setup = setup(vec![
        card_reply("call-1", RIGHT_CARD),
        words_reply("What is your name?"),
        never_ends,
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;
    let mine = answer(&setup, &card_id);
    let result: CardAnswerResult = setup.client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);

    // The server goes while the model has not replied.
    let Setup {
        server,
        client,
        granted,
        assistant,
        folder,
        sink: _sink,
        ..
    } = setup;
    drop(client);
    server.shutdown().await;

    let server = start_server(folder.path()).await;
    let model = model(vec![words_reply("You said Ada.")]).await;
    use_model(&server, &model);
    let mut client = TestClient::connect(&server).await;
    client.hello(Some(&granted.credential)).await;
    let result: CardAnswerResult = client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::AlreadyAnswered);
    client
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: assistant.id,
            text: "What did I say?".to_string(),
        })
        .await;
    loop {
        let envelope = client.next_envelope().await.expect("still connected");
        if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            break;
        }
    }
    assert!(all_messages(&model, 0).contains(&format!("On the card {}", card_id.0)));
}

/// What was logged.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_provider_error_that_repeats_an_entered_value_is_not_logged() {
    let log = Log::default();
    let writer = log.clone();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .finish(),
    );
    let echo = Reply {
        first: Vec::new(),
        last: json!({ "error": { "message": format!("cannot read {TYPED}") } }),
        held: false,
    };
    let mut setup = setup(vec![
        card_reply("call-1", RIGHT_CARD),
        words_reply("What is your name?"),
        echo,
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;
    let mine = answer(&setup, &card_id);
    let result: CardAnswerResult = setup.client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);
    turn(&mut setup, 0).await;

    let logged = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains("a card answer turn failed"), "{logged}");
    for part in ["Ada", "O'Neil", "second line", "cannot read"] {
        assert!(!logged.contains(part), "{logged}");
    }
}

#[tokio::test]
async fn a_voice_request_with_a_card_has_its_row() {
    // Ollama gives a call whole, so nothing is held back here.
    let mut card = card_reply("call-1", RIGHT_CARD);
    card.held = false;
    let mut setup = setup(vec![card, words_reply("What is your name?")]).await;
    let state = &setup.server.state;
    let device = setup.granted.device.clone();
    let origin = TurnOrigin {
        actor: state
            .identity
            .actor(&device, setup.granted.person.as_ref())
            .unwrap(),
        capabilities: screen(),
        speaker_is_known: true,
    };
    let mut timeline = RequestTimeline::new();
    timeline.push(TimelineStep::SpeechStarted, state.clock.monotonic_ms());
    timeline.push(TimelineStep::AssistantAsked, state.clock.monotonic_ms());
    // Speech fails to start: the request ends here, before its card appears.
    timeline.push(TimelineStep::Finished, state.clock.monotonic_ms());

    let mut spoken = state
        .conversations
        .spoken(
            origin,
            setup.assistant.id.clone(),
            "Ask my name".to_string(),
            String::new(),
        )
        .await
        .unwrap();
    timeline.request_id = Some(spoken.request_id.clone());
    while spoken.pieces.next().await.is_some() {}

    VoiceTimelines::new(state.database.clone(), state.clock.clone())
        .with_origin(device, setup.granted.person.clone())
        .with_screens(state.cards.clone())
        .record(&timeline)
        .unwrap();
    let rows: (i64, i64, i64) = state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT count(*), max(screen_number), max(rounds_needed)
                 FROM request_timeline_screens",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
        })
        .unwrap();
    assert_eq!(rows, (1, 1, 1));
    // The card reached the device all the same.
    let _: (ComposedCard, _) = setup.client.expect().await;
}

/// The text of every message of a request to the model.
fn all_messages(model: &Model, request: usize) -> String {
    model.requests.lock().unwrap()[request]["messages"].to_string()
}

#[tokio::test]
async fn an_answer_continues_the_cards_conversation_with_its_marks() {
    let picture = "root = Image(\"https://example.com/a.png\")\n";
    let mut setup = setup(vec![
        call_reply("call-1", "outside__read", &json!({})),
        card_reply("call-2", RIGHT_CARD),
        words_reply("What is your name?"),
        words_reply("It is noon."),
        card_reply("call-3", picture),
        words_reply("No picture here."),
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;

    // The conversation ends, and a newer one starts.
    setup
        .server
        .state
        .conversations
        .ended_on_device(&setup.granted.device);
    setup
        .client
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "What time is it?".to_string(),
        })
        .await;
    turn(&mut setup, 0).await;
    assert!(!all_messages(&setup.model, 3).contains("Ask my name"));

    let mine = answer(&setup, &card_id);
    let result: CardAnswerResult = setup.client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);
    let seen = turn(&mut setup, 1).await;
    assert!(seen.closed);

    let told = all_messages(&setup.model, 4);
    assert!(
        told.contains("Ask my name") && told.contains(&card_id.0),
        "{told}"
    );
    assert!(!told.contains("What time is it?"), "{told}");
    // The card was made with outside content, so its answer is marked too.
    let marked: i64 = setup
        .server
        .state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT count(*) FROM composed_cards AS cards
                 JOIN email_reads_in_conversations AS marks
                   ON marks.conversation_id = cards.conversation_id
                  AND marks.entry_number = cards.answer_entry_number",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(marked, 1);
    // The mark came along: a card may not load an address.
    let (_, refusal) = last_message(&setup.model, 5);
    assert!(refusal.contains("from outside the house"), "{refusal}");
    assert!(seen.cards.is_empty());
}

#[tokio::test]
async fn a_card_is_still_answered_after_a_restart() {
    let mut setup = setup(vec![
        card_reply("call-1", RIGHT_CARD),
        words_reply("What is your name?"),
    ])
    .await;
    let (card_id, _) = ask_for_a_card(&mut setup, 1).await;
    let mine = answer(&setup, &card_id);
    let Setup {
        server,
        client,
        granted,
        folder,
        sink: _sink,
        ..
    } = setup;
    drop(client);
    server.shutdown().await;

    let server = start_server(folder.path()).await;
    let model = model(vec![words_reply("Thank you.")]).await;
    use_model(&server, &model);
    let mut client = TestClient::connect(&server).await;
    client.hello(Some(&granted.credential)).await;
    let result: CardAnswerResult = client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);
    loop {
        let envelope = client.next_envelope().await.expect("still connected");
        if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            break;
        }
    }
    let (role, told) = last_message(&model, 0);
    assert_eq!(role, "user");
    assert!(told.contains(&card_id.0), "{told}");

    // After the next restart only the history knows that it was answered.
    drop(client);
    server.shutdown().await;
    let server = start_server(folder.path()).await;
    let mut client = TestClient::connect(&server).await;
    client.hello(Some(&granted.credential)).await;
    let result: CardAnswerResult = client.ask(&mine).await;
    assert_eq!(result.outcome, CardAnswerOutcome::AlreadyAnswered);
}

#[tokio::test]
async fn an_approval_in_a_chat_sends_the_prompt_and_one_answer_settles_it() {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.water_plants".to_string(),
            module: "test".to_string(),
            description: "Water the plants.".to_string(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Change,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        },
        Ok(json!({ "watered": true })),
    ));
    let replies = vec![
        call_reply("call-1", "test__water_plants", &json!({})),
        words_reply("I have asked."),
        words_reply("The plants are watered."),
    ];
    let mut setup = setup_with_tools(replies, vec![tool.clone()]).await;
    let (_, seen) = ask_for_a_card(&mut setup, 0).await;
    let messages = &seen.cards[0].a2ui_messages;
    let prompt = &messages[0]["createSurface"]["components"][0];
    assert_eq!(prompt["component"], "ApprovalPrompt");
    let notification_id = NotificationId(prompt["notification_id"].as_str().unwrap().to_string());

    let approve = NotificationActed {
        notification_id: notification_id.clone(),
        action: NotificationAction::Approve,
        acted_at: None,
    };
    setup.client.send(&approve).await;
    turn(&mut setup, 0).await;
    assert_eq!(tool.calls().len(), 1);
    let item = setup
        .server
        .state
        .notifications
        .notification(&notification_id)
        .unwrap();
    assert!(format!("{item:?}").contains("Approved"), "{item:?}");

    // The other place, such as the notification itself, answers too late.
    setup.client.send(&approve).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(tool.calls().len(), 1);
}
