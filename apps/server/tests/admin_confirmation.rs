//! An admin confirms at a household tablet with an emailed code, and the tablet
//! may then remove itself. The ends of the confirmation and of the block are
//! unit tests in `connection/admin_confirmation.rs`.

mod common;

use std::time::Duration;

use common::client::{TestClient, code_sent_to};
use common::{SmtpSink, start_server};
use heem_core::settings::SETTING_CHANGED;
use heem_protocol::admin_confirmation::{
    AdminConfirmationAccepted, AdminConfirmationCheckCode, AdminConfirmationCodeRequested,
    AdminConfirmationNeeded, AdminConfirmationRefused, AdminConfirmationRefusedReason,
    AdminConfirmationRequestCode,
};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, RevokeDevice};
use heem_protocol::ids::{ChangeId, DeviceId, LogId};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{
    CodeSent, DeviceForm, DeviceKind, Granted, Refused, RefusedReason, Register, SignInAccepted,
    SignInCode, SignInEmail, WaitingForApproval,
};
use heem_protocol::sync::{Change, Push, PushResult};
use heem_server::RunningServer;
use serde_json::json;

const ADMIN: &str = "admin@example.org";
const SECOND_ADMIN: &str = "second@example.org";
const MEMBER: &str = "member@example.org";

/// A new server with its first admin signed in. Gives the admin's connection.
async fn first_admin(server: &RunningServer, sink: &SmtpSink) -> TestClient {
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(sink).await;
    admin.sign_in_personal(sink, ADMIN).await;
    admin
}

/// A household tablet the admin approved, on the connection it joined with.
async fn tablet(server: &RunningServer, admin: &mut TestClient) -> (TestClient, Granted) {
    household_device(server, admin, DeviceForm::Tablet).await
}

async fn household_device(
    server: &RunningServer,
    admin: &mut TestClient,
    form: DeviceForm,
) -> (TestClient, Granted) {
    let mut tablet = TestClient::connect(server).await;
    tablet.hello(None).await;
    let _: WaitingForApproval = tablet
        .ask(&Register {
            kind: DeviceKind::Household,
            form,
            name: "Tablet".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: heem_protocol::devices::WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let (granted, _) = tablet.expect::<Granted>().await;
    (tablet, granted)
}

fn mails_to(sink: &SmtpSink, email: &str) -> usize {
    let to = format!("To: <{email}>");
    sink.messages()
        .iter()
        .filter(|mail| mail.contains(&to))
        .count()
}

/// Wait for the mail that follows an answer.
async fn mail_after(sink: &SmtpSink, email: &str, before: usize) {
    for _ in 0..100 {
        if mails_to(sink, email) > before {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no mail came for {email}");
}

/// Wait for the confirmation mail that follows an answer, and give its code.
async fn confirmation_code_after(sink: &SmtpSink, email: &str, before: usize) -> String {
    mail_after(sink, email, before).await;
    let to = format!("To: <{email}>");
    let mails = sink.messages();
    let mail = mails.iter().rev().find(|mail| mail.contains(&to)).unwrap();
    let (_, after) = mail
        .split_once("Subject: Your Heem confirmation code: ")
        .expect("the subject has the code");
    let code: String = after.chars().take(6).collect();
    assert!(mail.contains(&format!(
        "\r\n\r\nA Heem tablet at home asks an admin to confirm. The code is {code}.\r\n\r\n\
         It is valid for 10 minutes. If you did not ask for this, do nothing.\r\n"
    )));
    code
}

/// Ask for a sign-in code on a new connection, and give both.
async fn pending_sign_in(
    server: &RunningServer,
    sink: &SmtpSink,
    email: &str,
) -> (TestClient, String) {
    let mut laptop = TestClient::connect(server).await;
    laptop.hello(None).await;
    let before = mails_to(sink, email);
    let _: CodeSent = laptop
        .ask(&SignInEmail {
            email: email.to_string(),
        })
        .await;
    mail_after(sink, email, before).await;
    (laptop, code_sent_to(sink, email))
}

async fn request_code(client: &mut TestClient) {
    let _: AdminConfirmationCodeRequested = client.ask(&AdminConfirmationRequestCode {}).await;
}

/// Ask for a code and give the one that reaches the first admin.
async fn mailed_code(client: &mut TestClient, sink: &SmtpSink) -> String {
    let before = mails_to(sink, ADMIN);
    request_code(client).await;
    confirmation_code_after(sink, ADMIN, before).await
}

fn check(code: &str) -> AdminConfirmationCheckCode {
    AdminConfirmationCheckCode {
        code: code.to_string(),
    }
}

async fn refusal(client: &mut TestClient, code: &str) -> AdminConfirmationRefusedReason {
    let refused: AdminConfirmationRefused = client.ask(&check(code)).await;
    refused.reason
}

/// Get a code for the admin and give it back to the server.
async fn confirm(client: &mut TestClient, sink: &SmtpSink) {
    let code = mailed_code(client, sink).await;
    let accepted: AdminConfirmationAccepted = client.ask(&check(&code)).await;
    assert_eq!(accepted.valid_for_seconds, 300);
}

/// Ask to remove a device and be refused.
async fn revoke_denied(client: &mut TestClient, device: &DeviceId) {
    let _: PermissionDenied = client
        .ask(&RevokeDevice {
            device: device.clone(),
        })
        .await;
}

/// Ask for this tablet's own removal and be told that an admin has to confirm.
async fn confirmation_needed(client: &mut TestClient, device: &DeviceId) {
    let _: AdminConfirmationNeeded = client
        .ask(&RevokeDevice {
            device: device.clone(),
        })
        .await;
}

#[tokio::test]
async fn a_confirmed_tablet_removes_itself() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut tablet, granted) = tablet(&server, &mut admin).await;

    confirm(&mut tablet, &sink).await;
    let _: DeviceDone = tablet
        .ask(&RevokeDevice {
            device: granted.device.clone(),
        })
        .await;
    tablet.expect_closed().await;

    let mut back = TestClient::connect(&server).await;
    let welcome = back.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, None);

    server.shutdown().await;
}

#[tokio::test]
async fn a_confirmation_counts_for_its_connection_and_its_device_only() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut first, granted) = tablet(&server, &mut admin).await;
    let (_second, other) = tablet(&server, &mut admin).await;

    // Without a code.
    confirmation_needed(&mut first, &granted.device).await;
    // A household desktop cannot ask for one: it is denied.
    let (mut desktop, own) = household_device(&server, &mut admin, DeviceForm::Desktop).await;
    revoke_denied(&mut desktop, &own.device).await;
    // A personal device may not ask an admin to confirm.
    let _: PermissionDenied = admin.ask(&AdminConfirmationRequestCode {}).await;
    let _: PermissionDenied = admin.ask(&check("123456")).await;

    confirm(&mut first, &sink).await;
    // Another device.
    revoke_denied(&mut first, &other.device).await;
    // Another connection of the same tablet.
    let mut again = TestClient::connect(&server).await;
    again.hello(Some(&granted.credential)).await;
    confirmation_needed(&mut again, &granted.device).await;

    server.shutdown().await;
}

