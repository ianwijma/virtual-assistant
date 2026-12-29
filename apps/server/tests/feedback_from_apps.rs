//! A device files a bug report in the real server: the admins are told, and the
//! preview shows the app's facts and the log lines of the app and of the server.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::admin::{
    FindReportOfNotification, ListReports, PreviewReport, ReportOfNotification, ReportPreviewed,
    ReportsListed,
};
use heem_protocol::feedback::{FeedbackFiled, FeedbackKind, FileFeedback};
use heem_protocol::notifications::NotificationDelivered;
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceForm;
use heem_server::assistants::NewAssistant;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const FIRST_ADMIN: &str = "admin@example.org";
const SECOND_ADMIN: &str = "second-admin@example.org";
const MEMBER: &str = "member@example.org";

#[tokio::test]
async fn an_admin_who_files_from_an_open_web_app_is_told_there() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut panel = TestClient::connect(&server).await;
    panel.hello(None).await;
    panel.set_mail_account(&sink).await;
    panel.sign_in_personal(&sink, FIRST_ADMIN).await;
    // A web app signs in only once the first set-up is finished.
    server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let mut web_app = TestClient::connect(&server).await;
    web_app.hello(None).await;
    web_app
        .sign_in_personal_as(
            &sink,
            FIRST_ADMIN,
            DeviceForm::WebApp,
            Capabilities::default(),
        )
        .await;

    let filed: FeedbackFiled = web_app
        .ask(&FileFeedback {
            device_report_key: "from-the-web-app".to_string(),
            kind: FeedbackKind::BugReport,
            words: "The list does not scroll".to_string(),
            app_version: "1.2.3".to_string(),
            platform: "browser".to_string(),
            device_type: "Web app".to_string(),
            app_log_lines: Vec::new(),
            pictures_base64: Vec::new(),
        })
        .await;
    assert!(!filed.report_key.is_empty());
    let (delivered, _) = web_app.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.body, "The list does not scroll");
}

#[tokio::test]
async fn a_bug_report_from_a_device_reaches_every_admin_with_both_sets_of_log_lines() {
    let _ = tracing_subscriber::registry()
        .with(heem_server::feedback::server_log_layer())
        // The same filter as the server's main: without it the socket library's
        // trace lines push the marker out of the kept lines.
        .with(
            Targets::new()
                .with_default(LevelFilter::INFO)
                .with_target("async_imap", LevelFilter::OFF),
        )
        .try_init();

    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut first_admin = TestClient::connect(&server).await;
    first_admin.hello(None).await;
    first_admin.set_mail_account(&sink).await;
    // Without a routing rule a household notification goes to the phone of each admin.
    first_admin
        .sign_in_personal_as(
            &sink,
            FIRST_ADMIN,
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    first_admin.invite_person(SECOND_ADMIN, Role::Admin).await;
    first_admin.invite_person(MEMBER, Role::Member).await;

    let mut second_admin = TestClient::connect(&server).await;
    second_admin.hello(None).await;
    second_admin
        .sign_in_personal_as(
            &sink,
            SECOND_ADMIN,
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;

    let mut filing_device = TestClient::connect(&server).await;
    filing_device.hello(None).await;
    filing_device.sign_in_personal(&sink, MEMBER).await;

    // Logged just before filing, so it stays among the server's last lines.
    tracing::info!("feedback test marker");
    let report = FileFeedback {
        device_report_key: "0b9c6a52-1f0e-4d2a-9a57-3c1d2e4f5a6b".to_string(),
        kind: FeedbackKind::BugReport,
        words: "The lights page stays empty.\nIt happens every morning.".to_string(),
        app_version: "1.2.3".to_string(),
        platform: "linux".to_string(),
        device_type: "Desktop".to_string(),
        app_log_lines: vec!["app line one".to_string(), "app line two".to_string()],
        pictures_base64: Vec::new(),
    };
    let filed: FeedbackFiled = filing_device.ask(&report).await;
    assert!(!filed.report_key.is_empty());
    assert_eq!(filed.device_report_key, report.device_report_key);

    // The notification of this report, as each admin got it.
    let mut first_report_ids = Vec::new();
    for admin in [&mut first_admin, &mut second_admin] {
        let (delivered, _) = admin.expect::<NotificationDelivered>().await;
        first_report_ids.push(delivered.notification.notification_id.clone());
        assert!(
            delivered
                .notification
                .title
                .contains("The lights page stays empty.")
                || delivered
                    .notification
                    .body
                    .contains("The lights page stays empty.")
        );
    }

    // A phone that was touched on the notification knows its id only. The server
    // says which report it is, and only to an admin.
    let find = FindReportOfNotification {
        notification_id: first_report_ids[0].clone(),
    };
    let found: ReportOfNotification = first_admin.ask(&find).await;
    assert_eq!(found.report_key.as_ref(), Some(&filed.report_key));
    let _: PermissionDenied = filing_device.ask(&find).await;

    let listed: ReportsListed = second_admin.ask(&ListReports {}).await;
    assert_eq!(listed.reports.len(), 1);
    assert_eq!(listed.reports[0].report_key, filed.report_key);
    let preview: ReportPreviewed = second_admin
        .ask(&PreviewReport {
            report_key: filed.report_key.clone(),
        })
        .await;
    for expected in [
        "1.2.3",
        "linux",
        "Desktop",
        "[app] app line one",
        "[app] app line two",
    ] {
        assert!(
            preview.body.contains(expected),
            "the preview lacks {expected:?}:\n{}",
            preview.body
        );
    }
    let marker_line = preview
        .body
        .lines()
        .find(|line| line.contains("[server] ") && line.contains("feedback test marker"));
    assert!(
        marker_line.is_some(),
        "the preview has no server marker line:\n{}",
        preview.body
    );

    // A resend is the same report; the same key from another device is not.
    let again: FeedbackFiled = filing_device.ask(&report).await;
    assert_eq!(again.report_key, filed.report_key);
    second_admin
        .send(&FileFeedback {
            words: "The same key, another device.".to_string(),
            ..report
        })
        .await;
    // Up to the second report's notification, each admin gets no other one for
    // the first: the resend told nobody. The same one may be delivered again.
    let mut other = None;
    for (admin, first_id) in [&mut first_admin, &mut second_admin]
        .into_iter()
        .zip(&first_report_ids)
    {
        loop {
            let envelope = admin.next_envelope().await.expect("still connected");
            if let Some(answer) = envelope.decode::<FeedbackFiled>() {
                other = Some(answer.unwrap());
            }
            if let Some(delivered) = envelope.decode::<NotificationDelivered>() {
                let notification = delivered.unwrap().notification;
                if notification.body == "The same key, another device." {
                    break;
                }
                assert_eq!(&notification.notification_id, first_id);
            }
        }
    }
    let other = match other {
        Some(answer) => answer,
        None => second_admin.expect::<FeedbackFiled>().await.0,
    };
    assert_ne!(other.report_key, filed.report_key);
    let listed: ReportsListed = first_admin.ask(&ListReports {}).await;
    assert_eq!(listed.reports.len(), 2);
    server.shutdown().await;
}
