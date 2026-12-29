use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering::SeqCst;

use futures::StreamExt;
use heem_core::ports::PortErrorKind;
use heem_core::ports::conversation_backend::{
    BackendConversationId, BackendEvent, ConversationBackend, OpenConversation, ToolServerAccess,
    TurnEndReason, TurnInput, TurnMark,
};
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::UsageAmount;

use super::wire::events_of_line;
use super::{ClaudeCodeBackend, ClaudeCodeConfig, cap_for_free_memory};

fn events(lines: &[&str]) -> Vec<BackendEvent> {
    lines.iter().flat_map(|line| events_of_line(line)).collect()
}

/// A backend over the fake `claude`, and its folder.
fn fake_backend() -> (tempfile::TempDir, ClaudeCodeBackend) {
    let folder = tempfile::tempdir().unwrap();
    let binary = folder.path().join("claude");
    std::fs::write(&binary, include_str!("fixtures/fake_claude.sh")).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let home = folder.path().join("home");
    (
        folder,
        ClaudeCodeBackend::new(ClaudeCodeConfig::new(binary, home)),
    )
}

fn open_with_key(key: &str) -> OpenConversation {
    OpenConversation {
        prompt: "Be brief.".to_string(),
        model_name: "haiku".to_string(),
        tools: Vec::new(),
        tool_server: Some(ToolServerAccess {
            url: "http://127.0.0.1:1/mcp".to_string(),
            conversation_key: key.to_string(),
        }),
        resume_session: None,
    }
}

async fn turn(
    backend: &ClaudeCodeBackend,
    conversation: &BackendConversationId,
    text: &str,
) -> Vec<BackendEvent> {
    backend
        .start_turn(
            conversation,
            TurnInput {
                text: text.to_string(),
            },
        )
        .await
        .unwrap()
        .collect()
        .await
}

#[tokio::test]
async fn the_plan_tells_its_windows_and_a_sign_in_without_one_is_refused() {
    let (folder, _backend) = fake_backend();
    let (binary, home) = (folder.path().join("claude"), folder.path().join("home"));
    let limits = super::plan_usage(&binary, &home).await.unwrap();
    let told: Vec<_> = limits
        .iter()
        .map(|limit| (limit.limit_name.as_str(), limit.amount))
        .collect();
    let used = |used_percent| UsageAmount::Percent { used_percent };
    assert_eq!(
        told,
        [
            ("5 hours", used(86.0)),
            ("Week", used(41.0)),
            ("Week, Fable", used(7.0))
        ]
    );
    // 28 December 2026, 16:00 UTC.
    assert_eq!(
        limits[0].starts_again_at,
        Some(Timestamp(1_798_473_600_123))
    );
    assert_eq!(limits[1].starts_again_at, None);
    // No message went to a model.
    assert!(!home.join("messages").exists());

    std::fs::write(home.join("no-plan"), "").unwrap();
    let error = super::plan_usage(&binary, &home).await.unwrap_err();
    assert_eq!(error.kind, PortErrorKind::Refused);
}

#[test]
fn a_plain_answer_becomes_text_usage_and_an_end() {
    let found = events(&[
        r#"{"type":"system","subtype":"init","session_id":"s1","tools":[]}"#,
        r#"{"type":"system","subtype":"status","status":"requesting"}"#,
        r#"{"type":"stream_event","event":{"type":"message_start","message":{"role":"assistant"}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" there!"}}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello there!"}]}}"#,
        r#"{"type":"rate_limit_event","rate_limit_info":{}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Hello there!","usage":{"input_tokens":2,"cache_creation_input_tokens":1051,"cache_read_input_tokens":10,"output_tokens":7}}"#,
    ]);
    assert_eq!(
        found,
        vec![
            BackendEvent::SessionId("s1".to_string()),
            BackendEvent::Text("Hello".to_string()),
            BackendEvent::Text(" there!".to_string()),
            BackendEvent::Usage {
                input_tokens: 1063,
                output_tokens: 7
            },
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Done
            },
        ]
    );
}

