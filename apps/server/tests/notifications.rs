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
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::notifications::{
    Arrival, NotificationActed, NotificationAction, NotificationChanged, NotificationDelivered,
    NotificationKind, NotificationOwner, NotificationRemoved, NotificationsConfirmed,
    NotificationsReceived, Section,
};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::approvals::SqliteApprovalStore;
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

/// Route everything of an owner to the admin's device, whatever its form.
fn route_to_admin_device(setup: &Setup, owner: NotificationOwner) {
    let rules = vec![RoutingRule {
        rule_id: "to-admin".to_string(),
        owner,
        what: RuleWhat::Everything,
        when: RuleWhen::Always,
        targets: vec![RuleTarget::Device(setup.admin_granted.device.clone())],
        arrival: Arrival::Sound,
    }];
    put_rules(&setup.server, rules);
}

/// Save routing rules and load them into the running server.
fn put_rules(server: &RunningServer, rules: Vec<RoutingRule>) {
    let state = &server.state;
    SqliteSettingStore::new(state.database.clone())
        .put_value(
            &SettingOwner::Household,
            NOTIFICATION_ROUTING_RULES_SETTING,
            &serde_json::to_value(rules).unwrap(),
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
            about_email: None,
            conversation: None,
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
            acted_at: None,
        })
        .await;
    let (removed, _) = setup.admin.expect::<NotificationRemoved>().await;
    assert_eq!(removed.notification_id, notification_id);
}

/// Sign the admin in on a second device that says it is a phone.
async fn admin_phone(setup: &Setup) -> TestClient {
    admin_device(setup, DeviceForm::Phone).await
}

/// Sign the admin in on one more device that says it has this form.
async fn admin_device(setup: &Setup, form: DeviceForm) -> TestClient {
    let mut device = TestClient::connect(&setup.server).await;
    device.hello(None).await;
    device
        .sign_in_personal_as(&setup.sink, ADMIN, form, Capabilities::default())
        .await;
    device
}

/// Nothing is delivered to the client in a short while.
async fn assert_nothing_delivered(client: &mut TestClient) {
    let waited = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        client.expect::<NotificationDelivered>(),
    )
    .await;
    assert!(waited.is_err(), "a delivery reached the desktop");
}

#[tokio::test]
async fn a_personal_notification_without_a_rule_goes_to_the_phone_of_the_person() {
    let mut setup = setup(
        "notifications.send",
        json!({ "person": ADMIN, "title": "Bins out", "body": "Tonight" }),
    )
    .await;
    let mut phone = admin_phone(&setup).await;

    setup
        .admin
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "Remind me about the bins".to_string(),
        })
        .await;
    let (delivered, _) = phone.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.title, "Bins out");
    assert_nothing_delivered(&mut setup.admin).await;
}

#[tokio::test]
async fn a_personal_notification_without_a_rule_also_goes_to_the_open_web_app() {
    let mut setup = setup(
        "notifications.send",
        json!({ "person": ADMIN, "title": "Bins out", "body": "Tonight" }),
    )
    .await;
    let mut phone = admin_phone(&setup).await;
    let mut web_app = admin_device(&setup, DeviceForm::WebApp).await;

    setup
        .admin
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "Remind me about the bins".to_string(),
        })
        .await;
    for client in [&mut phone, &mut web_app] {
        let (delivered, _) = client.expect::<NotificationDelivered>().await;
        assert_eq!(delivered.notification.title, "Bins out");
    }
}

#[tokio::test]
async fn a_report_without_a_rule_goes_to_the_phone_and_the_desktop_of_an_admin() {
    let mut setup = setup(
        "feedback.report_bug",
        json!({ "title": "The lamp stays on", "words": "I said off twice." }),
    )
    .await;
    let mut phone = admin_phone(&setup).await;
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
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "The lamp is broken".to_string(),
        })
        .await;

    // Its preview opens on a desktop, so it does not stay on the phone alone.
    for admins_device in [&mut phone, &mut setup.admin] {
        let (delivered, _) = admins_device.expect::<NotificationDelivered>().await;
        assert_eq!(delivered.notification.title, "Bug report from a member");
    }
    assert_nothing_delivered(&mut member).await;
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
            about_email: None,
            conversation: None,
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
            acted_at: None,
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
            about_email: None,
            conversation: None,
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
    assert_nothing_owed(&server);
}

