//! The admin panel's messages. `connection` hands every message of a signed-in
//! device to [`Admin::handle`]; each area adds its arm and its own file.

mod about_you;
mod assistants;
mod clipboard;
mod codes;
mod devices;
mod favourites;
mod feedback;
mod lists;
mod models;
mod modules;
mod people;
pub mod permit;
pub mod photos;
mod providers;
mod quick_link;
mod rooms;
mod settings;
mod setup_speech;
mod speech;
#[cfg(test)]
mod testing;
mod timers;
mod vault;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_protocol::admin::{AdminRefused, AdminRefusedReason, ListedVoice};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use tokio::sync::Semaphore;

use crate::about_you::AboutPeople;
use crate::access_log::AccessLog;
use crate::assistants::AssistantStore;
use crate::clipboard::ClipboardService;
use crate::connection::Registry;
use crate::conversation::AiProviders;
use crate::db::Database;
use crate::feedback::FeedbackService;
use crate::identity::Identity;
use crate::lists::{ListService, SqliteListStore};
use crate::notifications::NotificationService;
use crate::pairing::{DeviceInvites, SignInCodes};
use crate::settings::SettingsService;
use crate::summoning::Summoner;
use crate::timers::TimerService;
use crate::vault::Vault;
use crate::vendor_tools::VendorTools;
use crate::voice::{CloudVoices, MakeWriter, real_writers};
pub use quick_link::AcceptedLink;
pub use speech::{ParakeetEngine, SpeechEngines, VoiceLoader};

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
    /// The names of the modules the server knows.
    pub module_names: Vec<String>,
    /// The AI providers the tests call, shared with the conversations.
    pub providers: AiProviders,
    /// Where an admin's read or change of another person's things is noted.
    pub access_log: AccessLog,
    /// The providers whose last test failed. Kept in memory and forgotten on
    /// restart.
    failing_providers: Mutex<HashSet<String>>,
    /// The engines the speech tests run through, once the server gives them.
    speech_engines: Mutex<Option<SpeechEngines>>,
    /// The voices an admin can choose, once the server gives them. Kept in
    /// memory and forgotten on restart.
    voices: Mutex<Vec<ListedVoice>>,
    /// The voices of the cloud companies with a key in the vault.
    cloud_voices: Arc<CloudVoices>,
    /// The lists, read for the admin. A handle on the same tables the list
    /// service uses; built here from the database and the clock.
    list_store: SqliteListStore,
    /// What the assistants know about each person.
    about_people: AboutPeople,
    /// The timer service, set once it is built. Until then the timers read is
    /// refused.
    timers: OnceLock<Arc<TimerService>>,
    /// The clipboard service, set once it is built.
    clipboard: OnceLock<Arc<ClipboardService>>,
    /// The list service, set once it is built. It takes back the notices of the lists
    /// of a person who is removed.
    lists: OnceLock<Arc<ListService>>,
    /// The vendor tools, set once they are built. Until then Claude Code and
    /// Codex count as not set up.
    vendor_tools: OnceLock<Arc<VendorTools>>,
    /// The notifications, set once they are built. A removed person's requests go from them.
    notifications: OnceLock<Arc<NotificationService>>,
    /// Knows who speaks on each device, set once it is built.
    summoner: OnceLock<Arc<Mutex<Summoner>>>,
    /// Loads a voice that is not saved yet, for a voice test.
    voice_loader: Mutex<Option<VoiceLoader>>,
    /// Held by the test that listens to an admin: one at a time.
    speech_tests: Arc<Semaphore>,
    /// Makes the writer of the cloud company that a speech test goes to.
    make_writer: Mutex<MakeWriter>,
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
        module_names: Vec<String>,
        providers: AiProviders,
        access_log: AccessLog,
    ) -> Self {
        Self {
            identity,
            registry,
            assistants,
            settings,
            providers,
            access_log,
            failing_providers: Mutex::new(HashSet::new()),
            speech_engines: Mutex::new(None),
            voices: Mutex::new(Vec::new()),
            cloud_voices: CloudVoices::new(vault.clone()),
            list_store: SqliteListStore::new(database.clone(), clock.clone()),
            about_people: AboutPeople::new(database.clone(), clock.clone()),
            timers: OnceLock::new(),
            clipboard: OnceLock::new(),
            lists: OnceLock::new(),
            vendor_tools: OnceLock::new(),
            notifications: OnceLock::new(),
            summoner: OnceLock::new(),
            voice_loader: Mutex::new(None),
            speech_tests: Arc::new(Semaphore::new(1)),
            make_writer: Mutex::new(real_writers()),
            vault,
            feedback,
            sign_in_codes,
            device_invites,
            database,
            clock,
            data_dir,
            module_names,
            ids: Mutex::new(MessageIds::new()),
        }
    }

    /// Give the admin the timer service. Only the first call counts.
    pub fn set_timers(&self, timers: Arc<TimerService>) {
        let _ = self.timers.set(timers);
    }

    /// Give the admin the clipboard service. Only the first call counts.
    pub fn set_clipboard(&self, clipboard: Arc<ClipboardService>) {
        let _ = self.clipboard.set(clipboard);
    }

    /// Give the admin the notifications. Only the first call counts.
    pub fn set_notifications(&self, notifications: Arc<NotificationService>) {
        let _ = self.notifications.set(notifications);
    }

    /// Give the admin the list service. Only the first call counts.
    pub fn set_lists(&self, lists: Arc<ListService>) {
        let _ = self.lists.set(lists);
    }

    /// Give the admin the summoner. Only the first call counts.
    pub fn set_summoner(&self, summoner: Arc<Mutex<Summoner>>) {
        let _ = self.summoner.set(summoner);
    }

    /// Give the admin the vendor tools. Only the first call counts.
    pub fn set_vendor_tools(&self, vendor_tools: Arc<VendorTools>) {
        let _ = self.vendor_tools.set(vendor_tools);
    }

    /// Handle an admin message. `false` means it is not one.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        match envelope.kind.as_str() {
            "assistants.list" | "assistants.get" | "assistants.create" | "assistants.change"
            | "assistants.remove" | "assistants.assign" => self.handle_assistants(actor, envelope),
            "ai_providers.list" | "ai_providers.test" | "ai_providers.list_models" => {
                self.handle_providers(actor, envelope).await
            }
            "speech.list_voices"
            | "speech.test_voice"
            | "speech.test_transcription"
            | "speech.test_wake_word"
            | "speech.try_wake_phrase" => self.handle_speech(actor, envelope).await,
            "favourites.list" | "favourites.add" | "favourites.remove" => {
                self.handle_favourites(actor, envelope)
            }
            "about_you.read"
            | "about_you.save_details"
            | "about_you.add_fact"
            | "about_you.change_fact"
            | "about_you.remove_fact" => self.handle_about_you(actor, envelope),
            "setup.speech" => self.handle_setup_speech(actor, envelope).await,
            "modules.list" => self.handle_modules(actor, envelope),
            "vault.list_names" | "vault.set" | "vault.remove" => self.handle_vault(actor, envelope),
            "settings.read" | "settings.write" => self.handle_settings(actor, envelope).await,
            "feedback.list"
            | "feedback.find_report"
            | "feedback.preview"
            | "feedback.send"
            | "feedback.add_pictures"
            | "feedback.leave_pictures_out"
            | "feedback.set_token"
            | "feedback.read_token"
            | "feedback.remove_token"
            | "feedback.mark_reported"
            | "feedback.edit_text"
            | "feedback.read_picture"
            | "feedback.set_picture_removed"
            | "feedback.remove_attachment"
            | "feedback.restore_attachment"
            | "feedback.remove_logs"
            | "feedback.restore_logs" => self.handle_feedback(actor, envelope).await,
            "people.get"
            | "people.list_removed"
            | "people.set_role"
            | "people.set_name"
            | "people.remove"
            | "people.restore" => self.handle_people(actor, envelope),
            "devices.list"
            | "devices.get"
            | "devices.rename"
            | "devices.set_room"
            | "devices.invite_list" => self.handle_devices(actor, envelope),
            "rooms.list" | "rooms.rename" | "rooms.remove" => self.handle_rooms(actor, envelope),
            "signin.code_issue" | "signin.code_for_device" => self.handle_codes(actor, envelope),
            "admin_link.create" => self.handle_quick_link(actor, envelope),
            "admin_link.read" => self.handle_read_link(actor, envelope),
            "timers.household_read" => self.handle_timers(actor, envelope),
            "lists.household_read" | "lists.household_names_read" => {
                self.handle_lists(actor, envelope)
            }
            "clipboard.retention_read" | "clipboard.retention_write" => {
                self.handle_clipboard(actor, envelope)
            }
            _ => Ok(false),
        }
    }

    /// The next id for a message the server sends on its own.
    fn next_id(&self) -> MessageId {
        self.ids.lock().unwrap().next()
    }

    /// Send a reply to the device that asked.
    pub fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    /// Read the body of an admin message. A body that does not fit is logged and
    /// the message is dropped: `None`.
    fn decode<M: Message>(&self, envelope: &Envelope) -> Option<M> {
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(error) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                None
            }
        }
    }

    /// Refuse a message for a reason other than rights.
    pub fn refuse(
        &self,
        actor: &Actor,
        re: MessageId,
        reason: AdminRefusedReason,
        detail: Option<String>,
    ) {
        self.reply(actor, re, &AdminRefused { reason, detail });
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