/// Push this tablet's own accent, and give the server's answer.
async fn push_accent(client: &mut TestClient, device: &DeviceId, change: &str) -> PushResult {
    client
        .ask(&Push {
            changes: vec![Change {
                change: ChangeId(change.to_string()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                kind: SETTING_CHANGED.to_string(),
                data: json!({
                    "owner": { "device": device.0 },
                    "setting_key": "accent",
                    "value": { "accent_name": "tide" },
                }),
            }],
        })
        .await
}

fn assert_accent_refused(result: &PushResult) {
    assert!(result.accepted.is_empty());
    assert_eq!(
        result.refused[0].reason.as_deref(),
        Some("you may not change this setting")
    );
}

#[tokio::test]
async fn a_confirmed_tablet_saves_its_own_accent() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut tablet, granted) = tablet(&server, &mut admin).await;

    assert_accent_refused(&push_accent(&mut tablet, &granted.device, "a1").await);

    confirm(&mut tablet, &sink).await;
    let saved = push_accent(&mut tablet, &granted.device, "a2").await;
    assert_eq!(saved.accepted.len(), 1, "{:?}", saved.refused);

    // Another connection of the same tablet.
    let mut again = TestClient::connect(&server).await;
    again.hello(Some(&granted.credential)).await;
    assert_accent_refused(&push_accent(&mut again, &granted.device, "a3").await);

    server.shutdown().await;
}

#[tokio::test]
async fn a_household_device_without_a_known_form_is_asked_for_a_code() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut unknown, own) = household_device(&server, &mut admin, DeviceForm::Desktop).await;
    server
        .state
        .database
        .with(|c| {
            c.execute(
                "DELETE FROM device_forms WHERE device_id = ?1",
                [&own.device.0],
            )
        })
        .unwrap();

    // A denial would make the app clear itself without a code.
    confirmation_needed(&mut unknown, &own.device).await;

    server.shutdown().await;
}

