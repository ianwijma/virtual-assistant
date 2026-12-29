//! The admin's messages about mailboxes. Admins only. No reply carries a password.

use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::email::{
    EmailMailboxRemove, EmailMailboxSet, EmailMailboxes, EmailMailboxesList,
    EmailNotificationLevel, EmailSignInOutcome, EmailSignInTried, EmailSignInTry, MailboxOwner,
    MailboxSettings,
};
use tokio::time::timeout;

use super::send::{self, SendFailure};
use super::{EmailService, app_password_name, watch};
use crate::admin::permit::admin_only;
use crate::identity::secrets::new_id;

/// How many days a new mailbox keeps its emails.
const DEFAULT_KEPT_FOR_DAYS: u32 = 7;

/// How long trying a sign-in may take. An admin looks at a waiting button.
const TRY_LIMIT: Duration = Duration::from_secs(20);

/// Sign in to both servers of a mailbox at the same time, and out again.
async fn try_sign_in(message: EmailSignInTry) -> EmailSignInOutcome {
    let mailbox = MailboxSettings {
        mailbox_id: String::new(),
        owner: MailboxOwner::Household,
        email_address: message.login_name.clone(),
        imap_host: message.imap_host,
        imap_port: message.imap_port,
        imap_security: message.imap_security,
        smtp_host: message.smtp_host,
        smtp_port: message.smtp_port,
        smtp_security: message.smtp_security,
        login_name: message.login_name,
        notification_level: EmailNotificationLevel::Least,
        kept_for_days: DEFAULT_KEPT_FOR_DAYS,
        has_app_password: true,
    };
    let password = message.app_password.as_str();
    let read = async {
        match watch::sign_in(&mailbox, password).await {
            Ok(session) => {
                watch::sign_out(session);
                EmailSignInOutcome::Works
            }
            Err(error) if error.message == watch::LOGIN_REFUSED => EmailSignInOutcome::Refused,
            Err(_) => EmailSignInOutcome::Unreachable,
        }
    };
    let send = async {
        match send::try_sign_in(&mailbox, password).await {
            Ok(()) => EmailSignInOutcome::Works,
            Err(SendFailure::SignInRefused) => EmailSignInOutcome::Refused,
            Err(_) => EmailSignInOutcome::Unreachable,
        }
    };
    let Ok(outcomes) = timeout(TRY_LIMIT, async { tokio::join!(read, send) }).await else {
        return EmailSignInOutcome::Unreachable;
    };
    match outcomes {
        (EmailSignInOutcome::Works, EmailSignInOutcome::Works) => EmailSignInOutcome::Works,
        (EmailSignInOutcome::Refused, _) | (_, EmailSignInOutcome::Refused) => {
            EmailSignInOutcome::Refused
        }
        _ => EmailSignInOutcome::Unreachable,
    }
}

