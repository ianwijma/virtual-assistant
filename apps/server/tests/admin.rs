//! The admin backend against the real server: an admin's client and a member's
//! client use the admin messages, and the photo route over HTTPS.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, https_request, start_server};
use heem_core::fakes::{FakeSpeechToText, FakeTextToSpeech, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::permission::{Actor, Role as CoreRole};
use heem_modules::feedback::{FeedbackFiler, FiledReport, ReportKind};
use heem_protocol::admin::{
    AdminLinkCreated, AssignAssistant, AssistantChanged, AssistantCreated, AssistantDraft,
    AssistantFound, AssistantOwner, AssistantRemoved, AssistantsListed, ChangeAssistant,
    CreateAdminLink, CreateAssistant, DeviceChoice, DeviceFound, DeviceInvitesListed,
    DevicesListed, GetAssistant, GetDevice, GetPerson, IssueSignInCode, ListAssistants,
    ListDeviceInvites, ListDevices, ListModules, ListProviders, ListRemovedPeople, ListReports,
    ListSecretNames, ModuleChoice, ModulesListed, PersonChanged, PersonFound, PreviewReport,
    ProviderState, ProviderTested, ProvidersListed, ReadSettings, RemoveAssistant, RemovePerson,
    RemoveSecret, RenameDevice, ReportPreviewed, ReportsListed, RestorePerson, SecretNames,
    SecretRemoved, SecretSaved, SetDeviceRoom, SetPersonName, SetSecret, SettingOwner,
    SettingValue, SettingsValues, SettingsWritten, SetupSpeech, SignInCodeIssued, SignInLink,
    TestProvider, TestTranscription, TestVoice, TranscriptionTested, VoiceTested, WakePhrase,
    WriteSettings,
};
use heem_protocol::audio::AudioFrame;
use heem_protocol::devices::{DeviceDone, RevokeDevice};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::lists::{HouseholdLists, HouseholdListsRead};
use heem_protocol::people::{HouseholdPeople, HouseholdPeopleRead, Role};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::rooms::{ListRooms, RoomsListed};
use heem_protocol::session::Capabilities;
use heem_protocol::setup::SetupSaved;
use heem_protocol::signin::{
    CodeSent, DeviceForm, DeviceKind, Granted, Refused, RefusedReason, Register, SignInAccepted,
    SignInCode, SignInEmail,
};
use heem_protocol::timers::HouseholdTimersRead;
use heem_server::RunningServer;
use serde_json::json;

const MEMBER_EMAIL: &str = "member@example.org";
const PHOTO: &[u8] = &[0x89, b'P', b'N', b'G', 0xff, 0x00, 0xfe, 1, 2, 3];

/// A server with an admin and a member signed in on their own clients.
struct World {
    server: RunningServer,
    sink: SmtpSink,
    admin: TestClient,
    admin_granted: Granted,
    member: TestClient,
    member_id: PersonId,
    member_granted: Granted,
    _folder: tempfile::TempDir,
}

async fn world() -> World {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let admin_granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let member_id = admin.invite_person(MEMBER_EMAIL, Role::Member).await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    let member_granted = member.sign_in_personal(&sink, MEMBER_EMAIL).await;
    World {
        server,
        sink,
        admin,
        admin_granted,
        member,
        member_id,
        member_granted,
        _folder: folder,
    }
}

/// Answer a ping, so that everything the server sent before has been received.
async fn settle(client: &mut TestClient) {
    let _: Pong = client.ask(&Ping {}).await;
}

fn draft(name: &str, owner: AssistantOwner) -> AssistantDraft {
    AssistantDraft {
        name: name.to_string(),
        language: "en".to_string(),
        serves_guests: false,
        owner,
        shared_with_household: false,
        personality: None,
        way_of_talking: None,
        provider_name: "ollama".to_string(),
        model_name: "llama3".to_string(),
        modules: ModuleChoice::Named {
            module_names: vec!["lists".to_string()],
        },
        wake_phrases: Vec::new(),
        voice_id: None,
        figure: None,
        devices: DeviceChoice::All,
        listen_after_wake_ms: None,
        strictness_percent: None,
        elevenlabs_voice: None,
    }
}

fn assigned_count(client: &TestClient) -> usize {
    client
        .seen()
        .iter()
        .filter(|kind| kind.as_str() == "assistants.assigned")
        .count()
}

/// Send a request and expect `permission.denied` as its answer.
async fn expect_denied<Q: heem_protocol::Message>(client: &mut TestClient, request: &Q) {
    let id = client.send(request).await;
    let (denied, envelope) = client.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id), "{} is refused", Q::TYPE);
    assert!(!denied.reason.is_empty());
}

