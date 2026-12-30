//! Home removed the device and nobody has paired it since: it behaves as not
//! signed in, and what it holds is there again for the same person.

use heem_core::ports::storage::{LastPageStore, SignInStore};
use heem_protocol::device_copy::DeviceListSaved;
use heem_protocol::feedback::{DeviceFeedbackOutcome, FeedbackOutcome};

use super::*;

async fn ask<M: Message>(copy: &DeviceCopy, kind: &str, body: serde_json::Value) -> M {
    let message = Envelope {
        kind: kind.to_owned(),
        id: MessageId(1),
        re: None,
        body,
    };
    let reply = copy.answer(&message).await.expect("an answer");
    assert_eq!(reply.kind, M::TYPE, "{kind}");
    serde_json::from_value(reply.body).unwrap()
}

fn welcome(device: Option<&str>) -> String {
    text_of(&Welcome {
        version: heem_protocol::session::PROTOCOL_VERSION,
        server_version: "1".into(),
        household_name: "Home".into(),
        device: device.map(|id| DeviceId(id.into())),
        person: device.map(|_| PersonId("sam".into())),
        role: None,
    })
}

fn new_list(name: &str) -> serde_json::Value {
    json!({ "list_name": name, "list_kind": "checklist", "private": false })
}

fn report(key: &str) -> serde_json::Value {
    json!({
        "device_report_key": key, "kind": "bug_report", "words": "Mine.",
        "device_form": "desktop",
    })
}

/// How much of Sam's the pages get: the lists, what waits, and whether the
/// device names a person.
async fn told(copy: &DeviceCopy) -> (usize, usize, bool) {
    let lists: DeviceLists = ask(copy, "device_copy.lists_read", json!({})).await;
    let sync: DeviceSyncState = ask(copy, "device_copy.sync_state_read", json!({})).await;
    let identity: DeviceIdentity = ask(copy, "device_copy.identity_read", json!({})).await;
    (
        lists.lists.len(),
        sync.waiting_changes.len(),
        identity.person_id.is_some(),
    )
}

/// Such as a device that home removed before the mark was there.
#[tokio::test]
async fn a_sign_in_without_a_person_counts_only_once_home_names_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
    let copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
    assert!(!store.home_removed_device().unwrap());
    // An ordinary first pairing: the sign-in is kept together with its person.
    copy.on_server_text(&welcome(Some("d1")));
    assert!(!store.home_removed_device().unwrap());
    sign_in(&store, "credential");
    assert!(!store.home_removed_device().unwrap());
    assert_eq!(
        store.signed_in_person().unwrap(),
        Some(PersonId("sam".into()))
    );

    store
        .lock()
        .unwrap()
        .execute("DELETE FROM signed_in_person", [])
        .unwrap();
    assert_eq!(store.kept_now().unwrap(), None);
    copy.on_server_text(&welcome(None));
    assert!(store.home_removed_device().unwrap());
    copy.on_server_text(&welcome(Some("d1")));
    assert!(store.kept_now().unwrap().is_some());
}

/// In a browser without room. What the store does then is tested there.
#[tokio::test]
async fn a_removal_that_could_not_be_noted_hides_the_copy_all_the_same() {
    let (copy, _store, _dir) = full_copy();
    let names_sam = async || {
        let identity: DeviceIdentity = ask(&copy, "device_copy.identity_read", json!({})).await;
        identity.person_id.is_some()
    };
    copy.on_server_text(&welcome(Some("d1")));
    assert!(names_sam().await);
    copy.on_server_text(&welcome(None));
    assert!(!names_sam().await);
    copy.on_server_text(&welcome(Some("d1")));
    assert!(names_sam().await);
}

