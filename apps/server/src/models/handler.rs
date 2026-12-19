//! The `models.*` messages. Only an admin may send them.

use std::sync::Arc;

use heem_core::ports::permission::{Actor, Role};
use heem_protocol::models::{ModelsDownload, ModelsList, ModelsStates};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message};

use super::Models;
use crate::connection::ConnectionId;

impl Models {
    /// Handle a `models.*` message. `false` means it is not one. `connection`
    /// is the connection the message came in on: the replies and the progress
    /// go to it.
    pub fn handle(
        self: &Arc<Self>,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> bool {
        match envelope.kind.as_str() {
            ModelsList::TYPE => {
                if !self.admin_message::<ModelsList>(actor, connection, envelope) {
                    return true;
                }
                // A panel that was opened while a download runs hears about it.
                self.watch_run(connection);
                self.reply_states(connection, envelope);
            }
            ModelsDownload::TYPE => {
                if !self.admin_message::<ModelsDownload>(actor, connection, envelope) {
                    return true;
                }
                let started = self.begin_run(connection);
                self.reply_states(connection, envelope);
                if started {
                    let this = Arc::clone(self);
                    tokio::spawn(async move { this.run_download().await });
                }
            }
            _ => return false,
        }
        true
    }

    /// Check that an admin sent a well-formed message of this kind. A member
    /// is told the message is not theirs to send; a body that does not fit is
    /// logged and dropped.
    fn admin_message<M: Message>(
        &self,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> bool {
        if actor.role != Some(Role::Admin) {
            self.reply(
                connection,
                envelope,
                &PermissionDenied {
                    reason: "only an admin may manage the speech models".to_string(),
                },
            );
            return false;
        }
        match envelope.decode::<M>() {
            Some(Ok(_)) => true,
            Some(Err(error)) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                false
            }
            None => false,
        }
    }

    fn reply_states(&self, connection: ConnectionId, envelope: &Envelope) {
        let models = self.states();
        self.reply(connection, envelope, &ModelsStates { models });
    }

    /// Answer a request on the connection it came in on.
    fn reply<M: Message>(&self, connection: ConnectionId, request: &Envelope, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(reply) = Envelope::reply(id, request.id, message) {
            self.registry.send_to_connection(connection, reply);
        }
    }
}