async fn set_module_names(
    admin: &mut TestClient,
    assistant: &heem_protocol::ids::AssistantId,
    mut draft: AssistantDraft,
    module_names: &[&str],
) -> AssistantDraft {
    draft.modules = ModuleChoice::Named {
        module_names: module_names.iter().map(|name| name.to_string()).collect(),
    };
    let changed: AssistantChanged = admin
        .ask(&ChangeAssistant {
            assistant: assistant.clone(),
            draft: draft.clone(),
        })
        .await;
    assert_eq!(changed.assistant.modules, draft.modules);
    draft
}

#[tokio::test]
async fn an_admin_manages_assistants_and_their_modules() {
    let mut w = world().await;
    let admin_owner = AssistantOwner::Person {
        person: w.admin_granted.person.clone().unwrap(),
    };

    // Create two (the last one cannot be removed), read, change, list.
    let created: AssistantCreated = w
        .admin
        .ask(&CreateAssistant {
            draft: draft("Heem", admin_owner.clone()),
        })
        .await;
    let first = created.assistant.assistant.clone();
    let _: AssistantCreated = w
        .admin
        .ask(&CreateAssistant {
            draft: draft("Spare", admin_owner.clone()),
        })
        .await;
    let found: AssistantFound = w
        .admin
        .ask(&GetAssistant {
            assistant: first.clone(),
        })
        .await;
    assert_eq!(found.assistant.name, "Heem");

    // A wake phrase change is pushed again to the devices of the assistant.
    settle(&mut w.admin).await;
    let before = assigned_count(&w.admin);
    let mut changed_draft = draft("Heem", admin_owner.clone());
    changed_draft.wake_phrases = vec![WakePhrase {
        spellings: vec!["hey heem".to_string()],
    }];
    let changed: AssistantChanged = w
        .admin
        .ask(&ChangeAssistant {
            assistant: first.clone(),
            draft: changed_draft.clone(),
        })
        .await;
    assert_eq!(changed.assistant.wake_phrases.len(), 1);
    settle(&mut w.admin).await;
    assert!(
        assigned_count(&w.admin) > before,
        "assistants.assigned was resent"
    );

    // Modules: list the known ones, take one away and give it back.
    let modules: ModulesListed = w.admin.ask(&ListModules {}).await;
    assert!(modules.modules.iter().any(|m| m.module_name == "lists"));
    let without = set_module_names(&mut w.admin, &first, changed_draft.clone(), &[]).await;
    let _ = set_module_names(&mut w.admin, &first, without, &["lists"]).await;
    let found: AssistantFound = w
        .admin
        .ask(&GetAssistant {
            assistant: first.clone(),
        })
        .await;
    assert_eq!(
        found.assistant.modules,
        ModuleChoice::Named {
            module_names: vec!["lists".to_string()]
        }
    );

    // Assign it to the member, and to one device.
    let assigned: AssistantChanged = w
        .admin
        .ask(&AssignAssistant {
            assistant: first.clone(),
            owner: AssistantOwner::Person {
                person: w.member_id.clone(),
            },
            devices: DeviceChoice::Chosen {
                devices: vec![w.member_granted.device.clone()],
            },
        })
        .await;
    assert_eq!(
        assigned.assistant.owner,
        AssistantOwner::Person {
            person: w.member_id.clone()
        }
    );
    assert_eq!(
        assigned.assistant.devices,
        DeviceChoice::Chosen {
            devices: vec![w.member_granted.device.clone()]
        }
    );

    // Delete one.
    let _: AssistantRemoved = w
        .admin
        .ask(&RemoveAssistant {
            assistant: first.clone(),
        })
        .await;
    let listed: AssistantsListed = w.admin.ask(&ListAssistants {}).await;
    assert!(listed.assistants.iter().all(|a| a.assistant != first));
    w.server.shutdown().await;
}

