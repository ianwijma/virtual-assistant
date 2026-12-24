//! A report written while home cannot be reached waits in the device store and
//! reaches home once.

use heem_protocol::feedback::{DeviceFeedbackOutcome, FeedbackOutcome};
use heem_server::feedback::AttachmentContent;

use super::*;
use crate::app_log_lines;

const MARKER: &str = "written before the restart";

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
    app_log_lines::keep(MARKER);
    let filed: DeviceFeedbackOutcome = ui
        .ask(
            "device_copy.feedback_file",
            json!({
                "device_report_key": "report-1",
                "kind": "bug_report",
                "words": "It stops.",
                "device_form": "desktop",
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
        server.shutdown().await;
    }
}
