//! Replying to an email: the `email_reply` tool, and a person's own reply from
//! the email's notification.
//!
//! The tool needs an approval, and the approval prompt reads back the whole
//! mail: to, subject and text. A person's own reply was read back on their
//! device before it is asked for.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use heem_core::approvals::ApprovalKind;
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::email::{
    EmailNotificationLevel, EmailReference, EmailReplyOutcome, EmailReplySend, MailboxOwner,
};
use heem_protocol::notifications::NotificationId;
use serde::Deserialize;
use serde_json::json;
use tokio::time::timeout;

use super::send::{MAILBOX_LIMIT, OutgoingMail, SendFailure, is_misleading_address, send_mail};
use super::store::EmailToReply;
use super::{EmailService, app_password_name};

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
        let service = self.service.clone();
        let actor = ctx.actor.clone();
        // In a task of its own: a turn that is stopped halfway does not leave it
        // open whether the mail went out.
        let sent = tokio::spawn(async move {
            let Some(_on_its_way) = service.claim(&reply.target.notification_id) else {
                return Err(SendFailure::NotSent(
                    "another reply to this email is on its way",
                ));
            };
            // Read after the claim. The person approved a second reply only when the
            // approval said that there is one.
            let shown = service.take_shown_earlier(&actor, &reply);
            let earlier = service.earlier_reply(&reply.target.notification_id);
            if earlier.is_some() && earlier != shown {
                return Err(SendFailure::NotSent(
                    "another reply to this email went out, or may have, while the approval \
                     waited: ask again, and the approval says so",
                ));
            }
            service.send_and_note(&actor, &reply).await
        })
        .await
        .map_err(|_| PortError::other("sending the reply stopped"))?;
        sent.map_err(|failure| match failure {
            SendFailure::NotSent(why) => PortError::unavailable(why),
            SendFailure::SignInRefused => PortError::unavailable(
                "the mail server refused the sign-in of the mailbox: an admin can set a new app \
                 password",
            ),
            SendFailure::Unknown => PortError::unavailable(
                "the mail server stopped answering: the reply may or may not have been sent",
            ),
        })?;
        // Nothing from the incoming email or the mail server goes back to the model.
        Ok(json!({ "sent": true }))
    }

    /// The steps of sending have limits of their own, 110 seconds together. This one is
    /// longer, so the tool itself says whether the mail went out.
    fn time_limit(&self) -> Duration {
        Duration::from_secs(120)
    }

    fn approval_read_back(&self, ctx: &ToolContext, args: &serde_json::Value) -> Option<String> {
        Some(match self.reply(ctx, args) {
            Ok(reply) => {
                let earlier = self.service.earlier_reply(&reply.target.notification_id);
                self.service.note_shown_earlier(&ctx.actor, &reply, earlier);
                let warning = match earlier {
                    None => "",
                    Some(EarlierReply::Sent) => "This email already has a reply.\n",
                    Some(EarlierReply::MaybeSent) => {
                        "A reply to this email may already have been sent.\n"
                    }
                };
                format!(
                    "{warning}Send to {}, subject {}:\n{}",
                    reply.to, reply.subject, reply.text
                )
            }
            Err(_) => "Nothing will be sent: there is no such email in your mailbox.".to_owned(),
        })
    }
}

/// What is known of a reply that was made to an email before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EarlierReply {
    /// One went out.
    Sent,
    /// One may have gone out.
    MaybeSent,
}

/// The most approvals whose warning is remembered. Most are answered within
/// minutes; one that is forgotten is only asked again.
const SHOWN_EARLIER_KEPT: usize = 256;

/// Names one reply an approval read back: who asked, the email and the text.
fn shown_key(actor: &Actor, reply: &Reply) -> u64 {
    let mut hasher = DefaultHasher::new();
    actor.person.hash(&mut hasher);
    reply.target.notification_id.hash(&mut hasher);
    reply.text.hash(&mut hasher);
    hasher.finish()
}

/// Takes the notification off the list of replies on their way, also when the
/// send ends early.
struct OnItsWay<'a> {
    service: &'a EmailService,
    notification_id: NotificationId,
}

impl Drop for OnItsWay<'_> {
    fn drop(&mut self) {
        self.service
            .replies_on_their_way
            .lock()
            .unwrap()
            .remove(&self.notification_id);
    }
}

