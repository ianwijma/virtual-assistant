//! Replying to an email: the `email_reply` tool, a person's own reply from the
//! email's notification, and the SMTP send.
//!
//! The tool needs an approval, and the approval prompt reads back the whole
//! mail: to, subject and text. A person's own reply was read back on their
//! device before it is asked for.

use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use heem_core::approvals::ApprovalKind;
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::email::{
    EmailReference, EmailReplyOutcome, EmailReplySend, MailboxSettings, SmtpSecurity,
};
use heem_protocol::notifications::NotificationId;
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use serde::Deserialize;
use serde_json::json;

use super::store::EmailToReply;
use super::{EmailService, app_password_name, is_plain_port};
use crate::calendar::mail_date_now;

/// The tools of the email module: read an email and reply to one.
pub fn email_tools(service: Arc<EmailService>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(super::read::ReadTool {
            service: service.clone(),
        }),
        Arc::new(super::search::SearchTool {
            service: service.clone(),
        }),
        Arc::new(ReplyTool { service }),
    ]
}

#[derive(Deserialize)]
struct ReplyArgs {
    email_id: String,
    text: String,
}

/// The mail a reply is going to send.
struct Reply {
    to: String,
    subject: String,
    text: String,
    target: EmailToReply,
}

struct ReplyTool {
    service: Arc<EmailService>,
}

impl ReplyTool {
    /// The reply for these arguments: the email must be in the caller's own mailbox.
    fn reply(&self, ctx: &ToolContext, args: &serde_json::Value) -> Result<Reply, PortError> {
        let args: ReplyArgs = serde_json::from_value(args.clone())
            .map_err(|error| PortError::other(format!("bad arguments: {error}")))?;
        let Some(person) = &ctx.actor.person else {
            return Err(PortError::refused("a guest cannot reply to an email"));
        };
        let target = self
            .service
            .store
            .email_to_reply(person, &args.email_id)?
            .ok_or_else(|| PortError::not_found("there is no such email in your mailbox"))?;
        Ok(Reply {
            to: target.reply_address.clone(),
            subject: reply_subject(&target.subject),
            text: args.text,
            target,
        })
    }
}

#[async_trait::async_trait]
impl Tool for ReplyTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "email_reply".to_string(),
            module: "email".to_string(),
            description: "Reply to an email that came to the person's mailbox. It is sent to the \
                          sender, after the person approves the text."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "email_id": { "type": "string", "description": "The email to reply to." },
                    "text": { "type": "string", "description": "The text of the reply." }
                },
                "required": ["email_id", "text"]
            }),
            risk: Risk::Message,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let reply = self.reply(ctx, &args)?;
        self.service
            .deliver(&reply)
            .await
            .map_err(|failure| match failure {
                SendFailure::NotSent(why) => PortError::unavailable(why),
                SendFailure::Unknown => PortError::unavailable(
                    "the mail server stopped answering: the reply may or may not have been sent",
                ),
            })?;
        // Nothing from the incoming email or the mail server goes back to the model.
        Ok(json!({ "sent": true }))
    }

    fn approval_read_back(&self, ctx: &ToolContext, args: &serde_json::Value) -> Option<String> {
        Some(match self.reply(ctx, args) {
            Ok(reply) => format!(
                "Send to {}, subject {}:\n{}",
                reply.to, reply.subject, reply.text
            ),
            Err(_) => "Nothing will be sent: there is no such email in your mailbox.".to_owned(),
        })
    }
}

/// Why a reply did not go out for sure.
enum SendFailure {
    /// It was not sent.
    NotSent(&'static str),
    /// The mail server stopped answering while it was handed over.
    Unknown,
}

/// Takes the notification off the list of replies on their way, also when the
/// send ends early.
struct OnItsWay<'a> {
    service: &'a EmailService,
    notification_id: &'a NotificationId,
}

impl Drop for OnItsWay<'_> {
    fn drop(&mut self) {
        self.service
            .replies_on_their_way
            .lock()
            .unwrap()
            .remove(self.notification_id);
    }
}

