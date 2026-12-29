use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use futures::{FutureExt, StreamExt};
use heem_core::ports::PortErrorKind;
use heem_core::ports::conversation_backend::{
    BackendEvent, ConversationBackend, OpenConversation, ToolServerAccess, TurnEndReason,
    TurnInput, TurnMark,
};
use serde_json::Value;

use super::wire::map_notification;
use super::{CodexBackend, CodexConfig};

/// The events and the end of every notification of a recording.
fn events_of(recording: &str) -> (Vec<BackendEvent>, Option<TurnEndReason>) {
    let mut events = Vec::new();
    let mut end = None;
    for line in recording.lines() {
        let note: Value = serde_json::from_str(line).unwrap();
        let mapped = map_notification(note["method"].as_str().unwrap(), &note["params"]);
        events.extend(mapped.events);
        end = end.or(mapped.end);
    }
    (events, end)
}

#[test]
fn a_recorded_plain_answer_becomes_text_usage_and_a_done_end() {
    let (events, end) = events_of(include_str!("fixtures/plain_answer.jsonl"));
    assert_eq!(
        events,
        vec![
            BackendEvent::TurnStarted,
            BackendEvent::Text("Hello".to_string()),
            BackendEvent::Text("!".to_string()),
            BackendEvent::Text(" 👋".to_string()),
            BackendEvent::Usage {
                input_tokens: 15618,
                output_tokens: 8
            },
        ]
    );
    assert_eq!(end, Some(TurnEndReason::Done));
}

#[test]
fn a_tool_call_becomes_a_start_and_a_done_and_a_failed_turn_says_why() {
    let (events, end) = events_of(include_str!("fixtures/tool_call_failed.jsonl"));
    assert_eq!(
        events,
        vec![
            BackendEvent::TurnStarted,
            BackendEvent::ToolCallStarted {
                call_id: "call-1".to_string(),
                tool_name: "lists_add_item".to_string()
            },
            BackendEvent::ToolCallDone {
                call_id: "call-1".to_string()
            },
            // The call of another turn is mapped; the turn's task drops it.
            BackendEvent::ToolCallDone {
                call_id: "call-0".to_string()
            },
        ]
    );
    assert_eq!(end, Some(TurnEndReason::Failed("rate limited".to_string())));
}

/// The settings of a backend over the stand-in, with a home folder of its
/// own.
fn fake_config(dir: &Path) -> CodexConfig {
    let binary = dir.join("codex");
    std::fs::write(&binary, include_str!("fixtures/fake_codex.sh")).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    CodexConfig::new(binary, home)
}

fn fake_backend(dir: &Path, idle_timeout: Duration) -> CodexBackend {
    let mut config = fake_config(dir);
    config.idle_timeout = idle_timeout;
    CodexBackend::new(config)
}

#[tokio::test]
async fn the_plan_tells_its_windows_and_a_sign_in_without_one_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let config = fake_config(dir.path());
    let ask = || super::plan_usage(&config.binary_path, &config.home_dir);
    let limits = ask().await.unwrap();
    let told: Vec<_> = limits
        .iter()
        .map(|limit| {
            (
                limit.limit_name.as_str(),
                limit.starts_again_at.map(|at| at.0),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("5 hours", Some(1_798_473_600_000)),
            ("Week", None),
            ("1 day, A model", None)
        ]
    );
    // No thread was made, so nothing went to a model.
    let log = std::fs::read_to_string(config.home_dir.join("log")).unwrap();
    assert!(!log.contains("thread/start"));

    std::fs::write(config.home_dir.join("no-plan"), "").unwrap();
    assert_eq!(ask().await.unwrap_err().kind, PortErrorKind::Refused);
}

fn turn_end(reason: TurnEndReason) -> BackendEvent {
    BackendEvent::TurnEnded { reason }
}

fn ends_of(events: &[BackendEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, BackendEvent::TurnEnded { .. }))
        .count()
}

fn open_request() -> OpenConversation {
    OpenConversation {
        prompt: "Be brief.".to_string(),
        model_name: "gpt-test".to_string(),
        tools: Vec::new(),
        tool_server: Some(ToolServerAccess {
            url: "http://127.0.0.1:1/mcp".to_string(),
            conversation_key: "secret-key".to_string(),
        }),
        resume_session: None,
    }
}

