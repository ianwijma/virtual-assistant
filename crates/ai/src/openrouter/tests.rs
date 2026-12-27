use std::time::Duration;

use futures::StreamExt;
use heem_core::ports::ai::{
    AiEvent, AiProvider, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall,
};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::{OpenRouterProvider, ProviderRouting};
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
                "list": { "type": "string" },
                "text": { "type": "string" }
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

/// Read one HTTP request and return its head and body.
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
            return (head, body);
        }
    }
}

/// A fake OpenRouter that answers one request per entry of `answers`, each
/// with these server-sent event lines. It returns the head and body of every
/// request it got.
async fn fake_openrouter(
    answers: Vec<Vec<&'static str>>,
) -> (String, JoinHandle<Vec<(String, String)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut received = Vec::new();
        for lines in answers {
            let (mut socket, _) = listener.accept().await.unwrap();
            received.push(read_request(&mut socket).await);
            let body: String = lines.iter().map(|line| format!("{line}\n\n")).collect();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{body}"
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
        }
        received
    });
    (format!("http://{addr}/"), server)
}

const DONE: &str = "data: [DONE]";
const STOP_CHUNK: &str = r#"data: {"choices":[{"delta":{"content":"ok"},"finish_reason":"stop"}]}"#;

fn tool_call_chunks() -> Vec<&'static str> {
    vec![
        ": OPENROUTER PROCESSING",
        r#"data: {"choices":[{"delta":{"role":"assistant","content":"","reasoning_details":[{"type":"reasoning.text","text":"hm","format":"anthropic-claude-v1","index":0}],"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":"lists__add_item","arguments":""}}]}}]}"#,
        ": OPENROUTER PROCESSING",
        r#"data: {"choices":[{"delta":{"reasoning_details":[{"type":"reasoning.text","text":", eggs","format":"anthropic-claude-v1","index":0}],"tool_calls":[{"index":0,"function":{"arguments":"{\"list\":\"shop"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"reasoning_details":[{"type":"reasoning.text","signature":"sig","format":"anthropic-claude-v1","index":0},{"type":"reasoning.encrypted","data":"abc","index":1}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"ping\",\"text\":\"eggs\"}"}}]},"finish_reason":"tool_calls"}]}"#,
        r#"data: {"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15,"prompt_tokens_details":{"cached_tokens":4},"cost":0.001}}"#,
        DONE,
    ]
}

async fn collect(provider: &OpenRouterProvider, request: AiRequest) -> Vec<AiEvent> {
    let stream = provider.stream(request).await.expect("the stream starts");
    stream.collect().await
}

/// An OpenRouter that sends `first`, and then `again` every 20 milliseconds without end.
async fn stalling_openrouter(first: &'static str, again: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        let head =
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
        socket
            .write_all(format!("{head}{first}\n\n").as_bytes())
            .await
            .unwrap();
        // Ends when the provider hangs up.
        while socket.write_all(again.as_bytes()).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    format!("http://{addr}/")
}

#[tokio::test]
async fn a_model_that_goes_quiet_or_only_shows_that_it_lives_is_given_up() {
    const WORD: &str = r#"data: {"choices":[{"delta":{"content":"Well"}}]}"#;
    let timed_out = AiEvent::Done {
        stop: StopReason::TimedOut,
    };
    let long = Duration::from_secs(20);
    let short = Duration::from_millis(200);
    let quiet = ModelLimits {
        first_sign: long,
        silence: short,
        without_words: long,
    };
    let wordless = ModelLimits {
        silence: long,
        without_words: short,
        ..quiet
    };
    // Empty lines are no words either.
    let blank = "data: {\"choices\":[{\"delta\":{\"content\":\"\\n\"}}]}\n\n";
    for (again, limits) in [
        ("", quiet),
        (": OPENROUTER PROCESSING\n\n", wordless),
        (blank, wordless),
    ] {
        let base_url = stalling_openrouter(WORD, again).await;
        let provider =
            OpenRouterProvider::with_base_url("k".to_string(), base_url).with_limits(limits);
        let messages = vec![message(ChatRole::User, "Hi")];
        let mut events = tokio::time::timeout(
            Duration::from_secs(10),
            collect(&provider, request("m", messages)),
        )
        .await
        .expect("the stream ends by itself");
        events.retain(|event| event != &AiEvent::Text("\n".to_string()));
        assert_eq!(
            events,
            [AiEvent::Text("Well".to_string()), timed_out.clone()]
        );
    }
}