/// Every step is closed: the table of owed steps is empty (a claimed step
/// counts as owed here, unlike for `complete_owed_follow_ups`).
fn assert_nothing_owed(server: &RunningServer) {
    let owed = SqliteApprovalStore::new(server.state.database.clone())
        .list_owed_follow_ups()
        .unwrap();
    assert!(owed.is_empty(), "steps still owed: {owed:?}");
}

#[tokio::test]
async fn an_ignored_personal_approval_counts_as_no_once_its_conversation_stopped() {
    an_approval_runs_out_with_its_conversation(ApprovalKind::Personal, false).await;
}

#[tokio::test]
async fn an_ignored_household_approval_runs_out_once_its_conversation_stopped() {
    an_approval_runs_out_with_its_conversation(ApprovalKind::Household, false).await;
}

#[tokio::test]
async fn an_approval_answered_after_its_conversation_stopped_runs_nothing() {
    an_approval_runs_out_with_its_conversation(ApprovalKind::Household, true).await;
}

/// Ask, let the conversation stop, and either look for what ran out or have the
/// admin approve it when it is too late.
async fn an_approval_runs_out_with_its_conversation(kind: ApprovalKind, answered_late: bool) {
    let tool = water_plants_tool(kind);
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
    server
        .state
        .conversations
        .providers()
        .insert("scripted", water_plants_script());
    admin
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: assistant.id.clone(),
            text: "Water the plants".to_string(),
        })
        .await;
    let (delivered, _) = admin.expect::<NotificationDelivered>().await;
    // The asking turn is over (the device is idle again), so it writes nothing
    // more to the conversation while the test changes it.
    loop {
        let (state, _) = admin.expect::<VoiceState>().await;
        if state.state == DeviceState::Idle {
            break;
        }
    }

    // The conversation is still remembered: nothing changes.
    heem_server::bootstrap::settle_ignored_approvals_of_stopped_conversations(&server.state).await;
    assert_eq!(server.state.approvals.pending().unwrap().len(), 1);

    // Its last entry and the asking are long ago: the approval runs out.
    server
        .state
        .database
        .with(|connection| {
            connection.execute("UPDATE approvals SET asked_at = 0", [])?;
            connection.execute("UPDATE conversations SET last_active_at = 0", [])
        })
        .unwrap();
    if answered_late {
        admin
            .send(&NotificationActed {
                notification_id: delivered.notification.notification_id,
                action: NotificationAction::Approve,
                acted_at: None,
            })
            .await;
        // The answer to this comes after the approval was handled.
        let _: Pong = admin.ask(&Ping {}).await;
    } else {
        heem_server::bootstrap::settle_ignored_approvals_of_stopped_conversations(&server.state)
            .await;
    }
    assert!(server.state.approvals.pending().unwrap().is_empty());
    // No turn is owed: the assistant does not speak in a conversation that is over.
    let owed = SqliteApprovalStore::new(server.state.database.clone())
        .list_owed_follow_ups()
        .unwrap();
    assert!(owed.is_empty(), "steps still owed: {owed:?}");
    assert!(tool.calls().is_empty());
}

/// The tool of the approval tests, with the model script that calls it once.
fn water_plants_tool(approval: ApprovalKind) -> Arc<FakeTool> {
    Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.water_plants".to_string(),
            module: "test".to_string(),
            description: "Water the plants.".to_string(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: Some(approval),
            touches_admin_matters: false,
        },
        Ok(json!({ "watered": true })),
    ))
}

fn water_plants_script() -> Arc<ScriptedAiProvider> {
    let text = |words: &str| {
        vec![
            AiEvent::Text(words.to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]
    };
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
        text("I have asked."),
        text("Watered."),
    ]))
}