#[test]
fn a_tool_call_becomes_a_start_and_a_done() {
    let found = events(&[
        r#"{"type":"stream_event","event":{"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_1","name":"mcp__heem__lists_add_item","input":{}}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{}"}}}"#,
        r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"ok"}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Added."}"#,
    ]);
    assert_eq!(
        found,
        vec![
            BackendEvent::ToolCallStarted {
                call_id: "toolu_1".to_string(),
                tool_name: "mcp__heem__lists_add_item".to_string()
            },
            BackendEvent::ToolCallDone {
                call_id: "toolu_1".to_string()
            },
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Done
            },
        ]
    );
}

#[tokio::test]
async fn a_session_the_tool_does_not_know_is_refused_as_not_found() {
    let (_folder, backend) = fake_backend();
    let conversation = backend
        .open(OpenConversation {
            resume_session: Some("unknown-session".to_string()),
            ..open_with_key("key-1")
        })
        .await
        .unwrap();
    let refused = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "hello".to_string(),
            },
        )
        .await
        .err()
        .expect("the resume is refused");
    assert_eq!(
        refused.kind,
        heem_core::ports::PortErrorKind::NotFound,
        "{refused}"
    );
    backend.close(&conversation).await;
}

#[test]
fn an_error_result_fails_the_turn_and_an_aborted_one_is_interrupted() {
    let line =
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["boom"]}"#;
    assert_eq!(
        events_of_line(line),
        vec![BackendEvent::TurnEnded {
            reason: TurnEndReason::Failed("boom".to_string())
        }]
    );
    // What Claude Code 2.1.348 sends when an interrupt stops a turn.
    let aborted = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_streaming","errors":["x"]}"#;
    assert_eq!(
        events_of_line(aborted),
        vec![BackendEvent::TurnEnded {
            reason: TurnEndReason::Interrupted
        }]
    );
}

#[test]
fn the_cap_follows_free_memory_and_is_at_least_one() {
    let mebibyte = 1024 * 1024;
    assert_eq!(cap_for_free_memory(Some(3600 * mebibyte)), 10);
    assert_eq!(cap_for_free_memory(Some(100 * mebibyte)), 1);
    assert_eq!(cap_for_free_memory(None), 1);
}

