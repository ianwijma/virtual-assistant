//! Handing one mail to the mail server of a mailbox, over SMTP.
//!
//! The steps are taken one by one on one connection, so that it is known whether
//! a mail that failed was not sent, or may have been.

use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use heem_core::approvals::is_hidden_character;
use heem_protocol::email::{MailboxSettings, SmtpSecurity};
use lettre::Address;
use lettre::transport::smtp::authentication::{Credentials, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::commands::{Data, Mail, Rcpt};
use lettre::transport::smtp::extension::{ClientId, Extension, MailBodyParameter, MailParameter};
use lettre::transport::smtp::response::Severity;
use tokio::time::timeout;

use super::is_plain_port;
use crate::calendar::mail_date_now;

/// A limit of the real server, and the short one of the tests.
const fn limit(seconds: u64) -> Duration {
    if cfg!(test) {
        Duration::from_millis(500)
    } else {
        Duration::from_secs(seconds)
    }
}

/// How long a send waits for its mailbox, which an admin may be changing. The
/// three limits together stay under the 120 seconds a page waits.
pub(super) const MAILBOX_LIMIT: Duration = limit(20);
/// How long connecting, signing in and naming the addresses may take.
const PREPARE_LIMIT: Duration = limit(30);
/// How long the mail server may take over the mail itself.
const HAND_OVER_LIMIT: Duration = limit(60);
/// How long the goodbye may take. What came of the mail is known by then.
const GOODBYE_LIMIT: Duration = limit(5);

/// Why a mail did not go out for sure. The reasons are fixed words: nothing the
/// mail server wrote, as that text comes from outside.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SendFailure {
    /// It was not sent.
    NotSent(&'static str),
    /// It was not sent: the mail server does not take the login name and the app
    /// password, or there is none.
    SignInRefused,
    /// The mail server stopped answering while it was handed over.
    Unknown,
}

/// A mail to one address.
pub(super) struct OutgoingMail<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    /// The Message-ID of the email it answers.
    pub answers_message_id: Option<&'a str>,
}

/// Whether an address holds a character that is not seen or that turns the text
/// around it, so that it can look like another address.
pub(super) fn is_misleading_address(address: &str) -> bool {
    address
        .chars()
        .any(|character| character.is_whitespace() || is_hidden_character(character, true))
}

/// Send a mail from a mailbox.
pub(super) async fn send_mail(
    mailbox: &MailboxSettings,
    password: &str,
    mail: &OutgoingMail<'_>,
) -> Result<(), SendFailure> {
    let from: Address = mailbox
        .email_address
        .parse()
        .map_err(|_| SendFailure::NotSent("the mailbox address is not valid"))?;
    if is_misleading_address(mail.to) {
        return Err(SendFailure::NotSent(
            "the address to reply to holds hidden characters",
        ));
    }
    let to: Address = mail
        .to
        .parse()
        .map_err(|_| SendFailure::NotSent("the address to reply to is not valid"))?;
    let message = mail_text(&from, &to, mail);

    let ready = timeout(PREPARE_LIMIT, open_for_mail(mailbox, password, from, to)).await;
    let mut connection = match ready {
        Ok(ready) => ready?,
        Err(_) => {
            return Err(SendFailure::NotSent(
                "the mail server did not answer in time",
            ));
        }
    };
    match timeout(HAND_OVER_LIMIT, connection.message(message.as_bytes())).await {
        // Only a 2xx says that it took the mail. The library also gives a 3xx here.
        Ok(Ok(answer)) if answer.code().severity == Severity::PositiveCompletion => {
            // It is sent, whatever comes of the goodbye.
            tokio::spawn(async move {
                let _ = timeout(GOODBYE_LIMIT, connection.quit()).await;
            });
            Ok(())
        }
        Ok(Err(error)) if error.is_permanent() || error.is_transient() => Err(
            SendFailure::NotSent("the mail server refused to send the reply"),
        ),
        Ok(_) | Err(_) => Err(SendFailure::Unknown),
    }
}

/// Whether the mail server takes the login name and the app password. Nothing is sent.
pub(super) async fn try_sign_in(
    mailbox: &MailboxSettings,
    password: &str,
) -> Result<(), SendFailure> {
    let mut connection = signed_in(mailbox, password).await?;
    tokio::spawn(async move {
        let _ = timeout(GOODBYE_LIMIT, connection.quit()).await;
    });
    Ok(())
}