#[tokio::test]
async fn an_admin_uses_providers_speech_vault_and_settings() {
    let mut w = world().await;

    // Providers: one put in for the conversations is seen by the admin too.
    w.server.state.conversations.providers().insert(
        "ollama",
        Arc::new(ScriptedAiProvider::new(vec![vec![
            AiEvent::Text("hi".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]])),
    );
    let listed: ProvidersListed = w.admin.ask(&ListProviders {}).await;
    let ollama = listed
        .providers
        .iter()
        .find(|p| p.provider_name == "ollama")
        .unwrap();
    assert_eq!(ollama.state, ProviderState::Ready);
    let tested: ProviderTested = w
        .admin
        .ask(&TestProvider {
            provider_name: "ollama".to_string(),
            model_name: "llama3".to_string(),
        })
        .await;
    assert!(tested.works, "{:?}", tested.detail);

    // Speech: save a setting, test the voice and the transcription with fakes.
    w.server
        .state
        .admin
        .set_speech_engines(heem_server::admin::SpeechEngines {
            text_to_speech: Some(Arc::new(FakeTextToSpeech::new())),
            speech_to_text: Some(Arc::new(FakeSpeechToText::new("hello there", 1))),
            ..Default::default()
        });
    let written: SettingsWritten = w
        .admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![SettingValue {
                setting_key: "speech_language".to_string(),
                value: json!("nl"),
            }],
        })
        .await;
    assert!(written.denied.is_empty());
    let voice: VoiceTested = w
        .admin
        .ask(&TestVoice {
            voice_id: "amy".to_string(),
            language: "nl".to_string(),
            sentence: Some("one two three".to_string()),
            elevenlabs_voice: None,
        })
        .await;
    assert_eq!(voice.frames.len(), 3);
    let heard: TranscriptionTested = w
        .admin
        .ask(&TestTranscription {
            language: "nl".to_string(),
            frames: vec![AudioFrame::silence(); 3],
        })
        .await;
    assert_eq!(heard.transcript, "hello there");

    // The set-up's speech step is stored as the household's values.
    let _: SetupSaved = w
        .admin
        .ask(&SetupSpeech {
            speech_to_text_provider: "local".to_string(),
            text_to_speech_provider: "local".to_string(),
            language: "en".to_string(),
            voice: "amy".to_string(),
        })
        .await;

    // Vault: set, replace, remove. No reply carries a value.
    let secret = "s3cret-value-1";
    let _: SecretSaved = w
        .admin
        .ask(&SetSecret {
            secret_name: "provider_key".to_string(),
            secret_value: secret.to_string(),
        })
        .await;
    let _: SecretSaved = w
        .admin
        .ask(&SetSecret {
            secret_name: "provider_key".to_string(),
            secret_value: "s3cret-value-2".to_string(),
        })
        .await;
    w.admin.send(&ListSecretNames {}).await;
    let (names, envelope) = w.admin.expect::<SecretNames>().await;
    assert!(names.secret_names.contains(&"provider_key".to_string()));
    let text = envelope.to_json().unwrap();
    assert!(!text.contains("s3cret-value"));
    let removed: SecretRemoved = w
        .admin
        .ask(&RemoveSecret {
            secret_name: "provider_key".to_string(),
        })
        .await;
    assert!(removed.was_stored);
    let names: SecretNames = w.admin.ask(&ListSecretNames {}).await;
    assert!(!names.secret_names.contains(&"provider_key".to_string()));

    // Settings: read and write in each scope.
    let owners = [
        (SettingOwner::Household, "speech_language", json!("de")),
        (
            SettingOwner::Person {
                person: w.member_id.clone(),
            },
            "notification_main_action",
            json!("open"),
        ),
        (
            SettingOwner::Device {
                device: w.admin_granted.device.clone(),
            },
            "wake_word_threshold",
            json!(0.5),
        ),
    ];
    for (owner, key, value) in owners {
        let written: SettingsWritten = w
            .admin
            .ask(&WriteSettings {
                owner: owner.clone(),
                values: vec![SettingValue {
                    setting_key: key.to_string(),
                    value: value.clone(),
                }],
            })
            .await;
        assert!(written.denied.is_empty(), "{key}");
        let read: SettingsValues = w
            .admin
            .ask(&ReadSettings {
                owner,
                setting_keys: Some(vec![key.to_string()]),
            })
            .await;
        assert_eq!(read.values.len(), 1);
        assert_eq!(read.values[0].value, value);
    }
    w.server.shutdown().await;
}