#[tokio::test]
async fn a_turn_runs_through_a_fake_claude_in_its_own_home() {
    let folder = tempfile::tempdir().unwrap();
    let binary = folder.path().join("claude");
    std::fs::write(&binary, include_str!("fixtures/fake_claude.sh")).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let home = folder.path().join("home");
    let backend = ClaudeCodeBackend::new(ClaudeCodeConfig::new(binary, home.clone()));

    let check = backend.check().await.unwrap();
    assert_eq!(check.installed_version.as_deref(), Some("2.1.348"));
    assert!(check.signed_in);

    let conversation = backend
        .open(OpenConversation {
            prompt: "Be brief.".to_string(),
            model_name: "haiku".to_string(),
            tools: Vec::new(),
            tool_server: Some(ToolServerAccess {
                url: "http://127.0.0.1:1/mcp".to_string(),
                conversation_key: "key".to_string(),
            }),
            resume_session: None,
        })
        .await
        .unwrap();
    // Two turns share one process.
    for _ in 0..2 {
        let stream = backend
            .start_turn(
                &conversation,
                TurnInput {
                    text: "hi".to_string(),
                },
            )
            .await
            .unwrap();
        let found: Vec<BackendEvent> = stream.collect().await;
        assert_eq!(found[0], BackendEvent::TurnStarted);
        assert_eq!(
            found[1],
            BackendEvent::SessionId("fake-session".to_string())
        );
        let text: String = found
            .iter()
            .filter_map(|event| match event {
                BackendEvent::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, format!("home={}", home.display()));
        assert_eq!(
            found.last(),
            Some(&BackendEvent::TurnEnded {
                reason: TurnEndReason::Done
            })
        );
    }
    backend.close(&conversation).await;
}

#[tokio::test]
async fn the_key_is_in_a_private_file_and_not_in_the_arguments() {
    let (_folder, backend) = fake_backend();
    let conversation = backend.open(open_with_key("secret-key-123")).await.unwrap();
    let found = turn(&backend, &conversation, "args").await;
    let arguments: String = found
        .iter()
        .filter_map(|event| match event {
            BackendEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(arguments.contains("--mcp-config"), "{arguments}");
    assert!(!arguments.contains("secret-key-123"), "{arguments}");
    let path = arguments
        .split("--mcp-config ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap();
    let metadata = std::fs::metadata(path).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .contains("secret-key-123")
    );
    backend.close(&conversation).await;
    // The file goes when the process has closed.
    for _ in 0..50 {
        if !std::path::Path::new(path).exists() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("the file with the key was not removed");
}

#[tokio::test]
async fn a_process_that_dies_in_a_turn_ends_it_once_and_the_next_turn_starts_again() {
    let (_folder, backend) = fake_backend();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    let found = turn(&backend, &conversation, "die").await;
    let ends: Vec<&BackendEvent> = found
        .iter()
        .filter(|event| matches!(event, BackendEvent::TurnEnded { .. }))
        .collect();
    assert_eq!(ends.len(), 1, "{found:?}");
    assert!(matches!(
        ends[0],
        BackendEvent::TurnEnded {
            reason: TurnEndReason::Failed(_)
        }
    ));
    let found = turn(&backend, &conversation, "hi").await;
    assert_eq!(
        found.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_result_written_just_before_the_end_is_delivered() {
    let (_folder, backend) = fake_backend();
    // A fresh process each time: one that is ending may take a turn and
    // fail it.
    for _ in 0..20 {
        let conversation = backend.open(open_with_key("key")).await.unwrap();
        let found = turn(&backend, &conversation, "last").await;
        assert_eq!(
            found.last(),
            Some(&BackendEvent::TurnEnded {
                reason: TurnEndReason::Failed("the real error".to_string())
            }),
            "{found:?}"
        );
        backend.close(&conversation).await;
    }
}

#[tokio::test]
async fn a_closing_process_holds_its_place_until_it_is_reaped() {
    let (_folder, mut backend) = fake_backend();
    backend.config.max_processes = Some(1);
    let first = backend.open(open_with_key("key")).await.unwrap();
    let second = backend.open(open_with_key("key")).await.unwrap();
    turn(&backend, &first, "hi").await;
    // The test runtime has one thread: nothing runs the closing task
    // between these two calls, so the first child is not reaped yet.
    backend.running_process(&first).unwrap().close();
    let refused = backend
        .start_turn(
            &second,
            TurnInput {
                text: "hi".to_string(),
            },
        )
        .await;
    assert!(refused.is_err());
    for _ in 0..50 {
        if backend.live_processes.load(SeqCst) == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let found = turn(&backend, &second, "hi").await;
    assert_eq!(
        found.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
    backend.close(&second).await;
    backend.close(&first).await;
}

#[tokio::test]
async fn an_interrupt_for_an_ended_turn_does_not_stop_the_next() {
    let (_folder, backend) = fake_backend();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    // The first turn has id 1 and ends.
    turn(&backend, &conversation, "hi").await;
    let mut second = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "wait".to_string(),
            },
        )
        .await
        .unwrap();
    // An interrupt asked while the first turn ran arrives late.
    backend
        .running_process(&conversation)
        .unwrap()
        .interrupt_turn(1);
    // It is dropped: the second turn still runs.
    let mut seen = Vec::new();
    let waited = tokio::time::timeout(std::time::Duration::from_millis(500), async {
        while let Some(event) = second.next().await {
            seen.push(event);
        }
    })
    .await;
    assert!(waited.is_err(), "{seen:?}");
    // An interrupt for it stops it.
    backend.interrupt(&conversation).await.unwrap();
    let rest: Vec<BackendEvent> = second.collect().await;
    assert_eq!(
        rest.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Interrupted
        })
    );
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_tool_that_stops_reading_fails_the_turn_within_the_write_limit() {
    let (_folder, mut backend) = fake_backend();
    backend.config.input_write_limit = std::time::Duration::from_millis(300);
    let mut open = open_with_key("key");
    open.prompt = "stall-input".to_string();
    let conversation = backend.open(open).await.unwrap();
    // Far more than the pipe holds.
    let text = "x".repeat(4 * 1024 * 1024);
    let found = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        turn(&backend, &conversation, &text),
    )
    .await
    .unwrap();
    let ends: Vec<&BackendEvent> = found
        .iter()
        .filter(|event| matches!(event, BackendEvent::TurnEnded { .. }))
        .collect();
    assert_eq!(ends.len(), 1, "{found:?}");
    assert!(matches!(
        ends[0],
        BackendEvent::TurnEnded {
            reason: TurnEndReason::Failed(_)
        }
    ));
    backend.close(&conversation).await;
}

#[tokio::test]
async fn an_idle_close_leaves_no_task_and_the_next_turn_starts_again() {
    let (_folder, mut backend) = fake_backend();
    backend.config.idle_timeout = std::time::Duration::from_millis(100);
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    turn(&backend, &conversation, "hi").await;
    let process = backend.running_process(&conversation).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), process.reaped())
        .await
        .unwrap();
    // The one task that held the input has ended: nothing takes requests.
    assert!(!process.is_open());
    assert_eq!(backend.live_processes.load(SeqCst), 0);
    let found = turn(&backend, &conversation, "hi").await;
    assert_eq!(
        found.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_thrown_away_turn_goes_back_in_the_same_process() {
    let (folder, backend) = fake_backend();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    turn(&backend, &conversation, "hi").await;
    turn(&backend, &conversation, "hi").await;
    let process = backend.running_process(&conversation).unwrap();
    // A turn that is not there is refused.
    assert!(
        backend
            .throw_away(&conversation, TurnMark { turn_index: 5 })
            .await
            .is_err()
    );
    backend
        .throw_away(&conversation, TurnMark { turn_index: 1 })
        .await
        .unwrap();
    // The tool was asked to go back to the message of the second turn.
    let messages = std::fs::read_to_string(folder.path().join("home/messages")).unwrap();
    let rewound = std::fs::read_to_string(folder.path().join("home/rewound")).unwrap();
    assert_eq!(rewound.trim(), messages.lines().nth(1).unwrap());
    // The same process takes the next turn.
    let found = turn(&backend, &conversation, "hi").await;
    assert_eq!(
        found.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
    assert!(std::sync::Arc::ptr_eq(
        &process,
        &backend.running_process(&conversation).unwrap()
    ));
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_refused_rewind_ends_the_running_turn_as_it_really_ended() {
    let (folder, backend) = fake_backend();
    std::fs::create_dir_all(folder.path().join("home")).unwrap();
    std::fs::write(folder.path().join("home/refuse-rewind"), "").unwrap();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    let running = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "wait".to_string(),
            },
        )
        .await
        .unwrap();
    let (thrown, found) = tokio::join!(
        backend.throw_away(&conversation, TurnMark { turn_index: 0 }),
        running.collect::<Vec<BackendEvent>>()
    );
    assert!(thrown.is_err());
    let ends: Vec<&BackendEvent> = found
        .iter()
        .filter(|event| matches!(event, BackendEvent::TurnEnded { .. }))
        .collect();
    assert_eq!(
        ends,
        vec![&BackendEvent::TurnEnded {
            reason: TurnEndReason::Interrupted
        }]
    );
    backend.close(&conversation).await;
}

#[tokio::test]
async fn an_unanswered_rewind_fails_within_its_limit_though_the_tool_keeps_writing() {
    let (folder, mut backend) = fake_backend();
    backend.config.rewind_answer_limit = std::time::Duration::from_millis(500);
    std::fs::create_dir_all(folder.path().join("home")).unwrap();
    std::fs::write(folder.path().join("home/chatty-rewind"), "").unwrap();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    let running = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "wait".to_string(),
            },
        )
        .await
        .unwrap();
    let (thrown, found) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        tokio::join!(
            backend.throw_away(&conversation, TurnMark { turn_index: 0 }),
            running.collect::<Vec<BackendEvent>>()
        )
    })
    .await
    .unwrap();
    assert!(thrown.is_err());
    let ends: Vec<&BackendEvent> = found
        .iter()
        .filter(|event| matches!(event, BackendEvent::TurnEnded { .. }))
        .collect();
    assert_eq!(
        ends,
        vec![&BackendEvent::TurnEnded {
            reason: TurnEndReason::Interrupted
        }]
    );
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_mark_from_before_a_restart_is_refused() {
    let (folder, backend) = fake_backend();
    let conversation = backend.open(open_with_key("key")).await.unwrap();
    turn(&backend, &conversation, "hi").await;
    let first = backend.running_process(&conversation).unwrap();
    first.close();
    first.reaped().await;
    // The new process takes turn 1, not a second turn 0.
    turn(&backend, &conversation, "hi").await;
    assert!(
        backend
            .throw_away(&conversation, TurnMark { turn_index: 0 })
            .await
            .is_err()
    );
    backend
        .throw_away(&conversation, TurnMark { turn_index: 1 })
        .await
        .unwrap();
    let messages = std::fs::read_to_string(folder.path().join("home/messages")).unwrap();
    let rewound = std::fs::read_to_string(folder.path().join("home/rewound")).unwrap();
    assert_eq!(rewound.trim(), messages.lines().nth(1).unwrap());
    backend.close(&conversation).await;
}

#[tokio::test]
async fn the_operations_that_wait_refuse() {
    let backend = ClaudeCodeBackend::new(ClaudeCodeConfig::new("claude".into(), "home".into()));
    let conversation = backend
        .open(OpenConversation {
            prompt: String::new(),
            model_name: "haiku".to_string(),
            tools: Vec::new(),
            tool_server: None,
            resume_session: None,
        })
        .await
        .unwrap();
    assert!(
        backend
            .add_to_turn(&conversation, "x".to_string())
            .await
            .is_err()
    );
    assert!(backend.copy(&conversation, None).await.is_err());
}

/// A real turn with the installed `claude`. Run by hand:
/// `HEEM_CLAUDE_BINARY=~/.local/bin/claude cargo nextest run -p heem-ai --run-ignored only real_claude`
/// The tool must be signed in under its normal home: the empty home leaves
/// `CLAUDE_CONFIG_DIR` as the environment has it.
#[tokio::test]
#[ignore = "needs the real claude, signed in"]
async fn real_claude_answers_a_turn() {
    let binary = std::env::var("HEEM_CLAUDE_BINARY").unwrap_or_else(|_| "claude".to_string());
    let backend = ClaudeCodeBackend::new(ClaudeCodeConfig::new(binary.into(), "".into()));
    let conversation = backend
        .open(OpenConversation {
            prompt: "Answer in two words.".to_string(),
            model_name: "haiku".to_string(),
            tools: Vec::new(),
            tool_server: None,
            resume_session: None,
        })
        .await
        .unwrap();
    let stream = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "Say hello.".to_string(),
            },
        )
        .await
        .unwrap();
    let found: Vec<BackendEvent> = stream.collect().await;
    backend.close(&conversation).await;
    assert!(
        found
            .iter()
            .any(|event| matches!(event, BackendEvent::Text(_))),
        "{found:?}"
    );
    assert_eq!(
        found.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
}

