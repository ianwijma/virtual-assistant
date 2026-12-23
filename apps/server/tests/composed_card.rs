//! A composed card in a real conversation: a model writes it while its reply
//! streams, the device gets it, and the person's answer goes back.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_ai::openrouter::OpenRouterProvider;
use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, CardAnswerResult, ComposedCard};
use heem_protocol::ids::{CardId, DeviceId};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{Assistant, NewAssistant};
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
    let delta = |call: Value| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] });
    let arguments: Vec<char> = json!({ "screen_text": card }).to_string().chars().collect();
    let mut first = vec![delta(json!({
        "index": 0, "id": call_id,
        "function": { "name": "screen__show", "arguments": "" }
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
        held: true,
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
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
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
            seen.lines.push((line.from, line.append));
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
