//! Notifications and feedback in the real server: a tool call reaches the device,
//! and what the device does with it comes back.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server, start_server_with_tools};
use heem_core::approvals::{Answerer, ApprovalAnswer, ApprovalKind};
use heem_core::fakes::{FakeTool, ScriptedAiProvider};
use heem_core::notifications::{RoutingRule, RuleTarget, RuleWhat, RuleWhen};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::ToolSpec;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::Version;
use heem_protocol::notifications::{
    Arrival, NotificationActed, NotificationAction, NotificationDelivered, NotificationKind,
    NotificationOwner, NotificationRemoved,
};
use heem_protocol::people::Role;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{Speaker, Typed, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{Assistant, NewAssistant};
use heem_server::bootstrap::{NOTIFICATION_ROUTING_RULES_SETTING, load_notification_settings};
use heem_server::settings::SqliteSettingStore;
use serde_json::{Value, json};

const ADMIN: &str = "admin@example.org";

struct Setup {
    server: RunningServer,
    admin: TestClient,
    admin_granted: Granted,
    assistant: Assistant,
    sink: SmtpSink,
    _folder: tempfile::TempDir,
}

/// A server with a signed-in admin device and an assistant whose model calls
/// one tool, then says it is done.
async fn setup(tool: &str, args: Value) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let admin_granted = admin.sign_in_personal(&sink, ADMIN).await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(vec![
        vec![
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: tool.to_string(),
                args,
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        vec![
            AiEvent::Text("Done.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
    ]));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider);
    Setup {
        server,
        admin,
        admin_granted,
        assistant,
        sink,
        _folder: folder,
    }
}

/// The server does not know which device is a phone yet, so no notification is
/// routed without a rule. Route everything of an owner to the admin's device.
fn route_to_admin_device(setup: &Setup, owner: NotificationOwner) {
    let rules = vec![RoutingRule {
        rule_id: "to-admin".to_string(),
        owner,
        what: RuleWhat::Everything,
        when: RuleWhen::Always,
        targets: vec![RuleTarget::Device(setup.admin_granted.device.clone())],
        arrival: Arrival::Sound,
    }];
    let state = &setup.server.state;
    SqliteSettingStore::new(state.database.clone())
        .put(
            &SettingOwner::Household,
            NOTIFICATION_ROUTING_RULES_SETTING,
            &serde_json::to_value(rules).unwrap(),
            Version(1),
        )
        .unwrap();
    load_notification_settings(state);
}

#[tokio::test]
async fn a_notification_from_the_tool_reaches_the_device_and_its_action_comes_back() {
    let mut setup = setup(
        "notifications.send",
        json!({ "person": ADMIN, "title": "Bins out", "body": "Tonight" }),
    )
    .await;
    let person = setup.admin_granted.person.clone().unwrap();
    route_to_admin_device(&setup, NotificationOwner::Person { person });

    setup
        .admin
        .send(&Typed {
            assistant: setup.assistant.id.clone(),
            text: "Remind me about the bins".to_string(),
        })
        .await;
    let (delivered, _) = setup.admin.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.title, "Bins out");
    assert_eq!(delivered.notification.body, "Tonight");

    let notification_id = delivered.notification.notification_id.clone();
    setup
        .admin
        .send(&NotificationActed {
            notification_id: notification_id.clone(),
            action: NotificationAction::Delete,
        })
        .await;
    let (removed, _) = setup.admin.expect::<NotificationRemoved>().await;
    assert_eq!(removed.notification_id, notification_id);
}

