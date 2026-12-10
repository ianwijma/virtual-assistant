//! A live test against OpenRouter. It costs a little money, so it is ignored
//! by default: `cargo nextest run -p heem-ai --run-ignored ignored-only`.
#![cfg(not(target_arch = "wasm32"))]

use futures::StreamExt;
use heem_ai::openrouter::OpenRouterProvider;
use heem_core::ports::ai::{
    AiEvent, AiProvider, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall,
};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;

fn message(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        role,
        text: text.to_owned(),
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

async fn collect(provider: &OpenRouterProvider, request: AiRequest) -> Vec<AiEvent> {
    let mut stream = provider.stream(request).await.expect("the stream starts");
    let mut events = Vec::new();
    while let Some(event) = stream.next().await {
        events.push(event);
    }
    events
}

#[tokio::test]
#[ignore = "calls OpenRouter and costs money"]
async fn tool_call_then_answer() {
    let key = std::env::var("OPENROUTER_API_KEY").expect("OPENROUTER_API_KEY is set");
    let provider = OpenRouterProvider::new(key);
    let tools = vec![ToolSpec {
        name: "lists.add_item".to_owned(),
        module: "lists".to_owned(),
        description: "Add an item to a list".to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "list": {"type": "string"},
                "text": {"type": "string"}
            },
            "required": ["list", "text"]
        }),
        risk: Risk::Read,
        approval: None,
        touches_admin_matters: false,
    }];
    let mut messages = vec![
        message(
            ChatRole::System,
            "Use the tools. Answer in one short sentence.",
        ),
        message(ChatRole::User, "Add milk to the shopping list."),
    ];
    let request = |messages: &Vec<ChatMessage>| AiRequest {
        model: "openai/gpt-4o-mini".to_owned(),
        messages: messages.clone(),
        tools: tools.clone(),
    };

    // First turn: a tool call.
    let events = collect(&provider, request(&messages)).await;
    let call: ToolCall = events
        .iter()
        .find_map(|event| match event {
            AiEvent::ToolCall(call) => Some(call.clone()),
            _ => None,
        })
        .expect("a tool call arrived");
    assert_eq!(call.name, "lists.add_item");
    assert!(call.args.get("text").is_some());
    assert_eq!(
        events.last(),
        Some(&AiEvent::Done {
            stop: StopReason::ToolCalls
        })
    );

    // Second turn: the result goes back, text comes out.
    messages.push(ChatMessage {
        role: ChatRole::Assistant,
        text: String::new(),
        tool_calls: vec![call.clone()],
        tool_call_id: None,
    });
    messages.push(ChatMessage {
        role: ChatRole::Tool,
        text: "{\"ok\":true}".to_owned(),
        tool_calls: Vec::new(),
        tool_call_id: Some(call.id),
    });
    let events = collect(&provider, request(&messages)).await;
    assert!(events.iter().any(|event| matches!(event, AiEvent::Text(_))));
    assert_eq!(
        events.last(),
        Some(&AiEvent::Done {
            stop: StopReason::Finished
        })
    );
    let text: String = events
        .iter()
        .filter_map(|event| match event {
            AiEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    println!("tool call: {} {}", call.name, call.args);
    println!("answer: {text}");
}