#[tokio::test]
async fn streamed_tool_call_is_assembled_and_request_asks_for_usage() {
    let (base_url, server) = fake_openrouter(vec![tool_call_chunks()]).await;
    let provider = OpenRouterProvider::with_base_url("secret-key".to_string(), base_url);
    let events = collect(
        &provider,
        request(
            "openai/gpt-4o-mini",
            vec![message(ChatRole::User, "Add eggs")],
        ),
    )
    .await;
    let received = server.await.unwrap();

    // Two pieces of the arguments, then the whole call.
    assert_eq!(events.len(), 4, "unexpected events: {events:?}");
    match &events[2] {
        AiEvent::ToolCall(call) => {
            assert_eq!(call.id, "call_1");
            assert_eq!(call.name, "lists.add_item");
            assert_eq!(call.args, json!({"list":"shopping","text":"eggs"}));
        }
        other => panic!("expected a tool call, got {other:?}"),
    }
    assert_eq!(
        events[3],
        AiEvent::Done {
            stop: StopReason::ToolCalls
        }
    );

    let (head, body) = &received[0];
    assert!(
        head.starts_with("POST /chat/completions"),
        "unexpected head: {head}"
    );
    assert!(
        head.to_lowercase()
            .contains("authorization: bearer secret-key")
    );
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["usage"]["include"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["stream"], true);
    assert_eq!(body["tools"][0]["function"]["name"], "lists__add_item");
}

#[tokio::test]
async fn tool_call_arguments_are_passed_on_in_pieces() {
    // The first piece of the arguments comes before the tool's name.
    let chunks = vec![
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"arguments":"{\"list\":"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"lists__add_item","arguments":"\"shop"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"ping\","}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"text\":"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"eggs\""}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"}"}}]},"finish_reason":"tool_calls"}]}"#,
        DONE,
    ];
    let (base_url, server) = fake_openrouter(vec![chunks]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let events = collect(
        &provider,
        request("openai/o3", vec![message(ChatRole::User, "Add eggs")]),
    )
    .await;
    server.await.unwrap();

    let pieces: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            AiEvent::ToolCallPiece {
                call_index,
                tool_name,
                arguments_piece,
            } => {
                assert_eq!(*call_index, 0);
                assert_eq!(tool_name, "lists.add_item");
                Some(arguments_piece.as_str())
            }
            _ => None,
        })
        .collect();
    // The held piece goes out with the one that names the tool.
    assert_eq!(pieces.len(), 5, "unexpected events: {events:?}");
    assert_eq!(pieces[0], r#"{"list":"shop"#);
    let call = events
        .iter()
        .find_map(|event| match event {
            AiEvent::ToolCall(call) => Some(call),
            _ => None,
        })
        .expect("a tool call");
    assert_eq!(
        serde_json::from_str::<Value>(&pieces.concat()).unwrap(),
        call.args
    );
}

#[tokio::test]
async fn pieces_wait_for_a_name_that_comes_in_parts() {
    let chunks = vec![
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"lists__add","arguments":"{\"list\":"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"_item"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"shopping\"}"}}]},"finish_reason":"tool_calls"}]}"#,
        DONE,
    ];
    let (base_url, server) = fake_openrouter(vec![chunks]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let events = collect(
        &provider,
        request("openai/o3", vec![message(ChatRole::User, "Add eggs")]),
    )
    .await;
    server.await.unwrap();

    let names: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            AiEvent::ToolCallPiece { tool_name, .. } => Some(tool_name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        names, ["lists.add_item"; 2],
        "unexpected events: {events:?}"
    );
}