impl EmailService {
    /// Take the one place for a reply to this notification's email. None while
    /// another is on its way.
    fn claim(&self, id: &NotificationId) -> Option<OnItsWay<'_>> {
        let is_first = self.replies_on_their_way.lock().unwrap().insert(id.clone());
        is_first.then(|| OnItsWay {
            service: self,
            notification_id: id.clone(),
        })
    }

    /// What is known of an earlier reply to the email of this notification.
    fn earlier_reply(&self, id: &NotificationId) -> Option<EarlierReply> {
        let notification = self.notifications.notification(id)?;
        if notification.answer_text.is_some() {
            Some(EarlierReply::Sent)
        } else if notification.reply_may_have_gone_out {
            Some(EarlierReply::MaybeSent)
        } else {
            None
        }
    }

    /// Remember what an approval said of an earlier reply.
    fn note_shown_earlier(&self, actor: &Actor, reply: &Reply, earlier: Option<EarlierReply>) {
        let mut shown = self.shown_earlier_replies.lock().unwrap();
        let key = shown_key(actor, reply);
        match earlier {
            Some(earlier) => {
                if shown.len() >= SHOWN_EARLIER_KEPT {
                    shown.clear();
                }
                shown.insert(key, earlier);
            }
            None => {
                shown.remove(&key);
            }
        }
    }

    /// What the approval of this reply said of an earlier one.
    fn take_shown_earlier(&self, actor: &Actor, reply: &Reply) -> Option<EarlierReply> {
        self.shown_earlier_replies
            .lock()
            .unwrap()
            .remove(&shown_key(actor, reply))
    }

    /// Hand a reply to the mail server of the mailbox its email came to.
    async fn deliver(&self, reply: &Reply) -> Result<(), SendFailure> {
        let mailbox = &reply.target.mailbox;
        let generation = reply.target.generation;
        let password = self
            .vault
            .get(&app_password_name(&mailbox.mailbox_id, generation))
            .ok_or(SendFailure::SignInRefused)?;
        // The mailbox may have been replaced since the reply was read. A
        // replacement waits until the reply is handed to the mail server.
        let lock = self.mailbox_lock(&mailbox.mailbox_id);
        let Ok(_sending) = timeout(MAILBOX_LIMIT, lock.read()).await else {
            return Err(SendFailure::NotSent("the mailbox is being changed"));
        };
        match self
            .store
            .generation_is_current(&mailbox.mailbox_id, generation)
        {
            Ok(true) => {
                let mail = OutgoingMail {
                    to: &reply.to,
                    subject: &reply.subject,
                    text: &reply.text,
                    answers_message_id: reply.target.message_id_header.as_deref(),
                };
                send_mail(mailbox, &password, &mail).await
            }
            Ok(false) => Err(SendFailure::NotSent("the mailbox was replaced")),
            Err(_) => Err(SendFailure::NotSent("the mailbox could not be read")),
        }
    }

    /// Send a reply, and keep with the email's notification what came of it. The
    /// notification is answered only once the mail server took the reply. That it
    /// may have gone out is stored before it is handed over, so a server that
    /// stops halfway still knows.
    async fn send_and_note(&self, actor: &Actor, reply: &Reply) -> Result<(), SendFailure> {
        let id = &reply.target.notification_id;
        let was_unsure = self
            .notifications
            .expect_email_reply(id)
            .map_err(|_| SendFailure::NotSent("the notification could not be saved"))?;
        let result = self.deliver(reply).await;
        match &result {
            Ok(()) => {
                tracing::info!("a reply to an email was sent");
                // The household's notification reaches shared devices, and one at
                // the least level shows nothing of its email: no words there.
                let mailbox = &reply.target.mailbox;
                let shows_words = mailbox.owner != MailboxOwner::Household
                    && mailbox.notification_level != EmailNotificationLevel::Least;
                let words = shows_words.then_some(reply.text.as_str());
                self.notifications.note_email_reply(actor, id, words);
            }
            Err(failure @ (SendFailure::NotSent(_) | SendFailure::SignInRefused)) => {
                // Fixed words only, never what the mail server said.
                tracing::warn!("a reply to an email was not sent: {failure:?}");
                self.notifications
                    .set_reply_may_have_gone_out(id, was_unsure);
            }
            Err(SendFailure::Unknown) => {
                tracing::warn!("the mail server stopped answering while it took a reply");
                self.notifications.set_reply_may_have_gone_out(id, true);
            }
        }
        result
    }

    /// Send a person's own words as a reply to the email of a notification. They
    /// saw what goes out and said yes, so no approval follows.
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
        let Some(_on_its_way) = self.claim(id) else {
            return EmailReplyOutcome::OnItsWay;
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
        if is_misleading_address(&target.reply_address) {
            return EmailReplyOutcome::MisleadingAddress;
        }
        let reply = Reply {
            to: target.reply_address.clone(),
            subject: reply_subject(&target.subject),
            text: message.reply_text.clone(),
            target,
        };
        match self.send_and_note(actor, &reply).await {
            Ok(()) => EmailReplyOutcome::Sent,
            Err(SendFailure::NotSent(_)) => EmailReplyOutcome::MailServerFailed,
            Err(SendFailure::SignInRefused) => EmailReplyOutcome::SignInRefused,
            Err(SendFailure::Unknown) => EmailReplyOutcome::Unknown,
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
