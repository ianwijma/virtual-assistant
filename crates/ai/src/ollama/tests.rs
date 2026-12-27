use std::time::Duration;

use futures::StreamExt;
use heem_core::ports::PortErrorKind;
use heem_core::ports::ai::{
    AiEvent, AiProvider, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall,
};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::{DEFAULT_BASE_URL, OllamaProvider};
use crate::limits::ModelLimits;

fn message(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        role,
        text: text.to_string(),
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

fn list_tool_spec() -> ToolSpec {
    ToolSpec {
        name: "lists.add_item".to_string(),
        module: "lists".to_string(),
        description: "Add an item to a list, for example the shopping list.".to_string(),
        parameters: json!({
            "type": "object",
            "properties": {
                "list": { "type": "string", "description": "The name of the list." },
                "text": { "type": "string", "description": "The item to add." }
            },
            "required": ["list", "text"]
        }),
        risk: Risk::Change,
        approval: None,
        touches_admin_matters: false,
    }
}

fn request(model: &str, messages: Vec<ChatMessage>) -> AiRequest {
    AiRequest {
        model: model.to_string(),
        messages,
        tools: vec![list_tool_spec()],
    }
}

/// Read one HTTP request and return its request line and body.
async fn read_request(socket: &mut tokio::net::TcpStream) -> (String, String) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = socket.read(&mut chunk).await.unwrap();
        assert!(
            read > 0,
            "the client closed before the request was complete"
        );
        buffer.extend_from_slice(&chunk[..read]);
        let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&buffer[..end]).to_string();
        let length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().unwrap())
            })
            .unwrap_or(0);
        if buffer.len() >= end + 4 + length {
            let body = String::from_utf8_lossy(&buffer[end + 4..end + 4 + length]).to_string();
            return (head.lines().next().unwrap_or_default().to_string(), body);
        }
    }
}

/// A fake Ollama that answers one request with these NDJSON lines. It
/// returns the request line and the body it got.
async fn fake_ollama(lines: Vec<&'static str>) -> (String, JoinHandle<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let received = read_request(&mut socket).await;
        let body: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n{body}"
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        socket.shutdown().await.unwrap();
        received
    });
    (format!("http://{addr}/"), server)
}

const TOOL_CALL_LINE: &str = r#"{"model":"m","message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"lists.add_item","arguments":{"list":"shopping","text":"eggs"}}}]},"done":false}"#;
const DONE_LINE: &str =
    r#"{"model":"m","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop"}"#;

#[tokio::test]
async fn request_carries_window_and_keep_alive() {
    let (base_url, server) = fake_ollama(vec![DONE_LINE]).await;
    // No trailing slash: the path must still join correctly.
    let provider = OllamaProvider::new(base_url.trim_end_matches('/').to_string())
        .with_context_window(8192)
        .with_keep_alive("30m".to_string());
    let stream = provider
        .stream(request("m", vec![message(ChatRole::User, "Hello")]))
        .await
        .unwrap();
    let _: Vec<AiEvent> = stream.collect().await;

    let (request_line, body) = server.await.unwrap();
    assert!(
        request_line.starts_with("POST /api/chat"),
        "unexpected request line: {request_line}"
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["options"]["num_ctx"], 8192);
    assert_eq!(body["keep_alive"], "30m");
    assert_eq!(body["stream"], true);
    assert_eq!(body["tools"][0]["function"]["name"], "lists.add_item");
}

#[tokio::test]
async fn a_model_may_load_longer_than_it_may_be_quiet_but_not_for_ever() {
    // Ollama answers nothing, not even a status line, while the model loads.
    let slow_start = |loading: Duration| async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            tokio::time::sleep(loading).await;
            let answer = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{DONE_LINE}\n");
            let _ = socket.write_all(answer.as_bytes()).await;
        });
        format!("http://{addr}/")
    };
    let limits = |first_sign| ModelLimits {
        first_sign,
        silence: Duration::from_millis(100),
        without_words: Duration::from_millis(100),
    };
    let ask = || request("m", vec![message(ChatRole::User, "Hello")]);

    let base_url = slow_start(Duration::from_millis(400)).await;
    let provider = OllamaProvider::new(base_url).with_limits(limits(Duration::from_secs(10)));
    let events: Vec<AiEvent> = provider.stream(ask()).await.unwrap().collect().await;
    assert_eq!(
        events,
        [AiEvent::Done {
            stop: StopReason::Finished
        }]
    );

    let base_url = slow_start(Duration::from_secs(60)).await;
    let provider = OllamaProvider::new(base_url).with_limits(limits(Duration::from_millis(100)));
    let error = provider.stream(ask()).await.err().expect("it is given up");
    assert_eq!(error.kind, PortErrorKind::TimedOut);
}

#[tokio::test]
async fn tool_call_without_id_gets_one() {
    let (base_url, server) = fake_ollama(vec![TOOL_CALL_LINE, DONE_LINE]).await;
    let provider = OllamaProvider::new(base_url);
    let stream = provider
        .stream(request(
            "m",
            vec![message(ChatRole::User, "Add eggs to the shopping list")],
        ))
        .await
        .unwrap();
    let events: Vec<AiEvent> = stream.collect().await;
    server.await.unwrap();

    assert_eq!(events.len(), 2, "unexpected events: {events:?}");
    match &events[0] {
        AiEvent::ToolCall(call) => {
            assert_eq!(call.name, "lists.add_item");
            assert_eq!(call.args, json!({"list":"shopping","text":"eggs"}));
            assert!(!call.id.is_empty());
        }
        other => panic!("expected a tool call, got {other:?}"),
    }
    assert_eq!(
        events[1],
        AiEvent::Done {
            stop: StopReason::ToolCalls
        }
    );
}

