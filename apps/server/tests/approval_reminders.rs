//! Approval reminders in the running server: every third answer, after silence,
//! the settings, and a restart. The time is moved by editing the stored counters.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server_with_tools};
use heem_core::approvals::{APPROVAL_REMINDER_SENTENCE, ApprovalKind};
use heem_core::fakes::{FakeTool, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, ChatRole, StopReason, ToolCall};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;
use heem_core::settings::SettingOwner;
use heem_protocol::Envelope;
use heem_protocol::ids::Version;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{Assistant, NewAssistant};
use heem_server::bootstrap::send_due_approval_reminders;
use heem_server::conversation::store::ConversationStore;
use heem_server::settings::SqliteSettingStore;
use serde_json::json;

struct Setup {
    server: RunningServer,
    client: TestClient,
    granted: Granted,
    assistant: Assistant,
    folder: tempfile::TempDir,
    _sink: SmtpSink,
}

fn words(words: &str) -> Vec<AiEvent> {
    vec![
        AiEvent::Text(words.to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]
}

/// The model asks for the approval with this call id.
fn asks(call_id: &str) -> Vec<AiEvent> {
    vec![
        AiEvent::ToolCall(ToolCall {
            id: call_id.to_string(),
            name: "test.water_plants".to_string(),
            args: json!({}),
        }),
        AiEvent::Done {
            stop: StopReason::ToolCalls,
        },
    ]
}

/// A server with a signed-in admin device. The model asks one approval at the
/// first request, then answers `answers` more typed messages.
async fn setup(answers: usize) -> Setup {
    let mut script = vec![asks("call-1"), words("I have asked.")];
    script.extend((0..answers).map(|_| words("Answer.")));
    setup_with_script(script).await
}

/// A server with a signed-in admin device, the model following `script`, and
/// "Water the plants" typed once.
async fn setup_with_script(script: Vec<Vec<AiEvent>>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.water_plants".to_string(),
            module: "test".to_string(),
            description: "Water the plants.".to_string(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        },
        Ok(json!({ "watered": true })),
    ));
    let server = start_server_with_tools(folder.path(), vec![tool]).await;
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
    server
        .state
        .conversations
        .providers()
        .insert("scripted", Arc::new(ScriptedAiProvider::new(script)));
    let mut setup = Setup {
        server,
        client,
        granted,
        assistant,
        folder,
        _sink: sink,
    };
    type_and_wait(&mut setup, "Water the plants").await;
    setup
}

/// Type a text and collect the assistant's lines until the device is idle again.
async fn type_and_wait(setup: &mut Setup, text: &str) -> Vec<(u32, String)> {
    setup
        .client
        .send(&Typed {
            assistant: setup.assistant.id.clone(),
            text: text.to_string(),
        })
        .await;
    let mut lines = Vec::new();
    loop {
        let envelope: Envelope = setup.client.next_envelope().await.expect("still connected");
        if let Some(Ok(text)) = envelope.decode::<VoiceText>()
            && text.from == Speaker::Assistant
        {
            lines.push((text.line, text.append));
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            return lines;
        }
    }
}

fn number(server: &RunningServer, sql: &str) -> i64 {
    server
        .state
        .database
        .with(|connection| connection.query_row(sql, [], |row| row.get(0)))
        .unwrap()
}

fn run(server: &RunningServer, sql: &str) {
    server
        .state
        .database
        .with(|connection| connection.execute(sql, []))
        .unwrap();
}

fn entries(server: &RunningServer) -> i64 {
    number(server, "SELECT count(*) FROM conversation_entries")
}

fn counters(server: &RunningServer) -> i64 {
    number(server, "SELECT count(*) FROM approval_reminder_counters")
}

/// The counters say the person has been silent for a long time.
fn make_silent(server: &RunningServer) {
    run(
        server,
        "UPDATE approval_reminder_counters SET last_activity_at = 0",
    );
}