/// An encrypted connection to the mail server, signed in.
async fn signed_in(
    mailbox: &MailboxSettings,
    password: &str,
) -> Result<AsyncSmtpConnection, SendFailure> {
    const NO_CONNECTION: SendFailure = SendFailure::NotSent("could not connect to the mail server");
    let host = mailbox.smtp_host.as_str();
    let hello = ClientId::default();
    let tls = || TlsParameters::new(host.to_owned()).map_err(|_| NO_CONNECTION);
    // Only the fake server of a test is reached without encryption.
    let is_plain = is_plain_port(mailbox.smtp_port);
    let starts_encrypted = !is_plain && mailbox.smtp_security == SmtpSecurity::Tls;
    let mut connection = AsyncSmtpConnection::connect_tokio1(
        (host, mailbox.smtp_port),
        Some(PREPARE_LIMIT),
        &hello,
        if starts_encrypted { Some(tls()?) } else { None },
        None,
    )
    .await
    .map_err(|_| NO_CONNECTION)?;
    if !is_plain && !starts_encrypted {
        connection
            .starttls(tls()?, &hello)
            .await
            .map_err(|_| NO_CONNECTION)?;
    }
    // The password never goes over a connection that is not encrypted.
    if !is_plain && !connection.is_encrypted() {
        return Err(NO_CONNECTION);
    }
    let credentials = Credentials::new(mailbox.login_name.clone(), password.to_owned());
    connection
        .auth(DEFAULT_MECHANISMS, &credentials)
        .await
        .map_err(|error| {
            if error.is_permanent() {
                SendFailure::SignInRefused
            } else {
                SendFailure::NotSent("signing in to the mail server failed")
            }
        })?;
    Ok(connection)
}

/// A connection on which the mail server waits for the text of the mail. Until
/// that text is given nothing is sent, so every error here is a "not sent".
async fn open_for_mail(
    mailbox: &MailboxSettings,
    password: &str,
    from: Address,
    to: Address,
) -> Result<AsyncSmtpConnection, SendFailure> {
    const REFUSED: SendFailure = SendFailure::NotSent("the mail server refused to send the reply");
    let mut connection = signed_in(mailbox, password).await?;
    let mut parameters = Vec::new();
    // The text of the mail is plain ASCII; only an address can hold other letters,
    // and it stands in the headers too.
    if !AsRef::<str>::as_ref(&from).is_ascii() || !AsRef::<str>::as_ref(&to).is_ascii() {
        let server = connection.server_info();
        if !server.supports_feature(Extension::SmtpUtfEight)
            || !server.supports_feature(Extension::EightBitMime)
        {
            return Err(SendFailure::NotSent(
                "the mail server does not take the letters of an address",
            ));
        }
        parameters.push(MailParameter::SmtpUtfEight);
        parameters.push(MailParameter::Body(MailBodyParameter::EightBitMime));
    }
    connection
        .command(Mail::new(Some(from), parameters))
        .await
        .map_err(|_| REFUSED)?;
    connection
        .command(Rcpt::new(to, Vec::new()))
        .await
        .map_err(|_| REFUSED)?;
    // Only a 354 asks for the text. Any other answer is of an earlier step: from then
    // on a refusal of the mail would be read as its acceptance.
    let answer = connection.command(Data).await.map_err(|_| REFUSED)?;
    if !answer.has_code(354) {
        return Err(SendFailure::NotSent(
            "the mail server did not ask for the text of the mail",
        ));
    }
    Ok(connection)
}

/// The whole mail, headers and text. Built by hand, like the sign-in mail: see
/// `crate::mail`.
fn mail_text(from: &Address, to: &Address, mail: &OutgoingMail<'_>) -> String {
    let mut headers = format!(
        "From: <{from}>\r\nTo: <{to}>\r\nDate: {}\r\nSubject: {}\r\n",
        mail_date_now(),
        header_text(mail.subject)
    );
    // An id that could break the headers is left out: the reply then only
    // stands apart from the email it answers.
    if let Some(id) = mail.answers_message_id {
        let id = id.trim_matches(['<', '>']);
        let is_plain = id.len() <= 900 && id.bytes().all(|byte| byte.is_ascii_graphic());
        if is_plain && !id.is_empty() {
            headers.push_str(&format!("In-Reply-To: <{id}>\r\nReferences: <{id}>\r\n"));
        }
    }
    let (encoding, body) = mail_body(mail.text);
    format!(
        "{headers}MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: {encoding}\r\n\r\n{body}\r\n"
    )
}