impl EmailService {
    /// Hand a reply to the mail server of the mailbox its email came to.
    async fn deliver(&self, reply: &Reply) -> Result<(), SendFailure> {
        let mailbox = &reply.target.mailbox;
        let generation = reply.target.generation;
        let password = self
            .vault
            .get(&app_password_name(&mailbox.mailbox_id, generation))
            .ok_or(SendFailure::NotSent("the mailbox has no app password"))?;
        // The mailbox may have been replaced since the reply was read. A
        // replacement waits until the reply is handed to the mail server.
        let lock = self.mailbox_lock(&mailbox.mailbox_id);
        let _sending = lock.read().await;
        match self
            .store
            .generation_is_current(&mailbox.mailbox_id, generation)
        {
            Ok(true) => send_reply(mailbox, &password, reply).await,
            Ok(false) => Err(SendFailure::NotSent("the mailbox was replaced")),
            Err(_) => Err(SendFailure::NotSent("the mailbox could not be read")),
        }
    }

    /// Send a person's own words as a reply to the email of a notification. They
    /// saw what goes out and said yes, so no approval follows. The notification
    /// is answered only once the mail server took the reply.
    pub(super) async fn send_own_reply(
        &self,
        actor: &Actor,
        message: &EmailReplySend,
    ) -> EmailReplyOutcome {
        let id = &message.notification_id;
        if message.reply_text.trim().is_empty() {
            return EmailReplyOutcome::Empty;
        }
        // Who may open the email from its notification, on this device, may reply.
        let reference = EmailReference::Notification {
            notification_id: id.clone(),
        };
        let (Some(person), Some(email)) = (
            actor.person.as_ref(),
            self.email_for_actor(actor, &reference),
        ) else {
            return EmailReplyOutcome::Gone;
        };
        if !self.replies_on_their_way.lock().unwrap().insert(id.clone()) {
            return EmailReplyOutcome::AlreadyReplied;
        }
        let _on_its_way = OnItsWay {
            service: self,
            notification_id: id,
        };
        // Read after the claim, so two presses never both find it unanswered.
        match self.notifications.notification(id) {
            None => return EmailReplyOutcome::Gone,
            Some(notification) if notification.answer_text.is_some() => {
                return EmailReplyOutcome::AlreadyReplied;
            }
            Some(_) => {}
        }
        let target = match self.store.email_to_reply(person, &email.email_id) {
            Ok(Some(target)) => target,
            Ok(None) => return EmailReplyOutcome::Gone,
            Err(error) => {
                tracing::warn!("cannot read the email to reply to: {error}");
                return EmailReplyOutcome::MailServerFailed;
            }
        };
        if target.reply_address != message.reply_address {
            return EmailReplyOutcome::OtherAddress;
        }
        let reply = Reply {
            to: target.reply_address.clone(),
            subject: reply_subject(&target.subject),
            text: message.reply_text.clone(),
            target,
        };
        match self.deliver(&reply).await {
            Ok(()) => {
                tracing::info!("a person's own reply to an email was sent");
                self.notifications
                    .note_email_reply(actor, id, &message.reply_text);
                EmailReplyOutcome::Sent
            }
            Err(SendFailure::NotSent(why)) => {
                tracing::warn!("a person's own reply to an email was not sent: {why}");
                EmailReplyOutcome::MailServerFailed
            }
            Err(SendFailure::Unknown) => {
                tracing::warn!("the mail server stopped answering while it took a reply");
                EmailReplyOutcome::Unknown
            }
        }
    }
}

/// "Re: <subject>", without a second "Re:".
pub(super) fn reply_subject(subject: &str) -> String {
    if subject.trim_start().to_ascii_lowercase().starts_with("re:") {
        subject.to_owned()
    } else {
        format!("Re: {subject}")
    }
}

