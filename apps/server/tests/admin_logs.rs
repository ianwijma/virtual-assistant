//! The admin logs against the real server: an admin reads the request
//! timelines, the summoning decisions, the setting changes and the admin
//! access log, undoes a setting change, and a member is refused every message.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::admin::{
    GetPerson, PersonFound, ReadSettings, SettingOwner, SettingValue, SettingsValues,
    SettingsWritten, WriteSettings,
};
use heem_protocol::admin_logs::{
    AdminAccessKind, AdminAccessListed, ListAdminAccess, ListRequestTimelines, ListSettingChanges,
    ListSummoningDecisions, LogFilter, RequestTimelinesListed, SettingChangeUndone,
    SettingChangesListed, SummoningDecisionsListed, UndoSettingChange,
};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_server::summoning::{SummoningLog, SummoningLogEntry, SummoningReason, SummoningState};
use heem_server::voice::VoiceTimelines;
use heem_voice::stream::{RequestTimeline, TimelineStep};
use serde_json::json;

const MEMBER_EMAIL: &str = "member@example.org";

/// Send a request and expect `permission.denied` as its answer.
async fn expect_denied<Q: heem_protocol::Message>(client: &mut TestClient, request: &Q) {
    let id = client.send(request).await;
    let (denied, envelope) = client.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id), "{} is refused", Q::TYPE);
    assert!(!denied.reason.is_empty());
}

async fn write_language(admin: &mut TestClient, language: &str) {
    let written: SettingsWritten = admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![SettingValue {
                setting_key: "speech_language".to_string(),
                value: json!(language),
            }],
        })
        .await;
    assert!(written.denied.is_empty());
}

async fn read_language(admin: &mut TestClient) -> serde_json::Value {
    let read: SettingsValues = admin
        .ask(&ReadSettings {
            owner: SettingOwner::Household,
            setting_keys: Some(vec!["speech_language".to_string()]),
        })
        .await;
    read.values[0].value.clone()
}

/// The ids of the entries each log returns for one filter: timelines,
/// summoning decisions, setting changes and admin access entries.
async fn counts(admin: &mut TestClient, filter: &LogFilter) -> [usize; 4] {
    let timelines: RequestTimelinesListed = admin
        .ask(&ListRequestTimelines {
            before: None,
            request_timeline_id: None,
            filter: filter.clone(),
        })
        .await;
    let decisions: SummoningDecisionsListed = admin
        .ask(&ListSummoningDecisions {
            before: None,
            filter: filter.clone(),
        })
        .await;
    let changes: SettingChangesListed = admin
        .ask(&ListSettingChanges {
            before: None,
            filter: filter.clone(),
            setting_scope: None,
            setting_key: None,
        })
        .await;
    let access: AdminAccessListed = admin
        .ask(&ListAdminAccess {
            before: None,
            filter: filter.clone(),
        })
        .await;
    [
        timelines.timelines.len(),
        decisions.decisions.len(),
        changes.changes.len(),
        access.entries.len(),
    ]
}

