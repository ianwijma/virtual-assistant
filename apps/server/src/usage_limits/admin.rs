//! The admin's messages about usage limits. Admins only. No reply carries the key.

use std::sync::Arc;

use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::usage_limits::{
    UsageLimitsRead, UsageLimitsSettingsWrite, UsageLimitsState, UsageService,
};
use heem_protocol::{Envelope, Message, MessageId};

use super::{CARTESIA_ADMIN_KEY, UsageLimitsService};
use crate::admin::permit::admin_only;

impl UsageLimitsService {
    /// Handle a message of the admin panel. `false` means it is not one of these.
    pub fn handle(self: &Arc<Self>, actor: &Actor, envelope: &Envelope) -> bool {
        let is_write = match envelope.kind.as_str() {
            UsageLimitsRead::TYPE => false,
            UsageLimitsSettingsWrite::TYPE => true,
            _ => return false,
        };
        let re = envelope.id;
        if !admin_only(actor) {
            let reason = "only an admin may see the usage limits".to_owned();
            self.reply(actor, re, &PermissionDenied { reason });
            return true;
        }
        let state = if is_write {
            match envelope.decode::<UsageLimitsSettingsWrite>() {
                Some(Ok(message)) => self.write(message),
                Some(Err(error)) => {
                    tracing::warn!("bad {}: {error}", envelope.kind);
                    return true;
                }
                None => return true,
            }
        } else {
            self.read()
        };
        match state {
            Ok(state) => self.reply(actor, re, &state),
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
        true
    }

    /// What is known now. Old answers are asked again meanwhile, and the state says so.
    fn read(self: &Arc<Self>) -> Result<UsageLimitsState, PortError> {
        let mut state = self.state()?;
        if self.is_stale() && !state.is_asking {
            self.ask_soon();
            state.is_asking = true;
        }
        Ok(state)
    }

    /// Check the settings, and store them.
    fn write(
        self: &Arc<Self>,
        message: UsageLimitsSettingsWrite,
    ) -> Result<UsageLimitsState, PortError> {
        if message
            .warn_at_percent
            .is_some_and(|percent| !(1..=99).contains(&percent))
        {
            return Err(PortError::refused(
                "the warning comes at a percentage from 1 to 99",
            ));
        }
        for warning in &message.balance_warnings {
            if !matches!(
                warning.service_name,
                UsageService::Cartesia | UsageService::Deepgram
            ) {
                return Err(PortError::refused(
                    "only Cartesia and Deepgram tell what is left",
                ));
            }
            if !warning.warn_below_amount.is_finite() || warning.warn_below_amount <= 0.0 {
                return Err(PortError::refused("the amount must be more than 0"));
            }
        }
        if let Some(key) = message.cartesia_admin_key.as_deref().map(str::trim) {
            let kept = if key.is_empty() {
                self.vault.remove(CARTESIA_ADMIN_KEY).map(|_| ())
            } else {
                self.vault.set(CARTESIA_ADMIN_KEY, key)
            };
            kept.map_err(|error| PortError::other(error.to_string()))?;
        }
        self.store
            .save_settings(message.warn_at_percent, &message.balance_warnings)?;
        // Asked again now: a new key tells more, and a new amount may warn at once.
        self.ask_soon();
        let mut state = self.state()?;
        state.is_asking = true;
        Ok(state)
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }
}
