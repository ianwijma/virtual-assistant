//! Email: the mailboxes the server watches for new emails.
//!
//! The app password of a mailbox is only in the vault. The admin sets mailboxes
//! up; watching, notifying, login codes and replies are added in files of their
//! own.

mod admin;
mod background_model;
mod login_code;
mod masked;
mod read;
mod reply;
mod search;
mod send;
mod store;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod watch;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::email::{
    EmailDetails, EmailEmail, EmailGet, EmailLoginCode, EmailLoginCodeGet, EmailReplyResult,
    EmailReplySend,
};
use heem_protocol::notifications::NotificationId;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use tokio::sync::RwLock;

use crate::connection::Registry;
use crate::db::Database;
use crate::notifications::NotificationService;
use crate::vault::Vault;
pub use background_model::BackgroundModels;
pub(crate) use login_code::{may_leave_the_house, may_show};
pub use read::EmailMarks;
pub use reply::email_tools;
pub use store::EmailStore;

/// What the email service asks of the AI. Both answers are best effort.
#[async_trait]
pub trait EmailAi: Send + Sync {
    /// A short summary of an email's text. `None` when the AI cannot answer.
    async fn summarise(&self, email_text: &str) -> Option<String>;
    /// The login code in an email's text.
    async fn find_login_code(&self, email_text: &str) -> CodeCheck;
}

/// What a check for the login code of an email found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeCheck {
    /// The code, as a person types it.
    Found(String),
    /// No code: also when no AI is there to ask.
    NoCode,
    /// The AI did not answer in time, or failed: no Copy code, and the summary
    /// is hidden when in doubt. Never asked again.
    Unknown,
}

impl CodeCheck {
    /// The code, when one was found.
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Found(code) => Some(code),
            Self::NoCode | Self::Unknown => None,
        }
    }
}

/// An AI that never answers. For a server with no provider to ask.
pub struct NoEmailAi;

#[async_trait]
impl EmailAi for NoEmailAi {
    async fn summarise(&self, _email_text: &str) -> Option<String> {
        None
    }

    async fn find_login_code(&self, _email_text: &str) -> CodeCheck {
        CodeCheck::NoCode
    }
}

/// Whether the connection to this port is plain. Only the fake servers of the
/// tests are: a mailbox is always reached encrypted.
fn is_plain_port(port: u16) -> bool {
    #[cfg(test)]
    {
        testing::is_plain_port(port)
    }
    #[cfg(not(test))]
    {
        let _ = port;
        false
    }
}

/// The vault name of a mailbox's app password. It holds the generation, so the
/// password of a replaced mailbox is never read for the new one.
pub fn app_password_name(mailbox_id: &str, generation: i64) -> String {
    format!("email.mailbox.{mailbox_id}.{generation}.app_password")
}

/// The mailboxes, and what is done with the emails that come to them.
pub struct EmailService {
    store: EmailStore,
    clock: Arc<dyn Clock>,
    vault: Vault,
    registry: Arc<Registry>,
    /// Where the notification of a new email is posted.
    notifications: Arc<NotificationService>,
    /// Summaries and login codes.
    ai: Arc<dyn EmailAi>,
    ids: Mutex<MessageIds>,
    /// One lock per mailbox. An edit or a removal holds the write side from its
    /// first read; publishing a notification and sending a reply hold the read
    /// side from the generation check to the hand-off.
    mailbox_locks: Mutex<HashMap<String, Arc<RwLock<()>>>>,
    /// The notifications a person's own reply is on its way for: one at a time.
    replies_on_their_way: Mutex<HashSet<NotificationId>>,
    /// What the approvals that wait said of an earlier reply to their email, by the
    /// reply they read back.
    shown_earlier_replies: Mutex<HashMap<u64, reply::EarlierReply>>,
    /// The household's model for background work, for the admin's messages.
    background_models: OnceLock<Arc<BackgroundModels>>,
}

