//! Replying to an email: the `email_reply` tool and the SMTP send.
//!
//! The tool needs an approval, and the approval prompt reads back the whole
//! mail: to, subject and text.

use std::sync::Arc;

use heem_core::approvals::ApprovalKind;
use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::email::{MailboxSettings, SmtpSecurity};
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
        let mailbox = &reply.target.mailbox;
        let generation = reply.target.generation;
        let password = self
            .service
            .vault
            .get(&app_password_name(&mailbox.mailbox_id, generation))
            .ok_or_else(|| PortError::unavailable("the mailbox has no app password"))?;
        // The mailbox may have been replaced since the reply was read. A
        // replacement waits until the reply is handed to the mail server.
        let lock = self.service.mailbox_lock(&mailbox.mailbox_id);
        let _sending = lock.read().await;
        if !self
            .service
            .store
            .generation_is_current(&mailbox.mailbox_id, generation)?
        {
            return Err(PortError::unavailable("the mailbox was replaced"));
        }
        send_reply(mailbox, &password, &reply)
            .await
            .map_err(PortError::unavailable)?;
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

/// "Re: <subject>", without a second "Re:".
fn reply_subject(subject: &str) -> String {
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
) -> Result<(), String> {
    let from: Address = mailbox
        .email_address
        .parse()
        .map_err(|_| "the mailbox address is not valid")?;
    let to: Address = reply
        .to
        .parse()
        .map_err(|_| "the address to reply to is not valid")?;
    let envelope = Envelope::new(Some(from.clone()), vec![to.clone()])
        .map_err(|_| "the address to reply to is not valid")?;
    let mut headers = format!(
        "From: <{from}>\r\nTo: <{to}>\r\nDate: {}\r\nSubject: {}\r\n",
        mail_date_now(),
        header_text(&reply.subject)
    );
    if let Some(id) = &reply.target.message_id_header {
        let id = id.trim_matches(['<', '>']);
        headers.push_str(&format!("In-Reply-To: <{id}>\r\nReferences: <{id}>\r\n"));
    }
    let body = reply.text.replace("\r\n", "\n").replace('\n', "\r\n");
    // Built by hand, like the sign-in mail: see crate::mail.
    let message = format!(
        "{headers}MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: 8bit\r\n\r\n{body}\r\n"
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
    .map_err(|_| "could not connect to the mail server")?;
    // The errors of the mail server are not passed on: their text comes from
    // outside. (lettre's own `tracing` feature, which logs what it sends, is off.)
    builder
        .port(mailbox.smtp_port)
        .credentials(Credentials::new(
            mailbox.login_name.clone(),
            password.to_owned(),
        ))
        .build()
        .send_raw(&envelope, message.as_bytes())
        .await
        .map(|_| ())
        .map_err(|error| {
            if error.is_permanent() || error.is_transient() {
                "the mail server refused to send the reply".to_owned()
            } else {
                "could not connect to the mail server".to_owned()
            }
        })
}