/// The most bytes of one encoded word between its `=?utf-8?Q?` and `?=`: the
/// word then stays under 75, also after the header's name.
const ENCODED_WORD_ROOM: usize = 52;

/// A header text as plain ASCII on short lines: RFC 2047 "Q" encoding when it is
/// not ASCII or too long for one line.
fn header_text(text: &str) -> String {
    let text = text.replace(char::is_control, " ");
    if text.is_ascii() && text.len() <= 200 {
        return text;
    }
    let mut words = vec![String::new()];
    for character in text.chars() {
        let mut bytes = [0; 4];
        let mut encoded = String::new();
        for byte in character.encode_utf8(&mut bytes).bytes() {
            match byte {
                b' ' => encoded.push('_'),
                b if b.is_ascii_alphanumeric() => encoded.push(b as char),
                b => encoded.push_str(&format!("={b:02X}")),
            }
        }
        // A letter is never cut over two words.
        if words
            .last()
            .is_none_or(|word| word.len() + encoded.len() > ENCODED_WORD_ROOM)
        {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push_str(&encoded);
        }
    }
    words
        .iter()
        .map(|word| format!("=?utf-8?Q?{word}?="))
        .collect::<Vec<_>>()
        .join("\r\n ")
}

/// The longest line a mail may have, in bytes, without its line end.
const LONGEST_MAIL_LINE: usize = 998;

/// The text of a mail with its transfer encoding: as it is, or in base64 when it
/// is not all ASCII or has a line longer than a mail server takes. So every mail
/// server takes it.
fn mail_body(text: &str) -> (&'static str, String) {
    let body = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if body.is_ascii()
        && body
            .split("\r\n")
            .all(|line| line.len() <= LONGEST_MAIL_LINE)
    {
        return ("7bit", body);
    }
    let mut wrapped = String::new();
    // 57 bytes make a line of 76.
    for part in body.as_bytes().chunks(57) {
        if !wrapped.is_empty() {
            wrapped.push_str("\r\n");
        }
        wrapped.push_str(&BASE64_STANDARD.encode(part));
    }
    ("base64", wrapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_every_mail_server_takes_keeps_its_words() {
        assert_eq!(mail_body("One\ntwo"), ("7bit", "One\r\ntwo".to_owned()));
        for text in ["Café", &"long ".repeat(300)] {
            let (encoding, body) = mail_body(text);
            assert_eq!(encoding, "base64");
            assert!(body.split("\r\n").all(|line| line.len() <= 76));
            let decoded = BASE64_STANDARD.decode(body.replace("\r\n", "")).unwrap();
            assert_eq!(decoded, text.as_bytes());
        }
    }

    #[test]
    fn a_long_subject_is_cut_into_short_words_between_its_letters() {
        assert_eq!(header_text("Re: Lunch"), "Re: Lunch");
        let header = header_text(&"é".repeat(400));
        assert!(header.is_ascii());
        for word in header.split("\r\n ") {
            assert!(word.len() <= 75, "{word}");
            let letters = word
                .strip_prefix("=?utf-8?Q?")
                .and_then(|word| word.strip_suffix("?="))
                .unwrap();
            assert_eq!(letters.replace("=C3=A9", ""), "", "a letter was cut");
        }
        assert_eq!(header.matches("=C3=A9").count(), 400);
    }

    #[test]
    fn an_outside_id_or_address_never_breaks_or_misleads() {
        let address: Address = "bob@example.com".parse().unwrap();
        let text = |id| {
            mail_text(
                &address,
                &address,
                &OutgoingMail {
                    to: "bob@example.com",
                    subject: "Hi",
                    text: "Yes",
                    answers_message_id: Some(id),
                },
            )
        };
        assert!(text("1@example.com").contains("In-Reply-To: <1@example.com>"));
        assert!(!text("1@x\r\nBcc: <eve@example.com>").contains("eve"));
        assert!(is_misleading_address("moc.elpmaxe\u{202E}@evil.example"));
        assert!(!is_misleading_address("zoë@example.com"));
    }
}