#[tokio::test]
async fn an_admin_manages_people_devices_codes_photos_and_the_quick_link() {
    let mut w = world().await;

    // Feedback: the member files a report; the admin lists and previews it.
    let member_actor = Actor {
        device: w.member_granted.device.clone(),
        person: Some(w.member_id.clone()),
        role: Some(CoreRole::Member),
    };
    w.server
        .state
        .feedback
        .file(
            &member_actor,
            FiledReport {
                kind: ReportKind::BugReport,
                title: "It breaks".to_string(),
                words: "Every time.".to_string(),
            },
        )
        .await
        .unwrap();
    let reports: ReportsListed = w.admin.ask(&ListReports {}).await;
    assert_eq!(reports.reports.len(), 1);
    let preview: ReportPreviewed = w
        .admin
        .ask(&PreviewReport {
            report_key: reports.reports[0].report_key.clone(),
        })
        .await;
    assert!(preview.title.contains("It breaks"));

    // Devices: list, open, rename, set the room; invites and rooms.
    let devices: DevicesListed = w.admin.ask(&ListDevices {}).await;
    assert_eq!(devices.devices.len(), 2);
    let admin_device = w.admin_granted.device.clone();
    let found: DeviceFound = w
        .admin
        .ask(&GetDevice {
            device: admin_device.clone(),
        })
        .await;
    assert_eq!(found.device.kind, DeviceKind::Personal);
    let _: DeviceDone = w
        .admin
        .ask(&RenameDevice {
            device: admin_device.clone(),
            name: "Office laptop".to_string(),
        })
        .await;
    let _: DeviceDone = w
        .admin
        .ask(&SetDeviceRoom {
            device: admin_device.clone(),
            room_name: Some("Office".to_string()),
        })
        .await;
    let found: DeviceFound = w
        .admin
        .ask(&GetDevice {
            device: admin_device,
        })
        .await;
    assert_eq!(found.device.name, "Office laptop");
    assert_eq!(found.device.room_name.as_deref(), Some("Office"));
    let rooms: RoomsListed = w.admin.ask(&ListRooms {}).await;
    assert!(rooms.rooms.iter().any(|r| r.room_name == "Office"));
    let _: DeviceInvitesListed = w.admin.ask(&ListDeviceInvites {}).await;

    // An admin-issued code signs a third client in, and no mail is sent.
    let mut third = TestClient::connect(&w.server).await;
    third.hello(None).await;
    // The server needs `signin.email` first on a connection, so a mail goes out
    // too. The admin issues after it: a new code replaces the pending one.
    let _: CodeSent = third
        .ask(&SignInEmail {
            email: MEMBER_EMAIL.to_string(),
        })
        .await;
    let issued: SignInCodeIssued = w
        .admin
        .ask(&IssueSignInCode {
            email: MEMBER_EMAIL.to_string(),
        })
        .await;
    let _: SignInAccepted = third
        .ask(&SignInCode {
            email: MEMBER_EMAIL.to_string(),
            code: issued.code,
        })
        .await;
    let granted: Granted = third.ask(&register()).await;
    assert_eq!(granted.person, Some(w.member_id.clone()));

    // The photo goes over HTTPS with the device's credential.
    let ca = w.server.ca_certificate_pem.clone();
    let path = format!("/people/{}/photo", w.member_id.0);
    let bearer = format!("Bearer {}", w.member_granted.credential.0);
    let put = https_request(
        &w.server,
        &ca,
        "PUT",
        &path,
        &[("Authorization", &bearer), ("Content-Type", "image/png")],
        PHOTO,
    )
    .await;
    assert_eq!(put.status, 204);
    let admin_bearer = format!("Bearer {}", w.admin_granted.credential.0);
    let got = https_request(
        &w.server,
        &ca,
        "GET",
        &path,
        &[("Authorization", &admin_bearer)],
        &[],
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body_bytes, PHOTO);
    let admin_path = format!(
        "/people/{}/photo",
        w.admin_granted.person.clone().unwrap().0
    );
    let refused = https_request(
        &w.server,
        &ca,
        "PUT",
        &admin_path,
        &[("Authorization", &bearer), ("Content-Type", "image/png")],
        PHOTO,
    )
    .await;
    assert_eq!(refused.status, 403);
    let person: PersonFound = w
        .admin
        .ask(&GetPerson {
            person: w.member_id.clone(),
        })
        .await;
    assert!(person.person.has_photo);

    // Removing the member closes their connections; restoring brings them back.
    let removed: PersonChanged = w
        .admin
        .ask(&RemovePerson {
            person: w.member_id.clone(),
        })
        .await;
    assert!(removed.person.removed);
    w.member.expect_closed().await;
    let restored: PersonChanged = w
        .admin
        .ask(&RestorePerson {
            person: w.member_id.clone(),
        })
        .await;
    assert!(!restored.person.removed);

    // The quick link opens the panel signed in, once.
    let link: AdminLinkCreated = w.admin.ask(&CreateAdminLink {}).await;
    let token = link.url.split("admin_link=").nth(1).unwrap().to_string();
    let mut browser = TestClient::connect(&w.server).await;
    browser.hello(None).await;
    let _: SignInAccepted = browser
        .ask(&SignInLink {
            link_token: token.clone(),
        })
        .await;
    let granted: Granted = browser.ask(&register()).await;
    assert_eq!(granted.person, w.admin_granted.person);
    let mut again = TestClient::connect(&w.server).await;
    again.hello(None).await;
    let _: Refused = again.ask(&SignInLink { link_token: token }).await;
    w.server.shutdown().await;
}