impl EmailService {
    pub(super) async fn handle_mailboxes(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may set up a mailbox");
            return Ok(true);
        }
        let re = envelope.id;
        let result = match envelope.kind.as_str() {
            "email.mailboxes.list" => {
                if self.decode::<EmailMailboxesList>(envelope).is_none() {
                    return Ok(true);
                }
                Ok(())
            }
            "email.mailbox.set" => match self.decode::<EmailMailboxSet>(envelope) {
                Some(message) => self.set_mailbox(message).await,
                None => return Ok(true),
            },
            "email.sign_in.try" => {
                if let Some(message) = self.decode::<EmailSignInTry>(envelope) {
                    let outcome = try_sign_in(message).await;
                    self.reply(actor, re, &EmailSignInTried { outcome });
                }
                return Ok(true);
            }
            "email.mailbox.remove" => match self.decode::<EmailMailboxRemove>(envelope) {
                Some(message) => self.remove_mailbox(&message.mailbox_id).await,
                None => return Ok(true),
            },
            _ => return Ok(false),
        };
        match result.and_then(|()| self.mailboxes()) {
            Ok(mailboxes) => self.reply(actor, re, &EmailMailboxes { mailboxes }),
            Err(Refusal { reason, detail }) => self.refuse(actor, re, reason, detail),
        }
        Ok(true)
    }

    /// Every mailbox, with whether its password is stored.
    fn mailboxes(&self) -> Result<Vec<MailboxSettings>, Refusal> {
        let stored = self.store.mailboxes().map_err(Refusal::failed)?;
        Ok(stored
            .into_iter()
            .map(|stored| {
                let mut mailbox = stored.settings;
                mailbox.has_app_password = self
                    .vault
                    .get(&app_password_name(&mailbox.mailbox_id, stored.generation))
                    .is_some();
                mailbox
            })
            .collect())
    }

    async fn set_mailbox(&self, message: EmailMailboxSet) -> Result<(), Refusal> {
        let blank = |text: &str| text.trim().is_empty();
        if blank(&message.email_address)
            || blank(&message.imap_host)
            || blank(&message.smtp_host)
            || blank(&message.login_name)
            || message.imap_port == 0
            || message.smtp_port == 0
            || message.kept_for_days == Some(0)
            || message.app_password.as_deref().is_some_and(blank)
        {
            return Err(Refusal::reason(AdminRefusedReason::InvalidValue));
        }
        if let MailboxOwner::Person { person_id } = &message.owner
            && !self
                .store
                .person_exists(person_id)
                .map_err(Refusal::failed)?
        {
            return Err(Refusal::reason(AdminRefusedReason::NotFound));
        }
        let is_new = message.mailbox_id.is_none();
        // Another owner or another account is another mailbox: the old one's
        // emails and place in the inbox must not carry over, and the old
        // password is not for the new account.
        let mut replaced = false;
        let mut old_generation = 1;
        let mut kept_for_days = message.kept_for_days.unwrap_or(DEFAULT_KEPT_FOR_DAYS);
        let mailbox_id = message.mailbox_id.clone().unwrap_or_else(new_id);
        // Nothing else changes, publishes or sends for this mailbox while it is
        // edited, from the first read to the commit.
        let lock = self.mailbox_lock(&mailbox_id);
        let _editing = lock.write().await;
        let mailbox_id = match &message.mailbox_id {
            Some(mailbox_id) => {
                let Some(old) = self.store.mailbox(mailbox_id).map_err(Refusal::failed)? else {
                    return Err(Refusal::reason(AdminRefusedReason::NotFound));
                };
                old_generation = old.generation;
                let old = old.settings;
                replaced = old.owner != message.owner
                    || old.email_address != message.email_address
                    || old.imap_host != message.imap_host
                    || old.login_name != message.login_name;
                kept_for_days = message.kept_for_days.unwrap_or(old.kept_for_days);
                mailbox_id.clone()
            }
            None => mailbox_id,
        };
        // A replacement keeps its password under the next generation's name,
        // written before anything else changes.
        let generation = if replaced {
            old_generation + 1
        } else {
            old_generation
        };
        let password_name = app_password_name(&mailbox_id, generation);
        if (is_new || replaced) && message.app_password.is_none() {
            return Err(Refusal::reason(AdminRefusedReason::InvalidValue));
        }
        if let Some(app_password) = &message.app_password {
            self.vault
                .set(&password_name, app_password)
                .map_err(Refusal::failed)?;
        }
        let mailbox = MailboxSettings {
            mailbox_id,
            owner: message.owner,
            email_address: message.email_address,
            imap_host: message.imap_host,
            imap_port: message.imap_port,
            imap_security: message.imap_security,
            smtp_host: message.smtp_host,
            smtp_port: message.smtp_port,
            smtp_security: message.smtp_security,
            login_name: message.login_name,
            notification_level: message.notification_level,
            kept_for_days,
            has_app_password: true,
        };
        let saved = if replaced {
            // The notifications of the emails it deletes are noted to remove.
            self.store
                .replace_mailbox(&mailbox, old_generation)
                .map(|removed| removed.is_some())
        } else {
            self.store
                .save_mailbox(&mailbox, self.clock.now(), old_generation)
        };
        // A mailbox that changed since it was read is refused, not overwritten.
        let saved = match saved {
            Ok(true) => Ok(()),
            Ok(false) => Err("the mailbox was changed meanwhile".to_owned()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = saved {
            if is_new || replaced {
                // Nothing keeps the password of a mailbox that was not saved.
                let _ = self.vault.remove(&password_name);
            }
            return Err(Refusal::failed(error));
        }
        if let Err(error) = self.remove_notifications() {
            // The watch tries again on its next round.
            tracing::warn!("cannot remove the notifications of deleted emails: {error:?}");
        }
        if replaced
            && let Err(error) = self
                .vault
                .remove(&app_password_name(&mailbox.mailbox_id, old_generation))
        {
            tracing::warn!("cannot remove the old app password: {error}");
        }
        Ok(())
    }

    async fn remove_mailbox(&self, mailbox_id: &str) -> Result<(), Refusal> {
        let lock = self.mailbox_lock(mailbox_id);
        let _editing = lock.write().await;
        let Some(old) = self.store.mailbox(mailbox_id).map_err(Refusal::failed)? else {
            return Err(Refusal::reason(AdminRefusedReason::NotFound));
        };
        if self
            .store
            .remove_mailbox(mailbox_id)
            .map_err(Refusal::failed)?
            .is_none()
        {
            return Err(Refusal::reason(AdminRefusedReason::NotFound));
        }
        if let Err(error) = self.remove_notifications() {
            // The watch tries again on its next round.
            tracing::warn!("cannot remove the notifications of deleted emails: {error:?}");
        }
        self.vault
            .remove(&app_password_name(mailbox_id, old.generation))
            .map_err(Refusal::failed)?;
        Ok(())
    }
}

/// Why an admin message was refused.
struct Refusal {
    reason: AdminRefusedReason,
    detail: Option<String>,
}

impl Refusal {
    fn reason(reason: AdminRefusedReason) -> Self {
        Self {
            reason,
            detail: None,
        }
    }

    fn failed(error: impl std::fmt::Display) -> Self {
        Self {
            reason: AdminRefusedReason::ServiceFailed,
            detail: Some(error.to_string()),
        }
    }
}