#[tokio::test]
async fn arguments_of_only_whitespace_send_no_pieces() {
    let chunks = vec![
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"lists__show","arguments":" "}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\n "}}]},"finish_reason":"tool_calls"}]}"#,
        DONE,
    ];
    let (base_url, server) = fake_openrouter(vec![chunks]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let events = collect(
        &provider,
        request("openai/o3", vec![message(ChatRole::User, "Show the list")]),
    )
    .await;
    server.await.unwrap();

    // The whole call and the end of the turn, nothing before them.
    assert_eq!(events.len(), 2, "unexpected events: {events:?}");
    assert!(
        matches!(&events[0], AiEvent::ToolCall(call) if call.args == json!({})),
        "unexpected events: {events:?}"
    );
}

#[tokio::test]
async fn thinking_is_sent_back_with_the_tool_call() {
    let (base_url, server) =
        fake_openrouter(vec![tool_call_chunks(), vec![STOP_CHUNK, DONE]]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let mut messages = vec![message(ChatRole::User, "Add eggs")];
    let events = collect(&provider, request("openai/o3", messages.clone())).await;
    let call: ToolCall = events
        .iter()
        .find_map(|event| match event {
            AiEvent::ToolCall(call) => Some(call.clone()),
            _ => None,
        })
        .expect("a tool call");
    messages.push(ChatMessage {
        role: ChatRole::Assistant,
        text: String::new(),
        tool_calls: vec![call.clone()],
        tool_call_id: None,
    });
    messages.push(ChatMessage {
        role: ChatRole::Tool,
        text: "done".to_string(),
        tool_calls: Vec::new(),
        tool_call_id: Some(call.id),
    });
    let events = collect(&provider, request("openai/o3", messages)).await;
    assert_eq!(
        events.last(),
        Some(&AiEvent::Done {
            stop: StopReason::Finished
        })
    );
    let received = server.await.unwrap();

    let body: Value = serde_json::from_str(&received[1].1).unwrap();
    assert_eq!(
        body["messages"][1]["reasoning_details"],
        json!([
            {"type":"reasoning.text","text":"hm, eggs","format":"anthropic-claude-v1","index":0,"signature":"sig"},
            {"type":"reasoning.encrypted","data":"abc","index":1}
        ])
    );
    assert_eq!(body["messages"][1]["content"], Value::Null);
    assert_eq!(
        body["messages"][1]["tool_calls"][0]["function"]["name"],
        "lists__add_item"
    );
    assert_eq!(body["messages"][2]["tool_call_id"], "call_1");
}

#[tokio::test]
async fn thinking_is_found_by_another_provider_instance() {
    let first_chunks = vec![
        r#"data: {"choices":[{"delta":{"reasoning_details":[{"type":"reasoning.text","text":"shared","index":0}],"tool_calls":[{"index":0,"id":"call_shared_store","type":"function","function":{"name":"lists__add_item","arguments":"{}"}}]},"finish_reason":"tool_calls"}]}"#,
        DONE,
    ];
    let (base_url, server) = fake_openrouter(vec![first_chunks, vec![STOP_CHUNK, DONE]]).await;
    let first = OpenRouterProvider::with_base_url("k".to_string(), base_url.clone());
    let events = collect(
        &first,
        request("openai/o3", vec![message(ChatRole::User, "Add eggs")]),
    )
    .await;
    let call: ToolCall = events
        .iter()
        .find_map(|event| match event {
            AiEvent::ToolCall(call) => Some(call.clone()),
            _ => None,
        })
        .expect("a tool call");
    assert_eq!(call.id, "call_shared_store");

    let second = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let messages = vec![
        message(ChatRole::User, "Add eggs"),
        ChatMessage {
            role: ChatRole::Assistant,
            text: String::new(),
            tool_calls: vec![call],
            tool_call_id: None,
        },
    ];
    collect(&second, request("openai/o3", messages)).await;
    let received = server.await.unwrap();

    let body: Value = serde_json::from_str(&received[1].1).unwrap();
    assert_eq!(
        body["messages"][1]["reasoning_details"],
        json!([{"type":"reasoning.text","text":"shared","index":0}])
    );
}

#[tokio::test]
async fn cache_markers_only_for_models_that_take_them() {
    let (base_url, server) =
        fake_openrouter(vec![vec![STOP_CHUNK, DONE], vec![STOP_CHUNK, DONE]]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let messages = vec![
        message(ChatRole::System, "Be short."),
        message(ChatRole::User, "Hi"),
        message(ChatRole::Assistant, "Hello."),
        message(ChatRole::System, "It is Friday, 07:05."),
        message(ChatRole::User, "Wake me at 8"),
    ];
    collect(
        &provider,
        request("anthropic/claude-sonnet-4", messages.clone()),
    )
    .await;
    collect(&provider, request("openai/gpt-4o-mini", messages)).await;
    let received = server.await.unwrap();

    let marked: Value = serde_json::from_str(&received[0].1).unwrap();
    let marker = json!({"type":"ephemeral"});
    assert_eq!(marked["messages"][0]["content"][0]["text"], "Be short.");
    // The fixed start, the conversation so far, and the new words.
    for index in [0, 2, 4] {
        assert_eq!(
            marked["messages"][index]["content"][0]["cache_control"], marker,
            "message {index}"
        );
    }
    // The note changes every turn: it has no mark and takes none away.
    assert_eq!(marked["messages"][3]["content"], "It is Friday, 07:05.");

    let plain: Value = serde_json::from_str(&received[1].1).unwrap();
    assert_eq!(plain["messages"][0]["content"], "Be short.");
    assert_eq!(
        plain["messages"][3]["content"],
        "(Note: It is Friday, 07:05.) Wake me at 8"
    );
    assert!(!received[1].1.contains("cache_control"));
}

#[tokio::test]
async fn the_first_turn_marks_the_instructions_and_not_the_note_after_them() {
    let (base_url, server) = fake_openrouter(vec![vec![STOP_CHUNK, DONE]]).await;
    let provider = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    let messages = vec![
        message(ChatRole::System, "Be short."),
        message(ChatRole::System, "It is Friday, 07:05."),
        message(ChatRole::User, "Hi"),
    ];
    collect(&provider, request("anthropic/claude-sonnet-4", messages)).await;
    let received = server.await.unwrap();

    let body: Value = serde_json::from_str(&received[0].1).unwrap();
    assert_eq!(
        body["messages"][0]["content"][0]["cache_control"],
        json!({"type":"ephemeral"})
    );
    assert_eq!(body["messages"][1]["content"], "It is Friday, 07:05.");
}

#[tokio::test]
async fn routing_is_sent_only_when_set() {
    let (base_url, server) =
        fake_openrouter(vec![vec![STOP_CHUNK, DONE], vec![STOP_CHUNK, DONE]]).await;
    let steered = OpenRouterProvider::with_base_url("k".to_string(), base_url.clone())
        .with_routing(ProviderRouting {
            order: Some(vec!["x".to_string()]),
            allow_fallbacks: Some(false),
            ..ProviderRouting::default()
        });
    let messages = vec![message(ChatRole::User, "Hi")];
    collect(&steered, request("openai/gpt-4o-mini", messages.clone())).await;
    let plain = OpenRouterProvider::with_base_url("k".to_string(), base_url);
    collect(&plain, request("openai/gpt-4o-mini", messages)).await;
    let received = server.await.unwrap();

    let with: Value = serde_json::from_str(&received[0].1).unwrap();
    assert_eq!(
        with["provider"],
        json!({"order":["x"],"allow_fallbacks":false})
    );
    let without: Value = serde_json::from_str(&received[1].1).unwrap();
    assert!(without.get("provider").is_none());
}