#[tokio::test]
async fn an_admin_reads_every_log_and_a_member_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let admin_person = granted.person.clone().unwrap();
    let admin_device = granted.device.clone();
    let member_id = admin.invite_person(MEMBER_EMAIL, Role::Member).await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    member.sign_in_personal(&sink, MEMBER_EMAIL).await;
    let state = &server.state;
    let now = state.clock.now().0;

    // Seed a timeline and a summoning decision from the admin's device.
    let mut timeline = RequestTimeline::new();
    timeline.push(TimelineStep::SpeechStarted, 100);
    timeline.push(TimelineStep::Finished, 350);
    let timeline_id = VoiceTimelines::new(state.database.clone(), state.clock.clone())
        .with_origin(admin_device.clone(), Some(admin_person.clone()))
        .record(&timeline)
        .unwrap();
    state
        .database
        .with(|connection| {
            connection.execute(
                "INSERT INTO request_timeline_screens \
                 (request_timeline_id, screen_number, rounds_needed, shown_at_ms) \
                 VALUES (?1, 2, 1, 240), (?1, 1, 3, 200)",
                [timeline_id],
            )
        })
        .unwrap();
    state.summoning_log.record(SummoningLogEntry {
        at: state.clock.now(),
        device: admin_device.clone(),
        assistant: None,
        person: Some(admin_person.clone()),
        from_state: SummoningState::Idle,
        to_state: SummoningState::Listening,
        reason: SummoningReason::WakeWordHeard { score: 0.9 },
        score: None,
    });

    // The admin changes a setting twice, so the second change can be undone,
    // and opens the member's page.
    write_language(&mut admin, "de").await;
    write_language(&mut admin, "nl").await;
    let found: PersonFound = admin
        .ask(&GetPerson {
            person: member_id.clone(),
        })
        .await;
    assert_eq!(found.person.person, member_id);

    // A filter that matches: each log returns its entry.
    let matching = LogFilter {
        since: Some(Timestamp(now - 60_000)),
        until: Some(Timestamp(now + 60_000)),
        person: Some(admin_person.clone()),
        device: Some(admin_device.clone()),
    };
    let timelines: RequestTimelinesListed = admin
        .ask(&ListRequestTimelines {
            before: None,
            request_timeline_id: None,
            filter: matching.clone(),
        })
        .await;
    assert_eq!(timelines.timelines.len(), 1);
    let entry = &timelines.timelines[0];
    assert_eq!(entry.device.as_ref(), Some(&admin_device));
    assert_eq!(entry.person.as_ref(), Some(&admin_person));
    let steps: Vec<(&str, u64)> = entry
        .steps
        .iter()
        .map(|step| (step.step_kind.as_str(), step.at_ms))
        .collect();
    assert_eq!(steps, [("speech_started", 0), ("finished", 250)]);
    let screens: Vec<(u32, u32, u64)> = entry
        .screens
        .iter()
        .map(|screen| {
            (
                screen.screen_number,
                screen.rounds_needed,
                screen.shown_at_ms,
            )
        })
        .collect();
    assert_eq!(screens, [(1, 3, 200), (2, 1, 240)]);

    let decisions: SummoningDecisionsListed = admin
        .ask(&ListSummoningDecisions {
            before: None,
            filter: matching.clone(),
        })
        .await;
    assert_eq!(decisions.decisions.len(), 1);
    assert_eq!(decisions.decisions[0].reason_code, "wake_word_heard");
    assert!(!decisions.decisions[0].reason_text.is_empty());

    let changes: SettingChangesListed = admin
        .ask(&ListSettingChanges {
            before: None,
            filter: matching.clone(),
            setting_scope: None,
            setting_key: Some("speech_language".to_owned()),
        })
        .await;
    let languages: Vec<_> = changes
        .changes
        .iter()
        .filter(|change| change.setting_key == "speech_language")
        .collect();
    assert_eq!(languages.len(), 2);
    // Newest first.
    assert_eq!(languages[0].new_value, json!("nl"));
    assert_eq!(languages[0].old_value, Some(json!("de")));
    assert!(languages[0].undoable);
    assert!(!languages[0].undone);
    let nl_change_id = languages[0].setting_change_id;

    // The server applies the setting key filter: a key nobody changed gives
    // nothing back.
    let none: SettingChangesListed = admin
        .ask(&ListSettingChanges {
            before: None,
            filter: matching.clone(),
            setting_scope: None,
            setting_key: Some("morning_time".to_owned()),
        })
        .await;
    assert!(none.changes.is_empty());
    assert!(
        changes
            .changes
            .iter()
            .all(|change| change.setting_key == "speech_language"),
        "the server returns only the key asked for"
    );

    // The member writes a setting of their own, a change they could undo,
    // and still may not undo it through the logs.
    // Twice, so the second has an old value to go back to.
    for minute in [420, 480] {
        let written: SettingsWritten = member
            .ask(&WriteSettings {
                owner: SettingOwner::Person {
                    person: member_id.clone(),
                },
                values: vec![SettingValue {
                    setting_key: "morning_time".to_owned(),
                    value: json!(minute),
                }],
            })
            .await;
        assert!(written.denied.is_empty());
    }
    let own: SettingChangesListed = admin
        .ask(&ListSettingChanges {
            filter: LogFilter {
                person: Some(member_id.clone()),
                ..LogFilter::default()
            },
            setting_scope: Some("person".to_owned()),
            setting_key: Some("morning_time".to_owned()),
            before: None,
        })
        .await;
    // The kind narrows together with the person: none of these is a device's,
    // and a kind the server does not know has no changes.
    for setting_scope in ["household", "device", "assistant"] {
        let other_kind: SettingChangesListed = admin
            .ask(&ListSettingChanges {
                filter: LogFilter {
                    person: Some(member_id.clone()),
                    ..LogFilter::default()
                },
                setting_scope: Some(setting_scope.to_owned()),
                setting_key: Some("morning_time".to_owned()),
                before: None,
            })
            .await;
        assert!(other_kind.changes.is_empty(), "{setting_scope}");
    }
    assert_eq!(own.changes.len(), 2);
    // Newest first.
    let member_change_id = own.changes[0].setting_change_id;
    assert!(own.changes[0].undoable);
    expect_denied(
        &mut member,
        &UndoSettingChange {
            setting_change_id: member_change_id,
        },
    )
    .await;

    let access: AdminAccessListed = admin
        .ask(&ListAdminAccess {
            filter: LogFilter {
                person: Some(member_id.clone()),
                ..matching.clone()
            },
            before: None,
        })
        .await;
    let opened: Vec<_> = access
        .entries
        .iter()
        .filter(|entry| entry.request_type == "people.get")
        .collect();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].accessed_person, member_id);
    assert_eq!(opened[0].admin_person, admin_person);
    assert_eq!(opened[0].admin_device, admin_device);
    assert_eq!(opened[0].access_kind, AdminAccessKind::Read);

    // Filters that match nothing: a time window in the past, another person,
    // another device.
    let nobody = PersonId("nobody@example.org".to_string());
    let elsewhere = DeviceId("elsewhere".to_string());
    let past = LogFilter {
        until: Some(Timestamp(1_000)),
        ..LogFilter::default()
    };
    assert_eq!(counts(&mut admin, &past).await, [0, 0, 0, 0]);
    let other_person = LogFilter {
        person: Some(nobody),
        ..LogFilter::default()
    };
    assert_eq!(counts(&mut admin, &other_person).await, [0, 0, 0, 0]);
    let other_device = LogFilter {
        device: Some(elsewhere),
        ..LogFilter::default()
    };
    assert_eq!(counts(&mut admin, &other_device).await, [0, 0, 0, 0]);
    // The same filters with nothing set return what is there.
    let all = counts(&mut admin, &LogFilter::default()).await;
    assert!(all.iter().all(|count| *count >= 1), "{all:?}");

    // Undo the second change: the setting gets its old value back and the
    // original entry shows as undone.
    let undone: SettingChangeUndone = admin
        .ask(&UndoSettingChange {
            setting_change_id: nl_change_id,
        })
        .await;
    assert_eq!(undone.setting_change_id, nl_change_id);
    assert_ne!(undone.undo_setting_change_id, nl_change_id);
    assert_eq!(read_language(&mut admin).await, json!("de"));
    let changes: SettingChangesListed = admin
        .ask(&ListSettingChanges {
            before: None,
            filter: LogFilter::default(),
            setting_scope: None,
            setting_key: None,
        })
        .await;
    let original = changes
        .changes
        .iter()
        .find(|change| change.setting_change_id == nl_change_id)
        .unwrap();
    assert!(original.undone);
    let undo_entry = changes
        .changes
        .iter()
        .find(|change| change.setting_change_id == undone.undo_setting_change_id)
        .unwrap();
    assert_eq!(undo_entry.undoes_setting_change_id, Some(nl_change_id));

    // A member may read none of it.
    expect_denied(
        &mut member,
        &ListRequestTimelines {
            before: None,
            request_timeline_id: None,
            filter: LogFilter::default(),
        },
    )
    .await;
    expect_denied(
        &mut member,
        &ListSummoningDecisions {
            before: None,
            filter: LogFilter::default(),
        },
    )
    .await;
    expect_denied(
        &mut member,
        &ListSettingChanges {
            before: None,
            filter: LogFilter::default(),
            setting_scope: None,
            setting_key: None,
        },
    )
    .await;
    expect_denied(
        &mut member,
        &UndoSettingChange {
            setting_change_id: nl_change_id,
        },
    )
    .await;
    expect_denied(
        &mut member,
        &ListAdminAccess {
            before: None,
            filter: LogFilter::default(),
        },
    )
    .await;

    server.shutdown().await;
}