impl EmailService {
    /// A service over the database. `registry` is where replies to devices go.
    pub fn new(
        database: Database,
        clock: Arc<dyn Clock>,
        vault: Vault,
        registry: Arc<Registry>,
        notifications: Arc<NotificationService>,
        ai: Arc<dyn EmailAi>,
    ) -> Self {
        Self {
            store: EmailStore::new(database),
            clock,
            vault,
            registry,
            notifications,
            ai,
            ids: Mutex::new(MessageIds::new()),
            mailbox_locks: Mutex::new(HashMap::new()),
            replies_on_their_way: Mutex::new(HashSet::new()),
            shown_earlier_replies: Mutex::new(HashMap::new()),
            background_models: OnceLock::new(),
        }
    }

    /// A service whose AI is the household's model for background work, and
    /// which answers the admin's messages about that model.
    pub fn with_background_models(
        database: Database,
        clock: Arc<dyn Clock>,
        vault: Vault,
        registry: Arc<Registry>,
        notifications: Arc<NotificationService>,
        models: Arc<BackgroundModels>,
    ) -> Self {
        let service = Self::new(
            database,
            clock,
            vault,
            registry,
            notifications,
            models.clone(),
        );
        let _ = service.background_models.set(models);
        service
    }

    /// The lock of a mailbox, made on first use.
    fn mailbox_lock(&self, mailbox_id: &str) -> Arc<RwLock<()>> {
        self.mailbox_locks
            .lock()
            .unwrap()
            .entry(mailbox_id.to_owned())
            .or_default()
            .clone()
    }

    /// The marks of conversation entries that hold an email, for the conversations.
    pub fn entry_marks(&self) -> Arc<EmailMarks> {
        Arc::new(EmailMarks::new(self.store.clone(), self.clock.clone()))
    }

    /// Handle an email message of a device. `false` means it is not one.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        match envelope.kind.as_str() {
            "email.mailboxes.list"
            | "email.mailbox.set"
            | "email.mailbox.remove"
            | "email.sign_in.try" => self.handle_mailboxes(actor, envelope).await,
            "background_model.get" | "background_model.set" | "background_model.clear" => {
                self.handle_background_model(actor, envelope).await
            }
            "email.login_code.get" => {
                let Some(message) = self.decode::<EmailLoginCodeGet>(envelope) else {
                    return Ok(true);
                };
                let login_code = self.login_code(actor, &message.email);
                self.reply(
                    actor,
                    envelope.id,
                    &EmailLoginCode {
                        email: message.email,
                        login_code,
                    },
                );
                Ok(true)
            }
            "email.get" => {
                let Some(message) = self.decode::<EmailGet>(envelope) else {
                    return Ok(true);
                };
                let email = self
                    .email_for_actor(actor, &message.email)
                    .map(|email| EmailDetails {
                        has_login_code: email.login_code.is_some(),
                        message_id_header: email.message_id_header,
                        email_id: email.email_id,
                        from_display: email.from_display,
                        from_address: email.from_address,
                        reply_address: email.reply_address,
                        reply_subject: reply::reply_subject(&email.subject),
                        mailbox_address: email.mailbox_address,
                        to_addresses: email.to_addresses,
                        subject: email.subject,
                        sent_at: email.sent_at,
                        text: email.body_text,
                        attachment_count: email.attachment_count,
                    });
                self.reply(
                    actor,
                    envelope.id,
                    &EmailEmail {
                        email_reference: message.email,
                        email,
                    },
                );
                Ok(true)
            }
            EmailReplySend::TYPE => {
                let Some(message) = self.decode::<EmailReplySend>(envelope) else {
                    return Ok(true);
                };
                let outcome = self.send_own_reply(actor, &message).await;
                self.reply(
                    actor,
                    envelope.id,
                    &EmailReplyResult {
                        notification_id: message.notification_id,
                        attempt_key: message.attempt_key,
                        outcome,
                    },
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    /// Read the body of a message. A body that does not fit is logged and the
    /// message is dropped: `None`. The log does not say why, as the reason
    /// can quote an id or a password from the body.
    fn decode<M: Message>(&self, envelope: &Envelope) -> Option<M> {
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(_) => {
                tracing::warn!("bad {}", envelope.kind);
                None
            }
        }
    }

    /// Refuse a message for a reason other than rights.
    fn refuse(
        &self,
        actor: &Actor,
        re: MessageId,
        reason: AdminRefusedReason,
        detail: Option<String>,
    ) {
        self.reply(actor, re, &AdminRefused { reason, detail });
    }

    /// Refuse a message for lack of rights.
    fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        self.reply(
            actor,
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }
}