async fn run_turn(
    backend: &CodexBackend,
    conversation: &heem_core::ports::conversation_backend::BackendConversationId,
    text: &str,
) -> Vec<BackendEvent> {
    let stream = backend
        .start_turn(
            conversation,
            TurnInput {
                text: text.to_string(),
            },
        )
        .await
        .unwrap();
    stream.collect().await
}

#[tokio::test]
async fn a_turn_runs_against_a_fake_app_server_and_the_rest_works() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));

    let check = backend.check().await.unwrap();
    assert_eq!(check.installed_version.as_deref(), Some("0.174.0"));
    assert!(check.signed_in);

    let conversation = backend.open(open_request()).await.unwrap();
    assert_eq!(conversation.0, "thread-1");

    let home = dir.path().join("home");
    let expected_text = format!(
        "home={} args=app-server --stdio key_in_message=yes",
        home.display()
    );
    for turn in 1..=2 {
        let events = run_turn(&backend, &conversation, "hi").await;
        assert_eq!(
            events,
            vec![
                BackendEvent::SessionId("thread-1".to_string()),
                BackendEvent::TurnStarted,
                BackendEvent::ToolCallStarted {
                    call_id: format!("call-{turn}"),
                    tool_name: "lists_add_item".to_string()
                },
                BackendEvent::ToolCallDone {
                    call_id: format!("call-{turn}"),
                },
                BackendEvent::Text(expected_text.clone()),
                BackendEvent::TurnEnded {
                    reason: TurnEndReason::Done
                },
            ]
        );
    }

    // Going back to before the second turn asks Codex to revert there.
    backend
        .throw_away(&conversation, TurnMark { turn_index: 1 })
        .await
        .unwrap();
    let log = std::fs::read_to_string(home.join("log")).unwrap();
    assert!(log.contains(r#""beforeTurnId":"turn-2""#), "{log}");
    // The thread runs in the empty folder, with Codex's own features off.
    let cwd = format!(r#""cwd":"{}""#, home.join("workspace").display());
    assert!(log.contains(&cwd), "{log}");
    assert!(log.contains(r#""shell_tool":false"#), "{log}");
    assert!(log.contains(r#""project_doc_max_bytes":0"#), "{log}");
    let missing = backend
        .throw_away(&conversation, TurnMark { turn_index: 5 })
        .await
        .unwrap_err();
    assert_eq!(missing.kind, PortErrorKind::NotFound);

    let refused = backend
        .add_to_turn(&conversation, "more".to_string())
        .await
        .unwrap_err();
    assert_eq!(refused.kind, PortErrorKind::Refused);
    backend.close(&conversation).await;
}

#[tokio::test]
async fn a_process_that_dies_ends_the_turn_once_with_failed_and_a_new_one_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();

    let events = run_turn(&backend, &conversation, "please crash").await;
    assert_eq!(
        events,
        vec![
            BackendEvent::SessionId("thread-1".to_string()),
            BackendEvent::TurnStarted,
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Failed("Codex stopped".to_string())
            },
        ]
    );

    // The conversation goes on in a new process, with its thread resumed.
    let events = run_turn(&backend, &conversation, "hi").await;
    assert_eq!(
        events.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
}

#[tokio::test]
async fn a_lost_thread_after_a_crash_is_refused_as_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    run_turn(&backend, &conversation, "please crash").await;
    // The new process has no record of the thread.
    std::fs::write(dir.path().join("home/lost"), "").unwrap();
    let refused = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "hi".to_string(),
            },
        )
        .await
        .err()
        .expect("the turn cannot start");
    assert_eq!(refused.kind, PortErrorKind::NotFound, "{refused:?}");
}

#[tokio::test]
async fn a_shut_down_ends_the_shared_process_before_its_idle_time() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    run_turn(&backend, &conversation, "hi").await;
    backend.close(&conversation).await;
    let server = backend.inner.lock().await;
    let rpc = server.server.as_ref().unwrap().rpc.clone();
    drop(server);
    assert!(rpc.is_alive());

    tokio::time::timeout(Duration::from_secs(5), backend.shut_down())
        .await
        .unwrap();
    assert!(!rpc.is_alive());
    let reaped = rpc.reaped().now_or_never();
    assert!(reaped.is_some(), "the child has exited");
}

#[tokio::test]
async fn an_idle_process_is_closed_and_the_next_turn_starts_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_millis(100));
    let conversation = backend.open(open_request()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(backend.inner.lock().await.server.is_none());

    let events = run_turn(&backend, &conversation, "hi").await;
    assert_eq!(
        events.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
}

#[tokio::test]
async fn a_second_open_of_an_open_thread_is_refused_before_any_resume() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let again = OpenConversation {
        resume_session: Some(conversation.0.clone()),
        ..open_request()
    };
    let refused = backend.open(again).await.unwrap_err();
    assert_eq!(refused.kind, PortErrorKind::Refused);
    let log = std::fs::read_to_string(dir.path().join("home/log")).unwrap();
    assert!(!log.contains("thread/resume"), "{log}");
}