#[tokio::test]
async fn an_accepted_admin_link_registers_nothing_once_its_maker_is_signed_out() {
    let mut w = world().await;
    let link: AdminLinkCreated = w.member.ask(&CreateAdminLink {}).await;
    let token = link.url.split("admin_link=").nth(1).unwrap().to_string();
    let mut browser = TestClient::connect(&w.server).await;
    browser.hello(None).await;
    let _: SignInAccepted = browser.ask(&SignInLink { link_token: token }).await;
    // A place that is not there does not use the link up.
    let in_place = Register {
        existing_device: Some(DeviceId("unknown".to_string())),
        ..register()
    };
    let refused: Refused = browser.ask(&in_place).await;
    assert_eq!(refused.reason, RefusedReason::DeviceNotAvailable);
    let _: RoomsListed = browser.ask(&ListRooms {}).await;

    let _: DeviceDone = w
        .member
        .ask(&RevokeDevice {
            device: w.member_granted.device.clone(),
            keeps_device: true,
        })
        .await;
    let _: PermissionDenied = browser.ask(&ListRooms {}).await;
    let refused: Refused = browser.ask(&register()).await;
    assert_eq!(refused.reason, RefusedReason::Expired);
    w.server.shutdown().await;
}

fn register() -> Register {
    Register {
        kind: DeviceKind::Personal,
        form: DeviceForm::Desktop,
        name: "browser".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token: None,
        existing_device: None,
        confirms_online_device: false,
        browser_key: None,
    }
}

