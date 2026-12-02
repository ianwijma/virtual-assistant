//! Sending a sign-in code by mail.

mod common;

use common::SmtpSink;
use heem_server::mail::{MailAccount, MailSecurity, send_sign_in_code};
use heem_server::vault::Vault;

fn account(port: u16) -> MailAccount {
    MailAccount {
        host: "127.0.0.1".to_string(),
        port,
        security: MailSecurity::None,
        username: String::new(),
        password: String::new(),
        from_address: "heem@example.test".to_string(),
    }
}

#[tokio::test]
async fn sign_in_code_reaches_the_mail_server() {
    let sink = SmtpSink::start().await;
    send_sign_in_code(&account(sink.port), "ian@example.test", "123456")
        .await
        .unwrap();

    let messages = sink.messages();
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("Subject: Your Heem sign-in code: 123456"));
    assert!(messages[0].contains("valid for 10 minutes"));
}

#[tokio::test]
async fn unreachable_mail_server_gives_an_error() {
    // Port 1 on localhost is closed.
    let error = send_sign_in_code(&account(1), "ian@example.test", "123456")
        .await
        .unwrap_err();
    assert!(error.to_string().starts_with("mail server:"));
}

#[tokio::test]
async fn unencrypted_mail_to_another_machine_is_refused() {
    let mut remote = account(25);
    remote.host = "mail.example.test".to_string();
    let error = send_sign_in_code(&remote, "ian@example.test", "123456")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("only allowed to this machine"));
}

#[test]
fn account_round_trips_through_the_vault() {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::open(folder.path().join("vault.json")).unwrap();
    assert_eq!(MailAccount::load(&vault).unwrap(), None);
    account(2525).save(&vault).unwrap();
    assert_eq!(MailAccount::load(&vault).unwrap(), Some(account(2525)));
}