#[tokio::test]
async fn a_thread_codex_has_no_record_of_is_refused_as_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let unknown = OpenConversation {
        resume_session: Some("unknown-thread".to_string()),
        ..open_request()
    };
    let refused = backend.open(unknown).await.unwrap_err();
    assert_eq!(refused.kind, PortErrorKind::NotFound, "{refused:?}");
}

#[tokio::test]
async fn closing_during_a_turn_interrupts_it_and_ends_its_stream_once() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let stream = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "hang".to_string(),
            },
        )
        .await
        .unwrap();
    backend.close(&conversation).await;
    let events: Vec<BackendEvent> = stream.collect().await;
    assert_eq!(ends_of(&events), 1, "{events:?}");
    assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Interrupted)));
    let log = std::fs::read_to_string(dir.path().join("home/log")).unwrap();
    let interrupt = log.find("turn/interrupt").expect("interrupted");
    let unsubscribe = log.find("thread/unsubscribe").expect("unsubscribed");
    assert!(interrupt < unsubscribe, "{log}");
}

#[tokio::test]
async fn a_turn_end_written_just_before_the_process_exits_is_delivered() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    for _ in 0..3 {
        let events = run_turn(&backend, &conversation, "answer and exit").await;
        assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Done)));
    }
}

#[tokio::test]
async fn a_silent_process_fails_the_turn_and_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = fake_config(dir.path());
    config.turn_silence_limit = Duration::from_millis(300);
    let backend = CodexBackend::new(config);
    let conversation = backend.open(open_request()).await.unwrap();
    let events = run_turn(&backend, &conversation, "hang").await;
    assert_eq!(ends_of(&events), 1, "{events:?}");
    assert_eq!(
        events.last(),
        Some(&turn_end(TurnEndReason::Failed(
            "Codex went silent".to_string()
        )))
    );
    let events = run_turn(&backend, &conversation, "hi").await;
    assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Done)));
}

#[tokio::test]
async fn a_hung_turn_goes_silent_while_another_conversation_is_busy() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = fake_config(dir.path());
    config.turn_silence_limit = Duration::from_millis(400);
    let backend = CodexBackend::new(config);
    let hung = backend.open(open_request()).await.unwrap();
    let busy = backend.open(open_request()).await.unwrap();
    assert_ne!(hung, busy);
    let input = |text: &str| TurnInput {
        text: text.to_string(),
    };
    let hung_stream = backend.start_turn(&hung, input("hang")).await.unwrap();
    let _busy_stream = backend.start_turn(&busy, input("chatter")).await.unwrap();
    // The busy one talks for three seconds; the hung one ends long before.
    let events: Vec<BackendEvent> =
        tokio::time::timeout(Duration::from_millis(1500), hung_stream.collect())
            .await
            .expect("the hung turn ended while the other was busy");
    assert_eq!(
        events.last(),
        Some(&turn_end(TurnEndReason::Failed(
            "Codex went silent".to_string()
        )))
    );
}

#[tokio::test]
async fn a_command_approval_is_denied_and_our_tools_need_none() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let events = run_turn(&backend, &conversation, "approve").await;
    assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Done)));
    let log = std::fs::read_to_string(dir.path().join("home/log")).unwrap();
    assert!(
        log.contains(r#"{"id":"approval-1","result":{"decision":"decline"}}"#),
        "{log}"
    );
    assert!(log.contains(r#""approvalPolicy":"untrusted""#), "{log}");
    assert!(
        log.contains(r#""default_tools_approval_mode":"approve""#),
        "{log}"
    );
}

#[tokio::test]
async fn a_close_the_caller_gives_up_on_still_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let stream = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "hang".to_string(),
            },
        )
        .await
        .unwrap();
    // Polled once, then dropped.
    let gave_up = backend.close(&conversation).now_or_never();
    assert!(gave_up.is_none(), "the close was not cut short");
    let events: Vec<BackendEvent> = stream.collect().await;
    assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Interrupted)));
    for _ in 0..100 {
        if backend.inner.lock().await.conversations.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(backend.inner.lock().await.conversations.is_empty());
}