#[tokio::test]
async fn a_signed_in_member_device_reads_every_household_member() {
    let mut w = world().await;
    let admin_person = w.admin_granted.person.clone().unwrap();
    let _: PersonChanged = w
        .admin
        .ask(&SetPersonName {
            person: w.member_id.clone(),
            name: "Bo".to_string(),
        })
        .await;
    // The change is told without a question.
    let (told, envelope) = w.member.expect::<HouseholdPeople>().await;
    assert_eq!(envelope.re, None);
    assert_eq!(told.people[1].name.as_deref(), Some("Bo"));
    let written: SettingsWritten = w
        .admin
        .ask(&WriteSettings {
            owner: SettingOwner::Person {
                person: w.member_id.clone(),
            },
            values: vec![SettingValue {
                setting_key: "accent".to_string(),
                value: json!({ "accent_name": "tide" }),
            }],
        })
        .await;
    assert!(written.denied.is_empty());
    let ca = w.server.ca_certificate_pem.clone();
    let bearer = format!("Bearer {}", w.member_granted.credential.0);
    let put = https_request(
        &w.server,
        &ca,
        "PUT",
        &format!("/people/{}/photo", w.member_id.0),
        &[("Authorization", &bearer), ("Content-Type", "image/png")],
        PHOTO,
    )
    .await;
    assert_eq!(put.status, 204);

    let read: HouseholdPeople = w.member.ask(&HouseholdPeopleRead {}).await;
    assert_eq!(read.people.len(), 2);
    assert_eq!(read.people[0].person, admin_person);
    assert_eq!(read.people[0].name, None);
    assert_eq!(read.people[0].accent, None);
    assert!(!read.people[0].has_photo);
    assert_eq!(read.people[1].person, w.member_id);
    assert_eq!(read.people[1].name.as_deref(), Some("Bo"));
    assert_eq!(
        read.people[1].accent,
        Some(json!({ "accent_name": "tide" }))
    );
    assert!(read.people[1].has_photo);
    w.server.shutdown().await;
}

#[tokio::test]
async fn a_member_gets_only_their_own_things() {
    let mut w = world().await;
    let admin_person = w.admin_granted.person.clone().unwrap();
    // A private assistant of the admin, which the member must not see.
    let _: AssistantCreated = w
        .admin
        .ask(&CreateAssistant {
            draft: draft(
                "Private",
                AssistantOwner::Person {
                    person: admin_person.clone(),
                },
            ),
        })
        .await;

    // Lists are filtered, not refused.
    let assistants: AssistantsListed = w.member.ask(&ListAssistants {}).await;
    assert!(assistants.assistants.iter().all(|a| a.name != "Private"));
    let devices: DevicesListed = w.member.ask(&ListDevices {}).await;
    assert_eq!(devices.devices.len(), 1);
    assert_eq!(devices.devices[0].person.as_ref(), Some(&w.member_id));
    let _: ModulesListed = w.member.ask(&ListModules {}).await;
    let own: PersonFound = w
        .member
        .ask(&GetPerson {
            person: w.member_id.clone(),
        })
        .await;
    assert_eq!(own.person.person, w.member_id);

    // The rest is refused.
    expect_denied(&mut w.member, &ListProviders {}).await;
    expect_denied(&mut w.member, &ListSecretNames {}).await;
    expect_denied(
        &mut w.member,
        &SetSecret {
            secret_name: "a".to_string(),
            secret_value: "b".to_string(),
        },
    )
    .await;
    expect_denied(&mut w.member, &ListReports {}).await;
    expect_denied(&mut w.member, &ListDeviceInvites {}).await;
    expect_denied(&mut w.member, &ListRemovedPeople {}).await;
    expect_denied(
        &mut w.member,
        &ReadSettings {
            owner: SettingOwner::Household,
            setting_keys: None,
        },
    )
    .await;
    expect_denied(
        &mut w.member,
        &GetPerson {
            person: admin_person,
        },
    )
    .await;
    expect_denied(
        &mut w.member,
        &GetDevice {
            device: w.admin_granted.device.clone(),
        },
    )
    .await;
    expect_denied(
        &mut w.member,
        &TestVoice {
            voice_id: "amy".to_string(),
            language: "en".to_string(),
            sentence: None,
            elevenlabs_voice: None,
        },
    )
    .await;
    expect_denied(&mut w.member, &HouseholdListsRead {}).await;
    expect_denied(&mut w.member, &HouseholdTimersRead {}).await;
    w.server.shutdown().await;
}