#[tokio::test]
async fn an_admin_approval_reaches_every_admin_and_the_first_answer_settles_it_for_both() {
    let tool = water_plants_tool(ApprovalKind::Admin);
    let folder = tempfile::tempdir().unwrap();
    let server = start_server_with_tools(folder.path(), vec![tool.clone()]).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let first_granted = admin.sign_in_personal(&sink, ADMIN).await;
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
        .insert("scripted", water_plants_script());

    // A second admin, a member, and a signed-in household device.
    admin.invite_person("admin2@example.org", Role::Admin).await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut second = TestClient::connect(&server).await;
    second.hello(None).await;
    let second_granted = second.sign_in_personal(&sink, "admin2@example.org").await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    member.sign_in_personal(&sink, "member@example.org").await;
    let mut kitchen = TestClient::connect(&server).await;
    kitchen.hello(None).await;
    let _: WaitingForApproval = kitchen
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: "Kitchen tablet".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let kitchen_granted = kitchen.expect::<Granted>().await.0;

    // The server does not know which device is a phone: route each admin's
    // notifications to their own device. The rules also name the kitchen
    // tablet, so it would be asked too if the server did not keep an admin
    // approval off household devices.
    let rules = [&first_granted, &second_granted]
        .into_iter()
        .enumerate()
        .map(|(index, granted)| RoutingRule {
            rule_id: format!("to-admin-{index}"),
            owner: NotificationOwner::Person {
                person: granted.person.clone().unwrap(),
            },
            what: RuleWhat::Everything,
            when: RuleWhen::Always,
            targets: vec![
                RuleTarget::Device(granted.device.clone()),
                RuleTarget::Device(kitchen_granted.device.clone()),
            ],
            arrival: Arrival::Sound,
        })
        .collect();
    put_rules(&server, rules);

    member
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: assistant.id.clone(),
            text: "Water the plants".to_string(),
        })
        .await;
    let (first, _) = admin.expect::<NotificationDelivered>().await;
    let (other, _) = second.expect::<NotificationDelivered>().await;
    assert_eq!(first.notification.kind, NotificationKind::Approval);
    assert_eq!(other.notification.kind, NotificationKind::Approval);
    // Each admin has an item of their own.
    assert_ne!(
        first.notification.notification_id,
        other.notification.notification_id
    );
    assert!(tool.calls().is_empty());

    admin
        .send(&NotificationActed {
            notification_id: first.notification.notification_id.clone(),
            action: NotificationAction::Approve,
            acted_at: None,
        })
        .await;
    let (changed, _) = second.expect::<NotificationChanged>().await;
    assert_eq!(
        changed.notification.notification_id,
        other.notification.notification_id
    );
    assert_eq!(changed.notification.section, Section::Settled);

    // The household device is never asked.
    let waited = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        kitchen.expect::<NotificationDelivered>(),
    )
    .await;
    assert!(waited.is_err(), "a household device got a delivery");
    assert!(!kitchen.has_seen::<NotificationDelivered>());
}

#[tokio::test]
async fn an_approved_step_is_closed_as_not_run_when_the_assistant_was_removed() {
    let tool = water_plants_tool(ApprovalKind::Personal);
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
    // A second assistant stays: the last one cannot be removed.
    server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Spare",
            "scripted",
            "test-model",
        ))
        .unwrap();
    server
        .state
        .conversations
        .providers()
        .insert("scripted", water_plants_script());
    admin
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: assistant.id.clone(),
            text: "Water the plants".to_string(),
        })
        .await;
    admin.expect::<NotificationDelivered>().await;

    assert!(server.state.assistants.remove(&assistant.id).unwrap());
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
    assert!(told, "the person was not told");
    assert!(tool.calls().is_empty());
    assert_nothing_owed(&server);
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
            about_email: None,
            conversation: None,
            assistant: setup.assistant.id.clone(),
            text: "The lamp is broken".to_string(),
        })
        .await;

    let (delivered, _) = setup.admin.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.title, "Bug report from a member");
    assert_eq!(delivered.notification.body, "The lamp stays on");
    // It leads to its report, which the table keeps.
    let report_key = delivered
        .notification
        .feedback_report_key
        .expect("the notification names its report");
    let kept: String = setup
        .server
        .state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT reports.report_key
                 FROM notification_feedback_reports AS links
                 JOIN feedback_reports AS reports ON reports.report_key = links.report_key
                 WHERE links.notification_id = ?1",
                [&delivered.notification.notification_id.0],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(kept, report_key);
}

