//! A report written while home cannot be reached waits in the device store and
//! reaches home once.

use heem_protocol::feedback::{DeviceFeedbackOutcome, FeedbackOutcome};
use heem_server::feedback::{AttachmentContent, FeedbackFiler, FiledReport, ReportKind};

use super::*;
use crate::app_log_lines;

const MARKER: &str = "written before the restart";
const ONE_PIXEL_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// A person tells the assistant about a bug: the server asks the app they talk
/// to, and the report has the app's version, platform and log lines.
#[tokio::test(flavor = "multi_thread")]
async fn a_report_made_by_talking_has_the_lines_of_the_app() {
    let (server, _data, _sink, one) = one_device("desktop").await;
    let _ring = app_log_lines::RING_OF_ONE_TEST.lock().await;
    app_log_lines::keep("a line of the app itself");
    let admin = server
        .state
        .identity
        .actor(&one.id, Some(&one.person))
        .unwrap();
    let spoken = FiledReport {
        kind: ReportKind::BugReport,
        title: "Lamp".to_owned(),
        words: "The lamp blinks.".to_owned(),
    };
    let feedback = &server.state.feedback;
    let key = feedback.file(&admin, spoken).await.unwrap();
    let body = feedback.preview(&key.0, &admin).unwrap().body;
    for expected in [
        format!("App version: {}", heem_bridge::APP_VERSION),
        format!("Platform: {}", std::env::consts::OS),
        "Device: Desktop".to_owned(),
        "[app] a line of the app itself".to_owned(),
    ] {
        assert!(body.contains(&expected), "{expected} is not in:\n{body}");
    }
    server.shutdown().await;
}

/// Home refuses a report, files it by itself on the next connection, and gets
/// the same words once more: it holds one report.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_words_after_a_refusal_are_one_report_at_home() {
    let (server, data, _sink, mut one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let key = server.server_key_fingerprint.clone();
    // The server cannot keep a report while this is there.
    let database = rusqlite::Connection::open(data.path().join("heem.db")).unwrap();
    database
        .execute_batch(
            "CREATE TRIGGER no_reports BEFORE INSERT ON feedback_reports \
             BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();
    let send = json!({
        "device_report_key": "report-1", "kind": "bug_report",
        "words": "It stops.", "device_form": "desktop",
    });
    // Twice in one session: each Send goes out and gets its answer. The first
    // may come just before the sender starts, and then only waits.
    let mut refusals = 0;
    for _ in 0..50 {
        let filed: DeviceFeedbackOutcome =
            one.ui.ask("device_copy.feedback_file", send.clone()).await;
        refusals += usize::from(matches!(filed.outcome, FeedbackOutcome::Refused { .. }));
        if refusals == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(refusals, 2);
    assert_eq!(one.store.waiting_feedback_reports().unwrap().len(), 1);

    database.execute_batch("DROP TRIGGER no_reports").unwrap();
    drop(database);
    server.shutdown().await;
    let server = restarted(data.path(), https_port, http_port).await;
    let address = format!("127.0.0.1:{https_port}");
    one.ui.connect(&address, Some(&key)).await;
    for _ in 0..100 {
        if one.store.waiting_feedback_reports().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let admin = server
        .state
        .identity
        .actor(&one.id, Some(&one.person))
        .unwrap();
    assert_eq!(server.state.feedback.reports(&admin).unwrap().len(), 1);

    let filed: DeviceFeedbackOutcome = one.ui.ask("device_copy.feedback_file", send).await;
    assert_eq!(filed.outcome, FeedbackOutcome::Sent);
    assert!(one.store.waiting_feedback_reports().unwrap().is_empty());
    assert_eq!(server.state.feedback.reports(&admin).unwrap().len(), 1);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_written_while_cut_off_reaches_the_server_once() {
    let (server, data, _sink, one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();
    server.shutdown().await;

    let Device {
        mut ui,
        store,
        copy,
        id,
        person,
        _dir: dir,
    } = one;
    let _ring = app_log_lines::RING_OF_ONE_TEST.lock().await;
    app_log_lines::keep(MARKER);
    let filed: DeviceFeedbackOutcome = ui
        .ask(
            "device_copy.feedback_file",
            json!({
                "device_report_key": "report-1",
                "kind": "bug_report",
                "words": "It stops.",
                "device_form": "desktop",
                "pictures_base64": [ONE_PIXEL_PNG],
            }),
        )
        .await;
    assert_eq!(filed.outcome, FeedbackOutcome::Waiting);
    let waiting: DeviceSyncState = ui.ask("device_copy.sync_state_read", json!({})).await;
    assert_eq!(waiting.waiting_changes.len(), 1);
    assert_eq!(waiting.waiting_changes[0].event_kind, "feedback.bug_report");

    // The app restarts: the ring holds other lines now, the store the old ones.
    drop((ui, store, copy));
    for _ in 0..200 {
        app_log_lines::keep("after the restart");
    }
    let (core, store, _copy) =
        crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
    let mut ui = Ui::over(Arc::new(core));

    // Connected twice: the server holds one report.
    for _ in 0..2 {
        let server = restarted(data.path(), https_port, http_port).await;
        ui.connect(&address, Some(&key)).await;
        for _ in 0..100 {
            if store.waiting_feedback_reports().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(store.waiting_feedback_reports().unwrap().is_empty());
        let admin = server.state.identity.actor(&id, Some(&person)).unwrap();
        let reports = server.state.feedback.reports(&admin).unwrap();
        assert_eq!(reports.len(), 1);
        let report = server
            .state
            .feedback
            .report(&reports[0].report_key, &admin)
            .unwrap()
            .unwrap();
        assert!(report.attachments.iter().any(|attachment| matches!(
            &attachment.content,
            AttachmentContent::LogLine(line) if line.contains(MARKER)
        )));
        // The picture waited with it.
        assert_eq!(report.pictures.len(), 1);
        assert_eq!(
            (report.pictures[0].width, report.pictures[0].height),
            (1, 1)
        );
        server.shutdown().await;
    }
}
