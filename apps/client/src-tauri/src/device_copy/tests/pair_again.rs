//! A removed device is paired again with the same home, without a sign out or a
//! reset. What waits stays for the same person. For another one the app clears
//! itself at a restart, and only the new sign-in stays.

use heem_core::ports::lists::Lists;
use heem_protocol::device_copy::DeviceListSaved;
use heem_protocol::feedback::{DeviceFeedbackOutcome, FeedbackOutcome};
use heem_protocol::ids::ListId;
use heem_protocol::people::Role;
use heem_server::RunningServer;
use heem_server::feedback::AttachmentContent;

use super::*;
use crate::app_log_lines;

const FIRST: &str = "admin@example.org";
const OTHER: &str = "robin@example.org";
/// A log line of the first person's time on the device.
const FIRST_LINE: &str = "heard while the first person was signed in";

fn report(key: &str, words: &str) -> serde_json::Value {
    json!({
        "device_report_key": key, "kind": "bug_report", "words": words,
        "device_form": "desktop",
    })
}

/// The first person's device, removed by home, with a report and a list that
/// were written while it was cut off. Home is back and has rejected it.
struct Removed {
    server: RunningServer,
    _data: tempfile::TempDir,
    sink: SmtpSink,
    device: Device,
    list_id: ListId,
    /// No other test writes its lines while these look at theirs.
    _ring: tokio::sync::MutexGuard<'static, ()>,
}

async fn removed_device() -> Removed {
    let (server, data, sink, mut one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let key = server.server_key_fingerprint.clone();
    server
        .state
        .identity
        .invite_person(OTHER, Role::Member)
        .unwrap();
    assert!(server.state.identity.revoke_device(&one.id).unwrap());
    server.shutdown().await;

    let ring = app_log_lines::RING_OF_ONE_TEST.lock().await;
    app_log_lines::keep(FIRST_LINE);
    let filed: DeviceFeedbackOutcome = one
        .ui
        .ask("device_copy.feedback_file", report("first", "Mine."))
        .await;
    assert_eq!(filed.outcome, FeedbackOutcome::Waiting);
    let created: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_create",
            json!({ "list_name": "Groceries", "list_kind": "checklist", "private": false }),
        )
        .await;
    let list_id = created.list_id;
    let _: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_add",
            json!({ "list_id": list_id, "item_text": "milk" }),
        )
        .await;

    let server = restarted(data.path(), https_port, http_port).await;
    one.ui
        .connect(&format!("127.0.0.1:{https_port}"), Some(&key))
        .await;
    // Whose the device was is not told any more, but it is still known.
    assert_eq!(one.store.signed_in_person().unwrap(), None);
    assert!(!one.store.signed_in_household().unwrap());
    assert_eq!(
        one.store.last_person_id().unwrap(),
        Some(one.person.0.clone())
    );
    Removed {
        server,
        _data: data,
        sink,
        device: one,
        list_id,
        _ring: ring,
    }
}

fn register() -> serde_json::Value {
    json!({
        "kind": "personal", "form": "desktop", "name": "Again",
        "capabilities": { "screen": true, "text_input": true },
    })
}

