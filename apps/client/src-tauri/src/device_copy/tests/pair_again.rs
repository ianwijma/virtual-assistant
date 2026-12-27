//! A removed device is paired again with the same home, without a sign out or a
//! reset: what waits stays for the same person, and goes for another one.

use heem_core::ports::lists::Lists;
use heem_protocol::device_copy::DeviceListSaved;
use heem_protocol::feedback::{DeviceFeedbackOutcome, FeedbackOutcome};
use heem_protocol::ids::ListId;
use heem_protocol::people::Role;

use super::*;

const FIRST: &str = "admin@example.org";
const OTHER: &str = "robin@example.org";

fn report(key: &str, words: &str) -> serde_json::Value {
    json!({
        "device_report_key": key, "kind": "bug_report", "words": words,
        "device_form": "desktop",
    })
}

/// What home and the device hold after the second pairing.
struct PairedAgain {
    /// The titles of the reports home holds.
    report_titles: Vec<String>,
    /// Whether home holds the line that was written while cut off.
    list_line_sent: bool,
    /// Whether the store was emptied.
    emptied: bool,
}

/// The first person writes a report and a list while cut off, the device is
/// removed, and the person with `email` pairs it again and files a report.
async fn pair_again_as(email: &str) -> PairedAgain {
    let (server, data, sink, one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();
    server
        .state
        .identity
        .invite_person(OTHER, Role::Member)
        .unwrap();
    assert!(server.state.identity.revoke_device(&one.id).unwrap());
    server.shutdown().await;

    let Device {
        mut ui,
        store,
        id,
        person,
        copy: _copy,
        _dir,
    } = one;
    let generation = store.reset_generation();
    let filed: DeviceFeedbackOutcome = ui
        .ask("device_copy.feedback_file", report("first", "Mine."))
        .await;
    assert_eq!(filed.outcome, FeedbackOutcome::Waiting);
    let created: DeviceListSaved = ui
        .ask(
            "device_copy.list_create",
            json!({ "list_name": "Groceries", "list_kind": "checklist", "private": false }),
        )
        .await;
    let list_id: ListId = created.list_id;
    let _: DeviceListSaved = ui
        .ask(
            "device_copy.list_item_add",
            json!({ "list_id": list_id, "item_text": "milk" }),
        )
        .await;

    let server = restarted(data.path(), https_port, http_port).await;
    ui.connect(&address, Some(&key)).await;
    // Home rejected the sign-in: whose the device was is not told.
    assert_eq!(store.signed_in_person().unwrap(), None);
    assert!(!store.signed_in_household().unwrap());
    ui.sign_in_as(email, &sink).await;
    let _: Granted = ui
        .ask(
            "signin.register",
            json!({
                "kind": "personal", "form": "desktop", "name": "Again",
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await;
    // The outbox goes first and the reports oldest first, so whatever waited
    // reached home before this one. It may be kept just before the sender starts.
    let _: DeviceFeedbackOutcome = ui
        .ask("device_copy.feedback_file", report("second", "Newer."))
        .await;
    let mut settled = false;
    for _ in 0..100 {
        settled = store.waiting_feedback_reports().unwrap().is_empty()
            && OutboxStore::waiting(&*store).await.unwrap().is_empty();
        if settled {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(settled, "something still waits");

    let admin = server.state.identity.actor(&id, Some(&person)).unwrap();
    let mut report_titles: Vec<_> = server
        .state
        .feedback
        .reports(&admin)
        .unwrap()
        .into_iter()
        .map(|report| report.title)
        .collect();
    report_titles.sort();
    let lines = server.state.lists.items(&admin, &list_id).await;
    let paired = PairedAgain {
        report_titles,
        list_line_sent: !lines.unwrap_or_default().is_empty(),
        emptied: store.reset_generation() != generation,
    };
    server.shutdown().await;
    paired
}

#[tokio::test(flavor = "multi_thread")]
async fn another_person_sends_nothing_of_the_first() {
    let paired = pair_again_as(OTHER).await;
    assert_eq!(paired.report_titles, ["Newer."]);
    assert!(!paired.list_line_sent);
    assert!(paired.emptied);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_person_keeps_what_waits() {
    let paired = pair_again_as(FIRST).await;
    assert_eq!(paired.report_titles, ["Mine.", "Newer."]);
    assert!(paired.list_line_sent);
    assert!(!paired.emptied);
}