#[tokio::test]
async fn an_admin_reads_the_lists_by_name() {
    let mut w = world().await;
    let all: HouseholdLists = w.admin.ask(&HouseholdListsRead {}).await;
    let shopping = all
        .lists
        .iter()
        .find(|list| list.list_name == "Shopping")
        .expect("the household Shopping list");
    assert_eq!(shopping.entry_count, 0);
    assert!(all.person_counts.is_empty());
    w.server.shutdown().await;
}

#[tokio::test]
async fn a_member_does_not_get_their_removed_devices() {
    let mut w = world().await;
    // A member's own assistant copies the household's, which must exist first.
    let mut household = draft("Household", AssistantOwner::Household);
    household.devices = DeviceChoice::Chosen { devices: vec![] };
    let _: AssistantCreated = w.admin.ask(&CreateAssistant { draft: household }).await;
    let mut old_phone = TestClient::connect(&w.server).await;
    old_phone.hello(None).await;
    let removed = old_phone
        .sign_in_personal(&w.sink, MEMBER_EMAIL)
        .await
        .device;
    let live = w.member_granted.device.clone();
    let mut mine = draft(
        "Mine",
        AssistantOwner::Person {
            person: w.member_id.clone(),
        },
    );
    mine.devices = DeviceChoice::Chosen {
        devices: vec![live.clone(), removed.clone()],
    };
    let created: AssistantCreated = w.member.ask(&CreateAssistant { draft: mine }).await;
    let assistant = created.assistant.assistant;
    let _: DeviceDone = w
        .admin
        .ask(&RevokeDevice {
            device: removed.clone(),
            keeps_device: false,
        })
        .await;

    let devices: DevicesListed = w.member.ask(&ListDevices {}).await;
    assert_eq!(devices.devices.len(), 1);
    assert_eq!(devices.devices[0].device, live);

    // A removed device is refused as an unknown one: read, change, settings.
    let unknown = DeviceId("unknown".to_string());
    for device in [removed.clone(), unknown] {
        expect_denied(
            &mut w.member,
            &GetDevice {
                device: device.clone(),
            },
        )
        .await;
    }
    expect_denied(
        &mut w.member,
        &RenameDevice {
            device: removed.clone(),
            name: "new name".to_string(),
        },
    )
    .await;
    expect_denied(
        &mut w.member,
        &SetDeviceRoom {
            device: removed.clone(),
            room_name: Some("Kitchen".to_string()),
        },
    )
    .await;
    expect_denied(
        &mut w.member,
        &ReadSettings {
            owner: SettingOwner::Device {
                device: removed.clone(),
            },
            setting_keys: None,
        },
    )
    .await;

    // The member's assistant answers leave the removed device out.
    let only_live = DeviceChoice::Chosen {
        devices: vec![live.clone()],
    };
    let listed: AssistantsListed = w.member.ask(&ListAssistants {}).await;
    let listed_mine = listed
        .assistants
        .iter()
        .find(|record| record.assistant == assistant)
        .unwrap();
    assert_eq!(listed_mine.devices, only_live);
    let found: AssistantFound = w
        .member
        .ask(&GetAssistant {
            assistant: assistant.clone(),
        })
        .await;
    assert_eq!(found.assistant.devices, only_live);

    // A member's save from that view keeps the removed device stored.
    let mut renamed = draft(
        "Mine again",
        AssistantOwner::Person {
            person: w.member_id.clone(),
        },
    );
    renamed.devices = only_live.clone();
    let changed: AssistantChanged = w
        .member
        .ask(&ChangeAssistant {
            assistant: assistant.clone(),
            draft: renamed,
        })
        .await;
    assert_eq!(changed.assistant.devices, only_live);
    let assign = |devices: Vec<DeviceId>| AssignAssistant {
        assistant: assistant.clone(),
        owner: AssistantOwner::Person {
            person: w.member_id.clone(),
        },
        devices: DeviceChoice::Chosen { devices },
    };
    let assigned: AssistantChanged = w.member.ask(&assign(vec![live.clone()])).await;
    assert_eq!(assigned.assistant.devices, only_live);
    // Assigning to a removed device is refused as to an unknown one.
    expect_denied(&mut w.member, &assign(vec![removed.clone()])).await;
    expect_denied(&mut w.member, &assign(vec![DeviceId("unknown".into())])).await;

    // An admin still gets the removed device.
    let found: AssistantFound = w.admin.ask(&GetAssistant { assistant }).await;
    let DeviceChoice::Chosen { devices } = found.assistant.devices else {
        panic!("the assistant has chosen devices");
    };
    assert_eq!(devices.len(), 2);
    let devices: DevicesListed = w.admin.ask(&ListDevices {}).await;
    assert_eq!(devices.devices.len(), 3);
    assert!(
        devices
            .devices
            .iter()
            .any(|device| device.device == removed && device.revoked)
    );
    let found: DeviceFound = w.admin.ask(&GetDevice { device: removed }).await;
    assert!(found.device.revoked);
    w.server.shutdown().await;
}

