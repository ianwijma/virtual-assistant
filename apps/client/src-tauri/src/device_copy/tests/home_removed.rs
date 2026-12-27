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
    assert_eq!(removals.load(Ordering::SeqCst), 1);
    // The same in this run and after a restart without home.
    let store_later = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
    let copy_later = DeviceCopy::new(store_later.clone(), Arc::new(|| None));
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