/// Without home, a browser knows from its copy as whom it is set up.
#[tokio::test]
async fn a_granted_device_knows_whose_it_is_after_a_restart_without_home() {
    for person in [Some("sam"), None] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device.sqlite");
        let store = Arc::new(DeviceStore::open(&path).unwrap());
        let copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
        copy.on_server_text(&text_of(&Granted {
            credential: heem_protocol::ids::Credential("credential".into()),
            device: DeviceId("d1".into()),
            person: person.map(|id| PersonId(id.into())),
            role: None,
        }));
        sign_in(&store, "credential");

        let store = Arc::new(DeviceStore::open(&path).unwrap());
        let copy = DeviceCopy::new(store, Arc::new(OfflineHost));
        let identity: DeviceIdentity = ask(&copy, "device_copy.identity_read", json!({})).await;
        assert_eq!(identity.device_id, Some(DeviceId("d1".into())));
        assert_eq!(identity.person_id, person.map(|id| PersonId(id.into())));
        assert_eq!(identity.household, person.is_none().then_some(true));
    }
}

/// The answers of a device that waits are the same on a new one and on one that
/// home removed.
#[tokio::test]
async fn a_device_that_is_not_signed_in_keeps_the_registration_that_waits() {
    use heem_protocol::device_copy::{DeviceCopyReadFailed, DeviceWaitingRegistration};

    let save = "device_copy.waiting_registration_save";
    let read = "device_copy.waiting_registration_read";
    let asked = json!({ "waiting_token": "t1", "device_name": "Kitchen" });
    let new_dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceStore::open(new_dir.path().join("device.sqlite")).unwrap());
    let new_copy = Arc::new(DeviceCopy::new(store, Arc::new(OfflineHost)));
    let (removed_copy, _store, _dir) = offline_copy();
    removed_copy.on_server_text(&welcome(None));
    for copy in [new_copy, removed_copy] {
        let none: DeviceWaitingRegistration = ask(&copy, read, json!({})).await;
        assert_eq!(none.registration, None);
        let saved: DeviceWaitingRegistration = ask(&copy, save, asked.clone()).await;
        let kept: DeviceWaitingRegistration = ask(&copy, read, json!({})).await;
        assert_eq!(saved, kept);
        assert_eq!(kept.registration.unwrap().waiting_token, "t1");
        let forget = "device_copy.waiting_registration_forget";
        let none: DeviceWaitingRegistration = ask(&copy, forget, json!({})).await;
        assert_eq!(none.registration, None);
    }

    let (full, _store, _dir) = full_copy();
    full.on_server_text(&welcome(None));
    let _not_saved: DeviceCopyReadFailed = ask(&full, save, asked).await;
}

#[tokio::test]
async fn a_card_about_the_voice_stays_closed() {
    use heem_protocol::device_copy::{DeviceClosedCards, DeviceCopyReadFailed};

    let (copy, _store, _dir) = offline_copy();
    let close = json!({ "card_name": "voice_enrolment" });
    let _closed: DeviceClosedCards = ask(&copy, "device_copy.card_close", close.clone()).await;
    let phrase = json!({ "wake_word_phrase": "Okay Juno" });
    let _closed: DeviceClosedCards = ask(&copy, "device_copy.wake_word_card_close", phrase).await;
    let read = "device_copy.closed_cards_read";
    let closed: DeviceClosedCards = ask(&copy, read, json!({})).await;
    assert_eq!(closed.card_names, ["voice_enrolment"]);
    assert_eq!(closed.wake_word_phrases, ["Okay Juno"]);

    let (full, _store, _dir) = full_copy();
    let _not_saved: DeviceCopyReadFailed = ask(&full, "device_copy.card_close", close).await;
}

#[tokio::test]
async fn whether_a_web_app_hears_the_wake_word_is_kept_until_home_removes_it() {
    use heem_protocol::device_copy::{DeviceCopyReadFailed, DeviceWebAppListening};

    let read = "device_copy.web_app_listening_read";
    let choose = "device_copy.web_app_listening_choose";
    let on = json!({ "while_page_in_view": true });
    let (copy, _store, _dir) = offline_copy();
    let at_first: DeviceWebAppListening = ask(&copy, read, json!({})).await;
    assert!(!at_first.while_page_in_view);
    let _chosen: DeviceWebAppListening = ask(&copy, choose, on.clone()).await;
    let kept: DeviceWebAppListening = ask(&copy, read, json!({})).await;
    assert!(kept.while_page_in_view);

    copy.on_server_text(&welcome(None));
    let _hidden: DeviceCopyReadFailed = ask(&copy, read, json!({})).await;

    let (full, _store, _dir) = full_copy();
    let _not_saved: DeviceCopyReadFailed = ask(&full, choose, on).await;
}