/// A header text as plain ASCII: RFC 2047 "Q" encoding when it is not.
fn header_text(text: &str) -> String {
    let text = text.replace(['\r', '\n'], " ");
    if text.is_ascii() {
        return text;
    }
    let mut encoded = String::from("=?utf-8?Q?");
    for byte in text.bytes() {
        match byte {
            b' ' => encoded.push('_'),
            b if b.is_ascii_alphanumeric() => encoded.push(b as char),
            b => encoded.push_str(&format!("={b:02X}")),
        }
    }
    encoded.push_str("?=");
    encoded
}

async fn send_reply(
    mailbox: &MailboxSettings,
    password: &str,
    reply: &Reply,
) -> Result<(), SendFailure> {
    let bad_address = SendFailure::NotSent("the address to reply to is not valid");
    let from: Address = mailbox
        .email_address
        .parse()
        .map_err(|_| SendFailure::NotSent("the mailbox address is not valid"))?;
    let Ok(to) = reply.to.parse::<Address>() else {
        return Err(bad_address);
    };
    let Ok(envelope) = Envelope::new(Some(from.clone()), vec![to.clone()]) else {
        return Err(bad_address);
    };
    let mut headers = format!(
        "From: <{from}>\r\nTo: <{to}>\r\nDate: {}\r\nSubject: {}\r\n",
        mail_date_now(),
        header_text(&reply.subject)
    );
    if let Some(id) = &reply.target.message_id_header {
        let id = id.trim_matches(['<', '>']);
        headers.push_str(&format!("In-Reply-To: <{id}>\r\nReferences: <{id}>\r\n"));
    }
    let (encoding, body) = mail_body(&reply.text);
    // Built by hand, like the sign-in mail: see crate::mail.
    let message = format!(
        "{headers}MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: {encoding}\r\n\r\n{body}\r\n"
    );

    let builder = if is_plain_port(mailbox.smtp_port) {
        // Only the fake server of a test is reached this way.
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
            &mailbox.smtp_host,
        ))
    } else {
        match mailbox.smtp_security {
            SmtpSecurity::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&mailbox.smtp_host),
            SmtpSecurity::Starttls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&mailbox.smtp_host)
            }
        }
    }
    .map_err(|_| SendFailure::NotSent("could not connect to the mail server"))?;
    // The errors of the mail server are not passed on: their text comes from
    // outside. (lettre's own `tracing` feature, which logs what it sends, is off.)
    let transport = builder
        .port(mailbox.smtp_port)
        .credentials(Credentials::new(
            mailbox.login_name.clone(),
            password.to_owned(),
        ))
        .build();
    // Connect and sign in once without the mail: what fails here sent nothing,
    // while a connection lost later may have.
    if !matches!(transport.test_connection().await, Ok(true)) {
        return Err(SendFailure::NotSent("could not connect to the mail server"));
    }
    transport
        .send_raw(&envelope, message.as_bytes())
        .await
        .map(|_| ())
        .map_err(|error| {
            if error.is_permanent() || error.is_transient() {
                SendFailure::NotSent("the mail server refused to send the reply")
            } else {
                SendFailure::Unknown
            }
        })
}

/// The longest line a mail may have, in bytes, without its line end.
const LONGEST_MAIL_LINE: usize = 998;

/// The text of a mail with its transfer encoding: as it is, or in base64 when a
/// line of it is longer than a mail server takes.
fn mail_body(text: &str) -> (&'static str, String) {
    let body = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if body
        .split("\r\n")
        .all(|line| line.len() <= LONGEST_MAIL_LINE)
    {
        return ("8bit", body);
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
    fn a_long_line_is_wrapped_and_keeps_its_words() {
        assert_eq!(mail_body("One\ntwo"), ("8bit", "One\r\ntwo".to_owned()));
        let long = "é ".repeat(600);
        let (encoding, body) = mail_body(&long);
        assert_eq!(encoding, "base64");
        assert!(body.split("\r\n").all(|line| line.len() <= 76));
        let decoded = BASE64_STANDARD.decode(body.replace("\r\n", "")).unwrap();
        assert_eq!(decoded, long.as_bytes());
    }
}