#[tokio::test]
async fn a_members_save_keeps_an_assistant_on_every_device() {
    let mut w = world().await;
    let owner = AssistantOwner::Person {
        person: w.member_id.clone(),
    };
    // The admin puts the member's assistant on every device.
    let created: AssistantCreated = w
        .admin
        .ask(&CreateAssistant {
            draft: draft("Everywhere", owner.clone()),
        })
        .await;
    let assistant = created.assistant.assistant;
    assert_eq!(created.assistant.devices, DeviceChoice::All);

    // The member saves with a chosen device: the assignment stays All.
    let mut saved = draft("Everywhere", owner.clone());
    saved.devices = DeviceChoice::Chosen {
        devices: vec![w.member_granted.device.clone()],
    };
    let changed: AssistantChanged = w
        .member
        .ask(&ChangeAssistant {
            assistant: assistant.clone(),
            draft: saved,
        })
        .await;
    assert_eq!(changed.assistant.devices, DeviceChoice::All);
    let assigned: AssistantChanged = w
        .member
        .ask(&AssignAssistant {
            assistant: assistant.clone(),
            owner,
            devices: DeviceChoice::Chosen {
                devices: vec![w.member_granted.device.clone()],
            },
        })
        .await;
    assert_eq!(assigned.assistant.devices, DeviceChoice::All);
    let found: AssistantFound = w.admin.ask(&GetAssistant { assistant }).await;
    assert_eq!(found.assistant.devices, DeviceChoice::All);
    w.server.shutdown().await;
}