/// File a report and wait until nothing waits any more. The outbox goes first
/// and the reports oldest first, so whatever waited reached home before it.
async fn file_and_settle(ui: &mut Ui, store: &DeviceStore) {
    let _: DeviceFeedbackOutcome = ui
        .ask("device_copy.feedback_file", report("second", "Newer."))
        .await;
    for _ in 0..100 {
        if store.waiting_feedback_reports().unwrap().is_empty()
            && OutboxStore::waiting(store).await.unwrap().is_empty()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("something still waits");
}

/// What home holds: the title and the log lines of each report, and whether it
/// has the line of the list.
async fn at_home(
    server: &RunningServer,
    id: &DeviceId,
    person: &PersonId,
    list_id: &ListId,
) -> (Vec<(String, Vec<String>)>, bool) {
    let admin = server.state.identity.actor(id, Some(person)).unwrap();
    let feedback = &server.state.feedback;
    let mut reports: Vec<_> = feedback
        .reports(&admin)
        .unwrap()
        .into_iter()
        .map(|summary| {
            let report = feedback.report(&summary.report_key, &admin);
            let lines = report
                .unwrap()
                .unwrap()
                .attachments
                .into_iter()
                .filter_map(|attachment| match attachment.content {
                    AttachmentContent::LogLine(line) => Some(line),
                    _ => None,
                })
                .collect();
            (summary.title, lines)
        })
        .collect();
    reports.sort();
    let items = server.state.lists.items(&admin, list_id).await;
    (reports, !items.unwrap_or_default().is_empty())
}

#[tokio::test(flavor = "multi_thread")]
async fn another_person_starts_with_a_cleared_device() {
    let Removed {
        server,
        _data,
        sink,
        device,
        list_id,
        _ring,
    } = removed_device().await;
    let Device {
        mut ui,
        store,
        copy,
        id,
        person,
        _dir: dir,
    } = device;
    let robin = server
        .state
        .identity
        .person_by_email(OTHER)
        .unwrap()
        .unwrap()
        .id;
    ui.sign_in_as(OTHER, &sink).await;
    ui.send("signin.register", register()).await;
    // No grant comes: the new sign-in waits in the database for the restart.
    let database = dir.path().join("device.sqlite");
    let mut waits = false;
    for _ in 0..100 {
        let last = DeviceStore::open(&database).unwrap().last_person_id();
        waits = last.unwrap() == Some(robin.0.clone());
        if waits {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(waits, "the new sign-in was not kept");
    assert!(store.waiting_feedback_reports().is_err());
    assert_eq!(copy.person_now(), None);

    // The app restarts. A new process has a new ring of log lines: here it is
    // only filled with others.
    drop((ui, store, copy));
    let folder = crate::reset::ready_folder(dir.path());
    assert!(folder.is_ok(), "the device was not cleared");
    for _ in 0..200 {
        app_log_lines::keep("after the restart");
    }
    let (core, store, _copy) = app_core(dir.path());
    let device_id = store.signed_in_generation().unwrap().unwrap().device;
    assert_ne!(device_id, id);
    assert_eq!(store.signed_in_person().unwrap(), Some(robin.clone()));
    // The address the pairing went over is among those that are tried.
    let key = server.server_key_fingerprint.to_ascii_lowercase();
    let reached = format!("127.0.0.1:{}", server.https_addr.port());
    let addresses = store.server_addresses(&key).unwrap();
    assert!(addresses.iter().any(|kept| kept.address == reached));
    assert!(store.waiting_feedback_reports().unwrap().is_empty());
    assert!(OutboxStore::waiting(&*store).await.unwrap().is_empty());
    assert!(ReadPositionStore::all(&*store).await.unwrap().is_empty());

    // It signs in by itself, with the address, the pin and the credential kept.
    let mut ui = Ui::over(Arc::new(core));
    let (welcome, _) = ui.expect::<Welcome>().await;
    assert_eq!(welcome.device, Some(device_id));
    assert_eq!(welcome.person, Some(robin));
    file_and_settle(&mut ui, &store).await;
    let lists: DeviceLists = ui.ask("device_copy.lists_read", json!({})).await;
    assert!(lists.lists.iter().all(|list| list.list_id != list_id));

    let (reports, has_list_line) = at_home(&server, &id, &person, &list_id).await;
    assert_eq!(reports.len(), 1, "{reports:?}");
    let (title, lines) = &reports[0];
    assert_eq!(title, "Newer.");
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|line| !line.contains(FIRST_LINE)));
    assert!(!has_list_line);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_person_keeps_what_waits() {
    let Removed {
        server,
        _data,
        sink,
        mut device,
        list_id,
        _ring,
    } = removed_device().await;
    device.ui.sign_in_as(FIRST, &sink).await;
    let _: Granted = device.ui.ask("signin.register", register()).await;
    file_and_settle(&mut device.ui, &device.store).await;

    let (reports, has_list_line) = at_home(&server, &device.id, &device.person, &list_id).await;
    let titles: Vec<_> = reports.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(titles, ["Mine.", "Newer."]);
    assert!(reports[0].1.iter().any(|line| line.contains(FIRST_LINE)));
    assert!(has_list_line);
    server.shutdown().await;
}