/// A turn that planted a fact is thrown away in the running process, and
/// the next turn does not know it. Run by hand like the test above.
#[tokio::test]
#[ignore = "needs the real claude, signed in"]
async fn real_claude_forgets_a_thrown_away_turn() {
    let binary = std::env::var("HEEM_CLAUDE_BINARY").unwrap_or_else(|_| "claude".to_string());
    let backend = ClaudeCodeBackend::new(ClaudeCodeConfig::new(binary.into(), "".into()));
    let conversation = backend
        .open(OpenConversation {
            prompt: "Answer in one word.".to_string(),
            model_name: "haiku".to_string(),
            tools: Vec::new(),
            tool_server: None,
            resume_session: None,
        })
        .await
        .unwrap();
    turn(
        &backend,
        &conversation,
        "The secret word is PINEAPPLE. Say ok.",
    )
    .await;
    turn(
        &backend,
        &conversation,
        "The secret word is now BANANA. Say ok.",
    )
    .await;
    backend
        .throw_away(&conversation, TurnMark { turn_index: 1 })
        .await
        .unwrap();
    let found = turn(&backend, &conversation, "What is the secret word?").await;
    backend.close(&conversation).await;
    let text: String = found
        .iter()
        .filter_map(|event| match event {
            BackendEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains("PINEAPPLE"), "{text}");
    assert!(!text.contains("BANANA"), "{text}");
}
