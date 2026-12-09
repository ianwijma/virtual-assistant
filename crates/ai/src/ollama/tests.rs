use std::time::Duration;

use futures::StreamExt;
use heem_core::ports::ai::{
    AiEvent, AiProvider, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall,
};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::{DEFAULT_BASE_URL, OllamaProvider};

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
    }
}

fn request(model: &str, messages: Vec<ChatMessage>) -> AiRequest {
    AiRequest {
        model: model.to_string(),
        messages,
        tools: vec![list_tool_spec()],
    }
}

/// Read one HTTP request and return its request line.
async fn read_request_line(socket: &mut tokio::net::TcpStream) -> String {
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
            return head.lines().next().unwrap_or_default().to_string();
        }
    }
}

#[tokio::test]
async fn tool_call_without_id_gets_one() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request_line = read_request_line(&mut socket).await;
        let body = concat!(
            r#"{"model":"m","message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"lists__add_item","arguments":{"list":"shopping","text":"eggs"}}}]},"done":false}"#,
            "\n",
            r#"{"model":"m","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop"}"#,
            "\n",
        );
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n{body}"
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        socket.shutdown().await.unwrap();
        request_line
    });

    let provider = OllamaProvider::new(format!("http://{addr}/"));
    let stream = provider
        .stream(request(
            "m",
            vec![message(ChatRole::User, "Add eggs to the shopping list")],
        ))
        .await
        .unwrap();
    let events: Vec<AiEvent> = stream.collect().await;

    let request_line = server.await.unwrap();
    assert!(
        request_line.starts_with("POST /api/chat"),
        "unexpected request line: {request_line}"
    );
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

async fn collect_turn(provider: &OllamaProvider, request: AiRequest) -> Vec<AiEvent> {
    tokio::time::timeout(Duration::from_secs(300), async {
        let stream = provider.stream(request).await.expect("the stream starts");
        stream.collect::<Vec<AiEvent>>().await
    })
    .await
    .expect("the turn finished within 300 seconds")
}

#[tokio::test]
#[ignore = "calls a local Ollama; needs HEEM_OLLAMA_MODEL"]
async fn live_ollama_adds_an_item_to_the_list() {
    let model = std::env::var("HEEM_OLLAMA_MODEL").expect("HEEM_OLLAMA_MODEL is set");
    let base_url =
        std::env::var("HEEM_OLLAMA_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let provider = OllamaProvider::new(base_url);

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