#[tokio::test]
async fn the_third_answer_after_asking_is_followed_by_a_reminder_line() {
    let mut setup = setup(3).await;
    assert_eq!(counters(&setup.server), 1);
    // The turn that asked is not counted: two answers more, and no reminder.
    for text in ["a", "b"] {
        let lines = type_and_wait(&mut setup, text).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
    }
    let lines = type_and_wait(&mut setup, "c").await;
    // Lines 1 to 6 are used: the answer is line 8, the reminder the next one.
    assert_eq!(
        lines,
        vec![
            (8, "Answer.".to_string()),
            (9, APPROVAL_REMINDER_SENTENCE.to_string())
        ]
    );

    // The model sees the answer and the reminder as one assistant message.
    let id: String = setup
        .server
        .state
        .database
        .with(|connection| {
            connection.query_row("SELECT conversation_id FROM conversations", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
    let store = ConversationStore::new(
        setup.server.state.database.clone(),
        setup.server.state.clock.clone(),
    );
    let messages = store.messages(&id).unwrap();
    let last = messages.last().unwrap();
    assert_eq!(last.role, ChatRole::Assistant);
    assert_eq!(last.text, format!("Answer. {APPROVAL_REMINDER_SENTENCE}"));
    assert!(messages.windows(2).all(|pair| {
        !(pair[0].role == ChatRole::Assistant
            && pair[1].role == ChatRole::Assistant
            && pair[0].tool_calls.is_empty()
            && pair[1].tool_calls.is_empty())
    }));
}

#[tokio::test]
async fn silence_reminds_once_on_the_device_of_the_latest_turn() {
    let mut setup = setup(0).await;
    // Not silent yet: nothing happens.
    let before = entries(&setup.server);
    send_due_approval_reminders(&setup.server.state);
    assert_eq!(entries(&setup.server), before);

    make_silent(&setup.server);
    // Still remembered, and a known last-active time to compare with.
    let known = setup.server.state.clock.now().0 - 1000;
    run(
        &setup.server,
        &format!("UPDATE conversations SET last_active_at = {known}"),
    );
    send_due_approval_reminders(&setup.server.state);

    let (text, _): (VoiceText, _) = setup.client.expect().await;
    assert_eq!(text.line, 3);
    assert_eq!(text.from, Speaker::Assistant);
    assert_eq!(text.append, APPROVAL_REMINDER_SENTENCE);
    assert_eq!(entries(&setup.server), before + 1);
    // A reminder does not keep the conversation alive.
    assert_eq!(
        number(&setup.server, "SELECT last_active_at FROM conversations"),
        known
    );

    // Both counters started again: nothing more at once.
    send_due_approval_reminders(&setup.server.state);
    assert_eq!(entries(&setup.server), before + 1);
}

#[tokio::test]
async fn a_settled_approval_or_a_stopped_conversation_loses_its_counters() {
    let settled = setup(0).await;
    let before = entries(&settled.server);
    make_silent(&settled.server);
    run(&settled.server, "DELETE FROM approvals");
    send_due_approval_reminders(&settled.server.state);
    assert_eq!(counters(&settled.server), 0);
    assert_eq!(entries(&settled.server), before);

    let stopped = setup(0).await;
    let before = entries(&stopped.server);
    make_silent(&stopped.server);
    run(
        &stopped.server,
        "UPDATE conversations SET last_active_at = 0",
    );
    send_due_approval_reminders(&stopped.server.state);
    assert_eq!(counters(&stopped.server), 0);
    assert_eq!(entries(&stopped.server), before);
}

#[tokio::test]
async fn a_person_can_turn_each_kind_of_reminder_off() {
    let mut setup = setup(3).await;
    let person = setup.granted.person.clone().unwrap();
    let settings = SqliteSettingStore::new(setup.server.state.database.clone());
    for key in [
        "approval_reminder_after_answers",
        "approval_reminder_on_silence",
    ] {
        settings
            .put(
                &SettingOwner::Person(person.clone()),
                key,
                &json!(false),
                Version(1),
            )
            .unwrap();
    }
    for text in ["a", "b", "c"] {
        let lines = type_and_wait(&mut setup, text).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
    }
    let before = entries(&setup.server);
    make_silent(&setup.server);
    send_due_approval_reminders(&setup.server.state);
    assert_eq!(entries(&setup.server), before);
}

#[tokio::test]
async fn a_turn_that_asks_again_starts_the_counting_again() {
    let mut setup = setup_with_script(vec![
        asks("call-1"),
        words("I have asked."),
        words("Answer."),
        words("Answer."),
        asks("call-2"),
        words("I have asked again."),
    ])
    .await;
    for text in ["a", "b"] {
        type_and_wait(&mut setup, text).await;
    }
    assert_eq!(
        number(
            &setup.server,
            "SELECT answers_since_reminder FROM approval_reminder_counters"
        ),
        2
    );
    let lines = type_and_wait(&mut setup, "and the garden").await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        number(
            &setup.server,
            "SELECT answers_since_reminder FROM approval_reminder_counters"
        ),
        0
    );
}

#[tokio::test]
async fn an_approval_asked_in_a_turn_that_fails_is_still_counted() {
    // The request after asking has no script left, so the turn fails.
    let setup = setup_with_script(vec![asks("call-1")]).await;
    assert_eq!(number(&setup.server, "SELECT count(*) FROM approvals"), 1);
    assert_eq!(counters(&setup.server), 1);
}

#[tokio::test]
async fn the_counters_survive_a_restart_and_a_pass_reminds_a_silent_conversation() {
    let setup = setup(0).await;
    assert_eq!(counters(&setup.server), 1);
    let before = entries(&setup.server);
    let Setup {
        server,
        folder,
        client,
        ..
    } = setup;
    drop(client);
    server.shutdown().await;

    let server = start_server_with_tools(folder.path(), Vec::new()).await;
    assert_eq!(counters(&server), 1);
    // Whether the restarted server's own first pass or this call sends it, one
    // reminder is saved: a reminder restarts the counters. The device is gone,
    // but the line is saved.
    make_silent(&server);
    send_due_approval_reminders(&server.state);
    assert_eq!(entries(&server), before + 1);
}
