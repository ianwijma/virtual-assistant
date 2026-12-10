//! The admin panel's messages. `connection` hands every message of a signed-in
//! device to [`Admin::handle`]; each area adds its arm and its own file.

pub mod permit;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

use crate::assistants::AssistantStore;
use crate::connection::Registry;
use crate::db::Database;
use crate::feedback::FeedbackService;
use crate::identity::Identity;
use crate::pairing::{DeviceInvites, SignInCodes};
use crate::settings::SettingsService;
use crate::vault::Vault;

/// What the admin handlers need. Each area adds a field only for a service
/// that is not here yet.
pub struct Admin {
    /// People, devices and the household's name.
    pub identity: Identity,
    /// The live connections, where replies are sent.
    pub registry: Arc<Registry>,
    /// The assistants.
    pub assistants: Arc<AssistantStore>,
    /// Saves settings and undoes changes.
    pub settings: Arc<SettingsService>,
    /// The server's secrets.
    pub vault: Vault,
    /// Bug reports and suggestions.
    pub feedback: Arc<FeedbackService>,
    /// The sign-in codes that were sent.
    pub sign_in_codes: Arc<SignInCodes>,
    /// The invite codes for household devices.
    pub device_invites: DeviceInvites,
    /// The database.
    pub database: Database,
    /// The time.
    pub clock: Arc<dyn Clock>,
    /// The folder that holds the database, the vault and uploaded files.
    pub data_dir: PathBuf,
    ids: Mutex<MessageIds>,
}

impl Admin {
    /// The admin handlers over the services they use.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        identity: Identity,
        registry: Arc<Registry>,
        assistants: Arc<AssistantStore>,
        settings: Arc<SettingsService>,
        vault: Vault,
        feedback: Arc<FeedbackService>,
        sign_in_codes: Arc<SignInCodes>,
        device_invites: DeviceInvites,
        database: Database,
        clock: Arc<dyn Clock>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            identity,
            registry,
            assistants,
            settings,
            vault,
            feedback,
            sign_in_codes,
            device_invites,
            database,
            clock,
            data_dir,
            ids: Mutex::new(MessageIds::new()),
        }
    }

    /// Handle an admin message. `false` means it is not one.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        let _ = actor;
        // Each area adds an arm; until then the match has only the default.
        #[allow(clippy::match_single_binding)]
        match envelope.kind.as_str() {
            // assistants
            // ai_providers
            // speech
            // setup.speech
            // modules
            // vault
            // settings
            // feedback
            // people
            // devices
            // rooms
            // signin codes
            // admin_link
            _ => Ok(false),
        }
    }

    /// Send a reply to the device that asked.
    pub fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    /// Refuse a message for lack of rights.
    pub fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        self.reply(
            actor,
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }
}
