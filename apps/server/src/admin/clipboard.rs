//! The admin's read and change of how much copy history the household keeps.
//! Admins only. The history itself is never read here.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::clipboard::{ClipboardRetentionRead, ClipboardRetentionWrite};

use super::Admin;
use super::permit::admin_only;

impl Admin {
    pub(super) fn handle_clipboard(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(
                actor,
                envelope.id,
                "only an admin may set the clipboard history",
            );
            return Ok(true);
        }
        let Some(service) = self.clipboard.get() else {
            self.refuse(
                actor,
                envelope.id,
                AdminRefusedReason::ServiceFailed,
                Some("the clipboard is not running".to_string()),
            );
            return Ok(true);
        };
        let retention = if envelope.kind == "clipboard.retention_write" {
            let Some(write) = self.decode::<ClipboardRetentionWrite>(envelope) else {
                return Ok(true);
            };
            service.retention_write(write)
        } else {
            if self.decode::<ClipboardRetentionRead>(envelope).is_none() {
                return Ok(true);
            }
            service.retention_read()
        };
        match retention {
            Ok(retention) => self.reply(actor, envelope.id, &retention),
            Err(error) => {
                tracing::warn!("the clipboard retention failed: {error}");
                self.refuse(
                    actor,
                    envelope.id,
                    AdminRefusedReason::ServiceFailed,
                    Some("the clipboard history setting failed".to_string()),
                );
            }
        }
        Ok(true)
    }
}