#[tokio::test]
async fn a_tool_that_needs_an_approval_waits_for_the_device_answer() {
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
    let folder = tempfile::tempdir().unwrap();
    let server = start_server_with_tools(folder.path(), vec![tool.clone()]).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN).await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let text = |words: &str, stop| vec![AiEvent::Text(words.to_string()), AiEvent::Done { stop }];
    server.state.conversations.providers().insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![
            vec![
                AiEvent::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "test.water_plants".to_string(),
                    args: json!({}),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            text("I have asked.", StopReason::Finished),
            text("Watered.", StopReason::Finished),
        ])),
    );

    admin
        .send(&Typed {
            assistant: assistant.id.clone(),
            text: "Water the plants".to_string(),
        })
        .await;
    // No routing rule is needed: an approval asked in a conversation goes to
    // the device the person is talking to.
    let (delivered, _) = admin.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.kind, NotificationKind::Approval);
    assert!(delivered.notification.needs_answer);
    assert!(tool.calls().is_empty());

    admin
        .send(&NotificationActed {
            notification_id: delivered.notification.notification_id,
            action: NotificationAction::Approve,
        })
        .await;
    loop {
        let (line, _) = admin.expect::<VoiceText>().await;
        if line.from == Speaker::Assistant && line.append.contains("Watered.") {
            break;
        }
    }
    assert_eq!(tool.calls().len(), 1);
}

#[tokio::test]
async fn an_approved_tool_whose_turn_cannot_start_is_closed_and_the_person_is_told() {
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
    let folder = tempfile::tempdir().unwrap();
    let server = start_server_with_tools(folder.path(), vec![tool.clone()]).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, ADMIN).await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    server.state.conversations.providers().insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![
            vec![
                AiEvent::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "test.water_plants".to_string(),
                    args: json!({}),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("I have asked.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ])),
    );
    admin
        .send(&Typed {
            assistant: assistant.id.clone(),
            text: "Water the plants".to_string(),
        })
        .await;
    admin.expect::<NotificationDelivered>().await;

    // The device is revoked while the approval waits. A revoked device cannot
    // answer, so the person's answer is given to the approvals directly.
    server
        .state
        .identity
        .revoke_device(&granted.device)
        .unwrap();
    let approval_id = server.state.approvals.pending().unwrap()[0]
        .approval_id
        .clone();
    let answerer = Answerer {
        person: granted.person.clone(),
        is_admin: true,
        on_household_device: false,
    };
    server
        .state
        .approvals
        .answer(
            &approval_id,
            &answerer,
            &granted.device,
            ApprovalAnswer::Yes,
        )
        .await
        .unwrap();

    let owner = NotificationOwner::Person {
        person: granted.person.clone().unwrap(),
    };
    let mut told = false;
    for _ in 0..100 {
        told = server
            .state
            .notifications
            .list_for(&owner, granted.person.as_ref())
            .iter()
            .any(|item| {
                item.kind == NotificationKind::Notification
                    && item.title == "An approved action did not happen"
                    && item.body.contains("test.water_plants")
            });
        if told {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(
        told,
        "the person was not told: {:?} pending {:?}",
        server
            .state
            .notifications
            .list_for(&owner, granted.person.as_ref()),
        server.state.approvals.pending().unwrap().len()
    );
    assert!(tool.calls().is_empty());
    // The step is closed: nothing is owed any more.
    let report = server
        .state
        .approvals
        .complete_owed_follow_ups()
        .await
        .unwrap();
    assert!(report.completed.is_empty() && report.failed.is_empty());
}

#[tokio::test]
async fn a_report_filed_with_the_feedback_tool_reaches_the_admins() {
    let mut setup = setup(
        "feedback.report_bug",
        json!({ "title": "The lamp stays on", "words": "I said off twice." }),
    )
    .await;

    route_to_admin_device(&setup, NotificationOwner::Household);

    // A member files the report from a second device.
    setup
        .admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut member = TestClient::connect(&setup.server).await;
    member.hello(None).await;
    member
        .sign_in_personal(&setup.sink, "member@example.org")
        .await;
    member
        .send(&Typed {
            assistant: setup.assistant.id.clone(),
            text: "The lamp is broken".to_string(),
        })
        .await;

    let (delivered, _) = setup.admin.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.title, "Bug report from a member");
    assert_eq!(delivered.notification.body, "The lamp stays on");
}