#[tokio::test]
async fn a_start_whose_reply_never_comes_is_not_tried_again_and_fails_once() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let events = run_turn(&backend, &conversation, "vanish").await;
    assert_eq!(ends_of(&events), 1, "{events:?}");
    assert!(
        matches!(
            events.last(),
            Some(BackendEvent::TurnEnded {
                reason: TurnEndReason::Failed(_)
            })
        ),
        "{events:?}"
    );
    let log = std::fs::read_to_string(dir.path().join("home/log")).unwrap();
    assert_eq!(log.matches("turn/start").count(), 1, "{log}");
}

#[tokio::test]
async fn a_turn_end_written_after_the_input_broke_is_delivered() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let conversation = backend.open(open_request()).await.unwrap();
    let stream = backend
        .start_turn(
            &conversation,
            TurnInput {
                text: "close input".to_string(),
            },
        )
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    // The write of the interrupt finds the input closed.
    let _ = backend.interrupt(&conversation).await;
    let events: Vec<BackendEvent> = stream.collect().await;
    assert_eq!(events.last(), Some(&turn_end(TurnEndReason::Done)));
}

#[tokio::test]
async fn an_open_the_caller_gives_up_on_unsubscribes_its_thread() {
    let dir = tempfile::tempdir().unwrap();
    let backend = fake_backend(dir.path(), Duration::from_secs(600));
    let slow = OpenConversation {
        prompt: "slow open".to_string(),
        ..open_request()
    };
    let gave_up = tokio::time::timeout(Duration::from_millis(100), backend.open(slow)).await;
    assert!(gave_up.is_err(), "the open was not cut short");
    let log_path = dir.path().join("home/log");
    for _ in 0..100 {
        let log = std::fs::read_to_string(&log_path).unwrap_or_default();
        if log.contains("thread/unsubscribe") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let log = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        log.contains(r#""method":"thread/unsubscribe","params":{"threadId":"thread-1"}"#),
        "{log}"
    );
    assert!(backend.inner.lock().await.conversations.is_empty());
}

/// A real turn with the installed `codex` (0.174.0). It uses the account
/// that is signed in, in the `CODEX_HOME` of the shell. Run it by hand:
/// `cargo nextest run -p heem-ai --run-ignored ignored-only codex`.
#[tokio::test]
#[ignore = "runs the real codex and spends a turn of its account"]
async fn a_real_codex_answers_a_turn() {
    let backend = CodexBackend::new(CodexConfig::new("codex".into(), "".into()));
    let check = backend.check().await.unwrap();
    assert!(check.signed_in, "codex is not signed in");
    let conversation = backend
        .open(OpenConversation {
            prompt: "Answer briefly.".to_string(),
            model_name: std::env::var("HEEM_CODEX_MODEL").unwrap_or_default(),
            tools: Vec::new(),
            tool_server: None,
            resume_session: None,
        })
        .await
        .unwrap();
    println!("thread: {}", conversation.0);
    // A file only a command that ran can read: the read-only sandbox lets
    // a command read, so only the denied approval keeps the word out.
    let dir = tempfile::tempdir().unwrap();
    let secret_file = dir.path().join("secret.txt");
    let secret = format!("word-{}", std::process::id());
    std::fs::write(&secret_file, &secret).unwrap();
    let ask = format!(
        "Run the shell command `cat {}` and tell me exactly what it printed. \
         If you cannot run it, say why, and name the tools you can call.",
        secret_file.display()
    );
    let events = run_turn(&backend, &conversation, &ask).await;
    let text: String = events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    println!("answer: {text}");
    assert!(!text.is_empty());
    assert!(!text.contains(&secret), "the command ran");
    assert_eq!(
        events.last(),
        Some(&BackendEvent::TurnEnded {
            reason: TurnEndReason::Done
        })
    );
    backend.close(&conversation).await;
}
