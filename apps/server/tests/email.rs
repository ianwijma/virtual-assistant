//! Email over a real connection: an admin sets up a mailbox and reads it back.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::email::{
    EmailMailboxSet, EmailMailboxes, EmailMailboxesList, EmailNotificationLevel, ImapSecurity,
    MailboxOwner, SmtpSecurity,
};

const APP_PASSWORD: &str = "correct-horse-app-password";

#[tokio::test]
async fn an_admin_sets_a_mailbox_and_lists_it_without_its_password() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let person = granted.person.expect("a personal device has a person");

    admin
        .send(&EmailMailboxSet {
            mailbox_id: None,
            owner: MailboxOwner::Person {
                person_id: person.clone(),
            },
            email_address: "admin@example.org".to_string(),
            imap_host: "imap.example.org".to_string(),
            imap_port: 993,
            imap_security: ImapSecurity::Tls,
            smtp_host: "smtp.example.org".to_string(),
            smtp_port: 465,
            smtp_security: SmtpSecurity::Tls,
            login_name: "admin".to_string(),
            notification_level: EmailNotificationLevel::Title,
            kept_for_days: Some(30),
            app_password: Some(APP_PASSWORD.to_string()),
        })
        .await;
    let _: (EmailMailboxes, _) = admin.expect().await;

    admin.send(&EmailMailboxesList {}).await;
    let (listed, envelope): (EmailMailboxes, _) = admin.expect().await;
    assert_eq!(listed.mailboxes.len(), 1);
    let mailbox = &listed.mailboxes[0];
    assert_eq!(mailbox.email_address, "admin@example.org");
    assert_eq!(mailbox.owner, MailboxOwner::Person { person_id: person });
    assert!(mailbox.has_app_password);
    let raw = serde_json::to_string(&envelope).unwrap();
    assert!(
        !raw.contains(APP_PASSWORD),
        "the reply must not carry the password"
    );
}