#[tokio::test]
async fn five_wrong_tries_block_the_tablet() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut tablet, granted) = tablet(&server, &mut admin).await;

    let code = mailed_code(&mut tablet, &sink).await;
    for _ in 0..4 {
        assert_eq!(
            refusal(&mut tablet, "xxxxxx").await,
            AdminConfirmationRefusedReason::Wrong
        );
    }
    assert_eq!(
        refusal(&mut tablet, "xxxxxx").await,
        AdminConfirmationRefusedReason::TooManyTries
    );
    assert_eq!(
        refusal(&mut tablet, &code).await,
        AdminConfirmationRefusedReason::TooManyTries
    );

    // A new connection and a new request do not start the count again.
    let mut again = TestClient::connect(&server).await;
    again.hello(Some(&granted.credential)).await;
    let refused: AdminConfirmationRefused = again.ask(&AdminConfirmationRequestCode {}).await;
    assert_eq!(refused.reason, AdminConfirmationRefusedReason::TooManyTries);
    assert_eq!(
        refusal(&mut again, &code).await,
        AdminConfirmationRefusedReason::TooManyTries
    );

    server.shutdown().await;
}

#[tokio::test]
async fn every_admin_gets_the_same_code_once_a_minute() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    admin.invite_person(SECOND_ADMIN, Role::Admin).await;
    admin.invite_person(MEMBER, Role::Member).await;
    let (mut tablet, _) = tablet(&server, &mut admin).await;
    let mails_before = sink.messages().len();
    let to_second = mails_to(&sink, SECOND_ADMIN);

    let code = mailed_code(&mut tablet, &sink).await;
    let second_code = confirmation_code_after(&sink, SECOND_ADMIN, to_second).await;
    assert_eq!(code, second_code);
    request_code(&mut tablet).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    // None for the member, and none for the second request.
    assert_eq!(sink.messages().len(), mails_before + 2);
    let _: AdminConfirmationAccepted = tablet.ask(&check(&code)).await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_code_is_dead_once_one_of_its_admins_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let second = admin.invite_person(SECOND_ADMIN, Role::Admin).await;
    let (mut tablet, _) = tablet(&server, &mut admin).await;

    let code = mailed_code(&mut tablet, &sink).await;
    server.state.identity.remove_person(&second).unwrap();
    assert_eq!(
        refusal(&mut tablet, &code).await,
        AdminConfirmationRefusedReason::Wrong
    );
    // A dead code does not hold off the next mail, also within the minute.
    let code = mailed_code(&mut tablet, &sink).await;
    let _: AdminConfirmationAccepted = tablet.ask(&check(&code)).await;

    server.shutdown().await;
}

#[tokio::test]
async fn one_refused_address_does_not_stop_the_other_mail() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start_refusing(Some(SECOND_ADMIN)).await;
    let mut admin = first_admin(&server, &sink).await;
    admin.invite_person(SECOND_ADMIN, Role::Admin).await;
    let (mut tablet, _) = tablet(&server, &mut admin).await;

    let code = mailed_code(&mut tablet, &sink).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(mails_to(&sink, SECOND_ADMIN), 0);
    // One mail went out, so the code is kept.
    let _: AdminConfirmationAccepted = tablet.ask(&check(&code)).await;

    server.shutdown().await;
}

#[tokio::test]
async fn sign_in_codes_and_tablet_codes_stay_apart() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut laptop, sign_in_code) = pending_sign_in(&server, &sink, ADMIN).await;

    // Both codes are random: take another tablet while they happen to be equal.
    let (mut tablet, tablet_code) = loop {
        let (mut tablet, _) = tablet(&server, &mut admin).await;
        let code = mailed_code(&mut tablet, &sink).await;
        if code != sign_in_code {
            break (tablet, code);
        }
    };

    // Five wrong tries at the tablet, the first with the sign-in code.
    for _ in 0..4 {
        assert_eq!(
            refusal(&mut tablet, &sign_in_code).await,
            AdminConfirmationRefusedReason::Wrong
        );
    }
    assert_eq!(
        refusal(&mut tablet, "xxxxxx").await,
        AdminConfirmationRefusedReason::TooManyTries
    );

    laptop
        .send(&SignInCode {
            email: ADMIN.to_string(),
            code: tablet_code,
        })
        .await;
    let (refused, _) = laptop.expect::<Refused>().await;
    assert_eq!(refused.reason, RefusedReason::Wrong);
    let _: SignInAccepted = laptop
        .ask(&SignInCode {
            email: ADMIN.to_string(),
            code: sign_in_code,
        })
        .await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_code_asked_from_one_tablet_is_refused_at_another() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = first_admin(&server, &sink).await;
    let (mut first, _) = tablet(&server, &mut admin).await;
    let (mut second, _) = tablet(&server, &mut admin).await;

    let code = mailed_code(&mut first, &sink).await;
    assert_eq!(
        refusal(&mut second, &code).await,
        AdminConfirmationRefusedReason::Wrong
    );
    let _: AdminConfirmationAccepted = first.ask(&check(&code)).await;
    // A used code is refused.
    assert_eq!(
        refusal(&mut first, &code).await,
        AdminConfirmationRefusedReason::Wrong
    );

    server.shutdown().await;
}