#[tokio::test]
async fn a_delivery_lost_with_the_connection_arrives_once_after_a_restart() {
    let setup = setup("notifications.send", json!({})).await;
    let person = setup.admin_granted.person.clone().unwrap();
    route_to_admin_device(
        &setup,
        NotificationOwner::Person {
            person: person.clone(),
        },
    );
    let Setup {
        server,
        mut admin,
        admin_granted,
        _folder: folder,
        ..
    } = setup;

    // Sent, then the connection drops before the device confirms it.
    let id = server
        .state
        .notifications
        .post_to_person(person, "Bins out", "Tonight");
    let (delivered, _) = admin.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.notification_id, id);
    drop(admin);
    server.shutdown().await;

    // After a restart the device connects again: it gets it once, and confirms.
    let server = start_server(folder.path()).await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(Some(&admin_granted.credential)).await;
    // The same delivery, so the device does not alert twice.
    let (again, _) = admin.expect::<NotificationDelivered>().await;
    assert_eq!(again.notification.notification_id, id);
    assert_eq!(again.delivery_id, delivered.delivery_id);
    assert_nothing_delivered(&mut admin).await;
    admin
        .send(&NotificationsReceived {
            delivery_ids: vec![again.delivery_id.clone()],
        })
        .await;
    // Once the receipt is saved the server says so: only then does the device
    // forget the delivery it showed.
    let (confirmed, _) = admin.expect::<NotificationsConfirmed>().await;
    assert_eq!(confirmed.delivery_ids, vec![again.delivery_id.clone()]);
    drop(admin);

    // Confirmed: the next connection gets nothing.
    let mut admin = TestClient::connect(&server).await;
    admin.hello(Some(&admin_granted.credential)).await;
    assert_nothing_delivered(&mut admin).await;
    // The confirmation was lost: the device sends its receipt again when it
    // connects, and the server answers it, though it no longer has the delivery.
    admin
        .send(&NotificationsReceived {
            delivery_ids: vec![again.delivery_id.clone()],
        })
        .await;
    let (confirmed, _) = admin.expect::<NotificationsConfirmed>().await;
    assert_eq!(confirmed.delivery_ids, vec![again.delivery_id]);
    server.shutdown().await;
}

#[tokio::test]
async fn a_removal_lost_with_the_connection_arrives_after_a_restart() {
    let setup = setup("notifications.send", json!({})).await;
    let person = setup.admin_granted.person.clone().unwrap();
    route_to_admin_device(
        &setup,
        NotificationOwner::Person {
            person: person.clone(),
        },
    );
    let Setup {
        server,
        mut admin,
        admin_granted,
        _folder: folder,
        ..
    } = setup;

    // The device has the notification and confirmed it.
    let id = server
        .state
        .notifications
        .post_to_person(person, "Bins out", "Tonight");
    let (delivered, _) = admin.expect::<NotificationDelivered>().await;
    admin
        .send(&NotificationsReceived {
            delivery_ids: vec![delivered.delivery_id],
        })
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    // It is removed, then the connection drops before the device confirms.
    server.state.notifications.remove_notification(&id).unwrap();
    let (removed, _) = admin.expect::<NotificationRemoved>().await;
    assert_eq!(removed.notification_id, id);
    drop(admin);
    server.shutdown().await;

    // After a restart the device connects again: the same removal comes, and
    // it removes the notification.
    let server = start_server(folder.path()).await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(Some(&admin_granted.credential)).await;
    let (again, _) = admin.expect::<NotificationRemoved>().await;
    assert_eq!(again.notification_id, id);
    assert_eq!(again.delivery_id, removed.delivery_id);
    admin
        .send(&NotificationsReceived {
            delivery_ids: vec![again.delivery_id],
        })
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    drop(admin);

    // Confirmed: the next connection gets no removal.
    let mut admin = TestClient::connect(&server).await;
    admin.hello(Some(&admin_granted.credential)).await;
    let waited = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        admin.expect::<NotificationRemoved>(),
    )
    .await;
    assert!(waited.is_err(), "the confirmed removal came again");
    server.shutdown().await;
}