/// The step stays while the page is elsewhere, such as without home.
#[tokio::test]
async fn the_voice_step_is_left_until_the_page_says_that_it_is_done() {
    let (_copy, store, _dir) = offline_copy();
    let page = || async { LastPageStore::kept(&*store).await.unwrap().unwrap() };
    for (said, kept) in [
        ("setup_voice", "setup_voice"),
        ("main", "setup_voice"),
        ("setup_voice_done", "main"),
        ("lists", "lists"),
    ] {
        LastPageStore::keep(&*store, said.into()).await.unwrap();
        assert_eq!(page().await, kept, "{said}");
    }
}

#[tokio::test]
async fn a_removed_device_tells_and_saves_nothing_until_home_knows_it_again() {
    let (copy, store, dir) = offline_copy();
    let removals = Arc::new(AtomicUsize::new(0));
    copy.home_removed_notice().set({
        let removals = removals.clone();
        move |()| {
            removals.fetch_add(1, Ordering::SeqCst);
        }
    });
    // The phone's alarms end before the store says that it is removed.
    let ahead = Arc::new(AtomicUsize::new(0));
    copy.removal_ahead_notice().set({
        let (ahead, store) = (ahead.clone(), store.clone());
        move |()| {
            assert!(!store.home_removed_device().unwrap());
            ahead.fetch_add(1, Ordering::SeqCst);
        }
    });
    store
        .keep_signed_in_device(&DeviceId("d1".into()), 1)
        .unwrap();
    copy.on_server_text(&welcome(Some("d1")));
    LastPageStore::keep(&*store, "main".into()).await.unwrap();
    let made: DeviceListSaved = ask(&copy, "device_copy.list_create", new_list("Sam's")).await;
    assert!(made.saved);
    let filed: DeviceFeedbackOutcome =
        ask(&copy, "device_copy.feedback_file", report("first")).await;
    assert_eq!(filed.outcome, FeedbackOutcome::Waiting);
    let sams = (1, 2, true);
    assert_eq!(told(&copy).await, sams);

    copy.on_server_text(&welcome(None));
    copy.on_server_text(&welcome(None));
    assert_eq!(ahead.load(Ordering::SeqCst), 1);
    assert_eq!(removals.load(Ordering::SeqCst), 1);
    // The same in this run and after a restart without home.
    let store_later = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
    let copy_later = DeviceCopy::new(store_later.clone(), Arc::new(OfflineHost));
    for (copy, store) in [(&*copy, &store), (&copy_later, &store_later)] {
        assert_eq!(told(copy).await, (0, 0, false));
        assert_eq!(LastPageStore::kept(&**store).await.unwrap(), None);
        assert_eq!(store.kept_now().unwrap(), None);
        assert_eq!(store.signed_in_generation().unwrap(), None);

        let made: DeviceListSaved = ask(copy, "device_copy.list_create", new_list("No")).await;
        assert!(!made.saved);
        let saved: DeviceSettingsSaved = ask(
            copy,
            "device_copy.settings_save",
            json!({ "changes": [{
                "owner": { "type": "household" }, "setting_key": "accent", "value": "blue",
            }] }),
        )
        .await;
        assert!(matches!(
            saved.results[0].outcome,
            DeviceSettingSaveOutcome::Invalid { .. }
        ));
        let filed: DeviceFeedbackOutcome =
            ask(copy, "device_copy.feedback_file", report("second")).await;
        assert_eq!(filed.outcome, FeedbackOutcome::NotSent);
    }
    // The relay still has the credential to ask home with.
    assert!(SignInStore::kept(&*store).await.unwrap().is_some());

    copy.on_server_text(&welcome(Some("d1")));
    assert_eq!(told(&copy).await, sams);
    assert_eq!(
        LastPageStore::kept(&*store).await.unwrap().as_deref(),
        Some("main")
    );
    // An ordinary loss of home hides nothing.
    copy.on_session_event(&SessionEvent::Ended(SessionId(1)));
    assert_eq!(told(&copy).await, sams);
}
