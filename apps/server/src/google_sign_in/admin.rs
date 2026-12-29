//! The messages of a signed-in person about their linked accounts, and of an admin about
//! the household's app. No reply carries the secret.

use std::sync::Arc;

use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::google_sign_in::{
    GoogleAccountLink, GoogleAccountLinkCancel, GoogleAccountLinkCheck, GoogleAccountUnlink,
    GoogleAccountsRead, GoogleRefused, GoogleSettings, GoogleSettingsRead, GoogleSettingsTest,
    GoogleSettingsTested, GoogleSettingsWrite, GoogleWaiting,
};
use heem_protocol::ids::PersonId;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId};

use super::{CLIENT_SECRET, Checked, GoogleSignIn, google};
use crate::admin::permit::admin_only;

impl GoogleSignIn {
    /// Handle a message of a signed-in device. `false` means it is not one of these.
    pub async fn handle(self: &Arc<Self>, actor: &Actor, envelope: &Envelope) -> bool {
        if envelope.kind.starts_with("google_accounts.") {
            // A household device has no person, and so nobody's accounts.
            match &actor.person {
                Some(person) => self.handle_accounts(actor, person, envelope).await,
                None => {
                    self.deny(actor, envelope.id, "only a person has Google accounts here");
                    true
                }
            }
        } else if envelope.kind.starts_with("google_sign_in.") {
            if admin_only(actor) {
                self.handle_settings(actor, envelope).await
            } else {
                self.deny(actor, envelope.id, "only an admin may set up Google");
                true
            }
        } else {
            false
        }
    }

    async fn handle_accounts(
        self: &Arc<Self>,
        actor: &Actor,
        person: &PersonId,
        envelope: &Envelope,
    ) -> bool {
        let re = envelope.id;
        match envelope.kind.as_str() {
            GoogleAccountsRead::TYPE => self.answer(actor, re, self.accounts(person)),
            GoogleAccountLink::TYPE => match self.start(Some(person.clone())).await {
                Ok(code) => self.reply(actor, re, &code),
                Err(reason) => self.reply(actor, re, &GoogleRefused { reason }),
            },
            GoogleAccountLinkCheck::TYPE => {
                if let Some(message) = decode::<GoogleAccountLinkCheck>(envelope) {
                    // Apart from the connection, which must read a cancel while Google is
                    // asked.
                    let (service, actor, person) = (self.clone(), actor.clone(), person.clone());
                    tokio::spawn(async move {
                        let token = &message.attempt_token;
                        match service.check_link(&actor.device, &person, token).await {
                            Checked::Waiting => service.reply(&actor, re, &GoogleWaiting {}),
                            Checked::Done(accounts) => service.reply(&actor, re, &accounts),
                            Checked::Refused(reason) => {
                                service.reply(&actor, re, &GoogleRefused { reason });
                            }
                        }
                    });
                }
            }
            GoogleAccountLinkCancel::TYPE => {
                if let Some(message) = decode::<GoogleAccountLinkCancel>(envelope) {
                    self.end(&message.attempt_token, Some(person));
                }
            }
            GoogleAccountUnlink::TYPE => {
                if let Some(message) = decode::<GoogleAccountUnlink>(envelope) {
                    let unlinked = self.store.unlink(person, &message.google_account_id);
                    self.answer(actor, re, unlinked.and_then(|()| self.accounts(person)));
                }
            }
            _ => return false,
        }
        true
    }

    async fn handle_settings(&self, actor: &Actor, envelope: &Envelope) -> bool {
        let re = envelope.id;
        match envelope.kind.as_str() {
            GoogleSettingsRead::TYPE => self.answer(actor, re, self.settings()),
            GoogleSettingsWrite::TYPE => {
                if let Some(message) = decode(envelope) {
                    self.answer(actor, re, self.write(message));
                }
            }
            GoogleSettingsTest::TYPE => self.reply(actor, re, &self.test().await),
            _ => return false,
        }
        true
    }

    fn settings(&self) -> Result<GoogleSettings, PortError> {
        Ok(GoogleSettings {
            client_id: self.store.client_id()?,
            has_client_secret: self.vault.get(CLIENT_SECRET).is_some(),
        })
    }

    fn write(&self, message: GoogleSettingsWrite) -> Result<GoogleSettings, PortError> {
        let typed = |text: Option<String>| {
            text.map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        let kept = |error: crate::vault::VaultError| PortError::other(error.to_string());
        let client_id = typed(message.client_id);
        match &client_id {
            Some(client_id) if !client_id.ends_with(".apps.googleusercontent.com") => {
                return Err(PortError::refused(
                    "a client ID of Google ends in .apps.googleusercontent.com",
                ));
            }
            Some(_) => match typed(message.client_secret) {
                Some(secret) => self.vault.set(CLIENT_SECRET, &secret).map_err(kept)?,
                None if self.vault.get(CLIENT_SECRET).is_none() => {
                    return Err(PortError::refused("Google needs the client secret too"));
                }
                None => {}
            },
            None => {
                self.vault.remove(CLIENT_SECRET).map_err(kept)?;
            }
        }
        self.store.set_client_id(client_id.as_deref())?;
        // Nobody goes on with what an app was asked that is not in use any more.
        self.attempts.lock().unwrap().clear();
        self.settings()
    }

    /// Google tells about the id when it is asked for a code, which nobody types. Whether
    /// the secret is right shows only at the first sign-in.
    async fn test(&self) -> GoogleSettingsTested {
        let outcome = match self.app() {
            Ok(Some(app)) => google::device_code(&self.http, &self.base_url, &app.client_id)
                .await
                .map(|_| ()),
            Ok(None) => Err(PortError::refused("Google is not set up yet")),
            Err(error) => Err(error),
        };
        GoogleSettingsTested {
            works: outcome.is_ok(),
            detail: match outcome {
                Ok(()) => "Google knows this client ID".to_owned(),
                Err(error) => error.message,
            },
        }
    }

    /// Send the answer, or why there is none.
    fn answer<M: Message>(&self, actor: &Actor, re: MessageId, outcome: Result<M, PortError>) {
        match outcome {
            Ok(message) => self.reply(actor, re, &message),
            Err(error) => self.reply(
                actor,
                re,
                &AdminRefused {
                    reason: if error.kind == PortErrorKind::Refused {
                        AdminRefusedReason::InvalidValue
                    } else {
                        AdminRefusedReason::ServiceFailed
                    },
                    detail: Some(error.message),
                },
            ),
        }
    }

    fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        let reason = reason.to_owned();
        self.reply(actor, re, &PermissionDenied { reason });
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }
}

/// Read the body of a message. A body that does not fit is logged and dropped.
fn decode<M: Message>(envelope: &Envelope) -> Option<M> {
    match envelope.decode::<M>()? {
        Ok(message) => Some(message),
        Err(error) => {
            tracing::warn!("bad {}: {error}", envelope.kind);
            None
        }
    }
}