#[tokio::test]
async fn thinking_stays_out_of_the_text() {
    let (base_url, server) = fake_ollama(vec![
        r#"{"message":{"role":"assistant","content":"","thinking":"secret"},"done":false}"#,
        r#"{"message":{"role":"assistant","content":"<think>hidden</think>Hello"},"done":false}"#,
        r#"{"message":{"role":"assistant","content":" there"},"done":false}"#,
        DONE_LINE,
    ])
    .await;
    let provider = OllamaProvider::new(base_url);
    let stream = provider
        .stream(request("m", vec![message(ChatRole::User, "Hi")]))
        .await
        .unwrap();
    let events: Vec<AiEvent> = stream.collect().await;
    server.await.unwrap();

    let text: String = events
        .iter()
        .filter_map(|event| match event {
            AiEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Hello there");
    assert!(!format!("{events:?}").contains("secret"));
    assert!(!format!("{events:?}").contains("hidden"));
    assert_eq!(
        events.last(),
        Some(&AiEvent::Done {
            stop: StopReason::Finished
        })
    );
}

async fn collect_turn(provider: &OllamaProvider, request: AiRequest) -> Vec<AiEvent> {
    tokio::time::timeout(Duration::from_secs(300), async {
        let stream = provider.stream(request).await.expect("the stream starts");
        stream.collect::<Vec<AiEvent>>().await
    })
    .await
    .expect("the turn finished within 300 seconds")
}

fn live_base_url() -> String {
    std::env::var("HEEM_OLLAMA_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string())
}

#[tokio::test]
#[ignore = "calls a local Ollama; needs HEEM_OLLAMA_MODEL"]
async fn live_ollama_adds_an_item_to_the_list() {
    let model = std::env::var("HEEM_OLLAMA_MODEL").expect("HEEM_OLLAMA_MODEL is set");
    let provider = OllamaProvider::new(live_base_url())
        .with_context_window(8192)
        .with_keep_alive("30m".into());

    let mut messages = vec![
        message(
            ChatRole::System,
            "You are Heem, a household assistant. Use the tools to act. Keep replies short.",
        ),
        message(ChatRole::User, "Add eggs to the shopping list"),
    ];

    let events = collect_turn(&provider, request(&model, messages.clone())).await;
    println!("turn 1: {events:?}");
    let call: ToolCall = events
        .iter()
        .find_map(|event| match event {
            AiEvent::ToolCall(call) if call.name == "lists.add_item" => Some(call.clone()),
            _ => None,
        })
        .expect("the model called lists.add_item");
    assert!(
        call.args["text"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .contains("eggs"),
        "unexpected arguments: {}",
        call.args
    );
    assert!(events.contains(&AiEvent::Done {
        stop: StopReason::ToolCalls
    }));

    messages.push(ChatMessage {
        role: ChatRole::Assistant,
        text: String::new(),
        tool_calls: vec![call.clone()],
        tool_call_id: None,
    });
    messages.push(ChatMessage {
        role: ChatRole::Tool,
        text: r#"{"list":"Shopping","item":"item-1","text":"eggs"}"#.to_string(),
        tool_calls: Vec::new(),
        tool_call_id: Some(call.id),
    });

    let events = collect_turn(&provider, request(&model, messages)).await;
    println!("turn 2: {events:?}");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AiEvent::Text(text) if !text.is_empty())),
        "no reply text: {events:?}"
    );
    assert!(events.contains(&AiEvent::Done {
        stop: StopReason::Finished
    }));
}

/// Posts the same long prompt twice and prints how much of it Ollama had to
/// read again. It bypasses the provider, because `AiEvent` has no place for
/// these numbers.
#[tokio::test]
#[ignore = "calls a local Ollama; needs HEEM_OLLAMA_MODEL"]
async fn live_ollama_keeps_the_prompt_start() {
    let model = std::env::var("HEEM_OLLAMA_MODEL").expect("HEEM_OLLAMA_MODEL is set");
    let paragraph = "The household rules: shoes stay by the door, the shopping list lives in \
        the kitchen, bins go out on Tuesday evening, quiet hours start at ten, and guests \
        are always offered something to drink. ";
    let system = paragraph.repeat(1500 / paragraph.split_whitespace().count());
    let body = json!({
        "model": model,
        "stream": false,
        "keep_alive": "30m",
        "options": { "num_ctx": 8192 },
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": "Say OK." }
        ]
    });
    let http = reqwest::Client::new();
    let url = format!("{}api/chat", live_base_url());
    for attempt in 1..=2 {
        let response = http.post(&url).json(&body).send().await.unwrap();
        assert!(response.status().is_success(), "{}", response.status());
        let answer: Value = response.json().await.unwrap();
        println!(
            "request {attempt}: prompt_eval_count={} prompt_eval_duration={} prompt_eval_cached_count={}",
            answer["prompt_eval_count"],
            answer["prompt_eval_duration"],
            answer["prompt_eval_cached_count"],
        );
    }
}
