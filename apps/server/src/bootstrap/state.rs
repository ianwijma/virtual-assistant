//! What every request handler can reach.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};

use heem_core::approvals::SettledApproval;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::PermissionCheck;
use heem_core::settings::{CHAT_HISTORY_ADVANCED_MODE, SettingOwner};
use heem_modules::about_person::tools as about_person_tools;
use heem_modules::clipboard::tools as clipboard_tools;
use heem_modules::device::tools as device_tools;
use heem_modules::feedback::feedback_tools;
use heem_modules::help::tools as help_tools;
use heem_modules::lists::tools as list_tools;
use heem_modules::live_information::tools as live_information_tools;
use heem_modules::media::tools as media_tools;
use heem_modules::notifications::tools as notification_tools;
use heem_modules::timers::tools as timer_tools;
use heem_modules::{Gateway, base_tools};
use heem_voice::wake::WakeSensitivity;

use tokio::sync::mpsc::UnboundedReceiver;

use super::addresses::SharedAddressWatch;
use super::approvals::{
    ApprovalReminders, ConversationApprovalTurns, NotificationApprovalItems, TurnApprovalAsker,
};
use super::device_control::RegistryDeviceCommands;
use super::notifications::{
    HouseholdCalendar, RegistryDeviceSender, TableDirectory, household_way_of_talking,
};
use super::panel_pages::RegistryPanelPages;
use super::speech::models_dir;
use super::spoken_notifications::VoiceSpeechPath;
use super::voice::{build_summoner, default_wake_sensitivity};
use super::voice_session::VoiceWiring;
use super::{ServerConfig, StartError};
use crate::a2ui::CardService;
use crate::about_you::AboutPeople;
use crate::access_log::AccessLog;
use crate::admin::Admin;
use crate::admin_logs::AdminLogs;
use crate::approvals::ApprovalService;
use crate::assistants::AssistantStore;
use crate::clipboard::{ClipboardEventLog, ClipboardService, SqliteClipboardStore};
use crate::connection::{ConfirmationCodes, Registry};
use crate::conversation::{AiProviders, Conversations};
use crate::db::Database;
use crate::db::event_log::SqliteEventLog;
use crate::digest_email::DigestService;
use crate::email::{BackgroundModels, EmailService, email_tools};
use crate::enrolment::speaker::{SpeakerReports, TurnSpeakers};
use crate::enrolment::{DatabaseVoiceStore, DatabaseWrongMatchLog, WrongMatchReporter};
use crate::feedback::{FeedbackService, GitHubIssues, LiveReportAttachments};
use crate::figures::FigureCatalog;
use crate::google_sign_in::GoogleSignIn;
use crate::harness::instructions::DeviceElsewhere;
use crate::harness::who_talks::WhoTalks;
use crate::identity::{Identity, Permissions, SystemClock};
use crate::layouts::{LayoutService, built_in_layouts};
use crate::lists::{ListService, ListsEventLog, SqliteListStore};
use crate::live_information::LiveInformationService;
use crate::media::{MediaService, SqliteMediaSourceStore};
use crate::models::Models;
use crate::notifications::{NotificationService, SpeechPath};
use crate::pairing::addresses::CurrentAddresses;
use crate::pairing::{Announcer, DeviceInvites, SignInCodes, SignInLimits, WaitingDevices};
use crate::settings::SqliteSettingStore;
use crate::settings::{DeviceAccessOwners, SettingsService};
use crate::summoning::{SqliteSummoningLog, Summoner};
use crate::timers::{TableCopyHolders, TimerService, TimersEventLog};
use crate::update::{SqliteUpdateStateStore, UpdateService};
use crate::usage_limits::{USAGE_LIMITS_SOURCE, UsageLimitsService};
use crate::vault::Vault;
use crate::vendor_tools::VendorTools;
use crate::vendor_tools::install::HttpReleaseSource;
use crate::vendor_tools::tool_server::ToolServer;
use crate::vendor_tools::turns::ServerVendorTurns;
use crate::wallpapers::{WallpaperService, WallpapersEventLog};

/// The server's shared state. Clones share everything. Later parts add their
/// own fields here.
#[derive(Clone)]
pub struct AppState {
    /// How the server was started.
    pub config: Arc<ServerConfig>,
    /// The database.
    pub database: Database,
    /// The server's secrets.
    pub vault: Vault,
    /// The fingerprint of the server's key, as lowercase hex.
    pub server_key_fingerprint: Arc<str>,
    /// The certificate authority's certificate, in PEM.
    pub ca_certificate_pem: Arc<str>,
    /// The SHA-256 of the authority's certificate, as upper-case hex with colons.
    pub ca_certificate_fingerprint: Arc<str>,
    /// The address the HTTPS listener is bound to.
    pub https_addr: SocketAddr,
    /// The addresses the server gives its devices.
    pub server_addresses: CurrentAddresses,
    /// Signs the certificate again when the addresses change.
    pub(crate) address_watch: SharedAddressWatch,
    /// The time.
    pub clock: Arc<dyn Clock>,
    /// People, devices and the household's name.
    pub identity: Identity,
    /// Who may do what.
    pub permissions: Arc<dyn PermissionCheck>,
    /// The sign-in codes that were sent.
    pub sign_in_codes: Arc<SignInCodes>,
    /// How often codes may be asked for and tried, across connections.
    pub sign_in_limits: Arc<SignInLimits>,
    /// The admin confirmation codes and wrong tries per household device.
    pub confirmation_codes: Arc<ConfirmationCodes>,
    /// The invite codes for household devices.
    pub device_invites: DeviceInvites,
    /// The household devices that wait for approval.
    pub waiting_devices: Arc<WaitingDevices>,
    /// The live connections.
    pub connections: Arc<Registry>,
    /// The event logs, as the connections read and write them.
    pub event_log: Arc<TimersEventLog>,
    /// How far each device has read each log.
    pub positions: Arc<ClipboardEventLog<ListsEventLog>>,
    /// The histories of records that were shared after their events were written.
    pub shared_history: Arc<SqliteEventLog>,
    /// The copy history search and its retention setting.
    pub clipboard: Arc<ClipboardService>,
    /// Timers, alarms and reminders.
    pub timers: Arc<TimerService>,
    /// The watched mailboxes and their emails.
    pub email: Arc<EmailService>,
    /// What each person missed, by email once an hour or a day.
    pub digests: Arc<DigestService>,
    /// The connected music servers and YouTube key, and the stream addresses.
    pub media: Arc<MediaService>,
    /// The web search and the weather.
    pub live_information: Arc<LiveInformationService>,
    /// The lists, as the assistant's tools use them.
    pub lists: Arc<ListService>,
    /// The announcement on the home network.
    pub announcer: Announcer,
    /// Guards every privileged write (set-up, devices, invites, people, the first
    /// admin). A connection takes it, rechecks that its device is still active and
    /// still allowed, and only then writes. It is never held while sending to other
    /// connections, closing them, or sending mail, and never taken twice by one task.
    pub write_lock: Arc<tokio::sync::Mutex<()>>,
    /// The assistants.
    pub assistants: Arc<AssistantStore>,
    /// The figure packages devices fetch.
    pub figures: &'static FigureCatalog,
    /// The typed conversations.
    pub conversations: Arc<Conversations>,
    /// The cards an assistant composes.
    pub cards: Arc<CardService>,
    /// Saves settings and undoes changes.
    pub settings: Arc<SettingsService>,
    /// The admin panel's messages.
    pub admin: Arc<Admin>,
    /// The admin access log: what admins read or changed of other people's things.
    pub access_log: AccessLog,
    /// The admin logs' messages.
    pub admin_logs: Arc<AdminLogs>,
    /// The wallpaper galleries and the pictures.
    pub wallpapers: Arc<WallpaperService>,
    /// The vendors' AI tools: installing them and signing in.
    pub vendor_tools: Arc<VendorTools>,
    /// How much of the outside services is used.
    pub usage_limits: Arc<UsageLimitsService>,
    /// Signing in with Google, and the accounts people linked.
    pub google_sign_in: Arc<GoogleSignIn>,
    /// The tool server the vendor tools call our tools through. Stopped at shutdown.
    pub tool_server: Arc<ToolServer>,
    /// The turns of the assistants on a vendor's tool. Closed at shutdown.
    pub vendor_turns: Arc<ServerVendorTurns>,
    /// Updating the server program: the check, the notices and the install.
    pub update: Arc<UpdateService>,
    /// The speech models the server downloads.
    pub models: Arc<Models>,
    /// Notifications and their routing.
    pub notifications: Arc<NotificationService>,
    /// How a notification is spoken on a device. The notifications hold it weakly.
    pub speech_path: Arc<dyn SpeechPath>,
    /// The newest layout of each screen.
    pub layouts: LayoutService,
    /// The household's calendar, as notifications read it. Its zone comes from settings.
    pub notification_calendar: Arc<HouseholdCalendar>,
    /// Bug reports and suggestions.
    pub feedback: Arc<FeedbackService>,
    /// Approvals and questions from the assistants.
    pub approvals: Arc<ApprovalService>,
    /// Which item shows which approval.
    pub approval_items: Arc<NotificationApprovalItems>,
    /// The settled approvals that wait for their turn to start. Taken once by the
    /// task that starts them.
    pub approval_turn_inbox: Arc<Mutex<Option<UnboundedReceiver<SettledApproval>>>>,
    /// The kept voice recordings and voiceprints.
    pub voice_store: Arc<DatabaseVoiceStore>,
    /// The reports that someone was taken for another person.
    pub wrong_match_log: Arc<DatabaseWrongMatchLog>,
    /// Handles a device's report that its speaker was taken for the wrong person.
    pub speaker_reports: Arc<SpeakerReports>,
    /// The summoning decisions, in the `summoning_decisions` table.
    pub summoning_log: Arc<SqliteSummoningLog>,
    /// Decides whether and where an assistant answers. Time passes for it every 50 ms.
    pub summoner: Arc<Mutex<Summoner>>,
    /// How easily each device wakes. Read from the settings at start and every minute.
    pub wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    /// Starts a device's voice loop, and holds the speech engines it runs on.
    pub voice: Arc<VoiceWiring>,
}

impl AppState {
    /// The state of a server whose listeners are bound and whose files are open.
    pub async fn new(
        config: ServerConfig,
        database: Database,
        vault: Vault,
        server_key_fingerprint: &str,
        ca_certificate_pem: &str,
        ca_certificate_fingerprint: &str,
        https_addr: SocketAddr,
    ) -> Result<Self, StartError> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let identity = Identity::new(database.clone(), clock.clone());
        let sqlite_log = Arc::new(SqliteEventLog::new(
            database.clone(),
            Arc::new(identity.clone()),
            clock.clone(),
        ));
        let list_store = Arc::new(SqliteListStore::new(database.clone(), clock.clone()));
        let connections = Arc::new(Registry::new());
        let lists = Arc::new(ListService::new(list_store).with_connections(connections.clone()));
        lists.create_household_shopping()?;
        let lists_log = Arc::new(ListsEventLog::new(sqlite_log.clone(), lists.clone()));
        let clipboard_store = Arc::new(
            SqliteClipboardStore::new(database.clone(), Arc::new(identity.clone()), clock.clone())
                .with_content_dir(crate::clipboard::content_dir(&config.data_dir)),
        );
        let clipboard = Arc::new(
            ClipboardService::new(clipboard_store.clone())
                .with_connections(connections.clone())
                .with_identity(identity.clone()),
        );
        let positions = Arc::new(ClipboardEventLog::new(lists_log, clipboard_store));
        let permissions: Arc<dyn PermissionCheck> = Arc::new(Permissions);
        let notification_calendar = Arc::new(HouseholdCalendar::new());
        let directory = Arc::new(TableDirectory::new(database.clone()));
        let notifications = Arc::new(NotificationService::new(
            database.clone(),
            clock.clone(),
            directory.clone(),
            notification_calendar.clone(),
            Arc::new(RegistryDeviceSender::new(connections.clone())),
        )?);
        lists.set_notifications(notifications.clone());
        let timers = Arc::new(
            TimerService::new(
                database.clone(),
                clock.clone(),
                directory,
                notification_calendar.clone(),
                notifications.clone(),
            )?
            .with_own_copies(Arc::new(
                TableCopyHolders::new(database.clone()).with_connections(connections.clone()),
            ))
            .with_connections(connections.clone())
            .with_settler(notifications.clone())
            .with_running_items(notifications.clone()),
        );
        let ring_siblings: Arc<dyn crate::notifications::RingSiblings> = timers.clone();
        notifications.set_ring_siblings(Arc::downgrade(&ring_siblings));
        // Devices push list and timer events through this log, so they reach those tables too.
        // Gallery events are the server's own: a device may not push them.
        let event_log = Arc::new(TimersEventLog::new(
            Arc::new(WallpapersEventLog::new(positions.clone())),
            timers.clone(),
        ));
        let layouts = LayoutService::new(database.clone())?;
        layouts.publish_built_in(built_in_layouts())?;
        let github = GitHubIssues::default();
        #[cfg(debug_assertions)]
        let github = match crate::conversation::providers::test_address(
            crate::feedback::TEST_GITHUB_URL_VARIABLE,
        ) {
            Ok(Some(address)) => GitHubIssues::stand_in(
                address.trim_end_matches('/'),
                crate::conversation::providers::STAND_IN_SECRET,
            ),
            _ => github,
        };
        let feedback = Arc::new(FeedbackService::new(
            database.clone(),
            clock.clone(),
            Arc::new(LiveReportAttachments::new(
                connections.clone(),
                identity.clone(),
            )),
            notifications.clone(),
            vault.clone(),
            Arc::new(github),
            &config.data_dir,
        ));
        // A clone shares the providers put in later with the conversations.
        let providers = AiProviders::new(vault.clone());
        // The email AI is the household's model for background work. Until the
        // admin sets one, no email text goes to an AI.
        let email = Arc::new(EmailService::with_background_models(
            database.clone(),
            clock.clone(),
            vault.clone(),
            connections.clone(),
            notifications.clone(),
            Arc::new(BackgroundModels::new(
                database.clone(),
                providers.clone(),
                clock.clone(),
            )),
        ));
        let digests = Arc::new(DigestService::new(
            database.clone(),
            identity.clone(),
            notifications.clone(),
            vault.clone(),
            clock.clone(),
            notification_calendar.clone(),
        ));
        let media = Arc::new(MediaService::new(
            Arc::new(SqliteMediaSourceStore::new(database.clone())),
            vault.clone(),
            connections.clone(),
        ));
        let search_calendar = notification_calendar.clone();
        let live_information = Arc::new(LiveInformationService::new(
            database.clone(),
            vault.clone(),
            connections.clone(),
            move || search_calendar.zone_name(),
        ));
        let about_people = AboutPeople::new(database.clone(), clock.clone());
        let mut gateway = Gateway::new(permissions.clone());
        for tool in base_tools(lists.clone())
            .into_iter()
            .chain(about_person_tools(Arc::new(about_people.clone())))
            .chain(help_tools(Arc::new(RegistryPanelPages::new(
                connections.clone(),
                identity.clone(),
            ))))
            .chain(list_tools(lists.clone()))
            .chain(media_tools(media.clone()))
            .chain(live_information_tools(live_information.clone()))
            .chain(timer_tools(timers.clone()))
            .chain(email_tools(email.clone()))
            .chain(notification_tools(notifications.clone()))
            .chain(feedback_tools(feedback.clone()))
            .chain(clipboard_tools(clipboard.clone()))
            .chain(device_tools(Arc::new(RegistryDeviceCommands::new(
                connections.clone(),
            ))))
        {
            gateway.register(tool);
        }
        let cards = CardService::new(connections.clone(), database.clone(), clock.clone());
        gateway.register(cards.tool());
        gateway.register(cards.update_tool());
        for tool in &config.extra_tools {
            gateway.register(tool.clone());
        }
        let module_names = gateway.module_names();
        let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
        let gateway = Arc::new(gateway);
        let conversations = Arc::new(Conversations::new(
            database.clone(),
            clock.clone(),
            assistants.clone(),
            providers.clone(),
            gateway.clone(),
        ));
        conversations.set_calendar(notification_calendar.clone());
        let live = connections.clone();
        let home = notification_calendar.clone();
        conversations.set_device_elsewhere(Box::new(move |device| {
            // The zones are compared, not the clocks: two can agree in winter only.
            let zone_name = live.time_zone_of_device(device)?;
            let home_zone_name = home.zone_name();
            if zone_name == home_zone_name {
                return None;
            }
            Some(DeviceElsewhere {
                calendar: Arc::new(HouseholdCalendar::in_zone(&zone_name)?),
                zone_name,
                home_zone_name,
            })
        }));
        let household_values = SqliteSettingStore::new(database.clone());
        conversations.set_household_way_of_talking(Box::new(move || {
            household_way_of_talking(&household_values)
        }));
        let known_people = identity.clone();
        conversations.set_who_talks(Box::new(move |from| {
            WhoTalks::read(
                &known_people,
                &about_people,
                &from.actor.device,
                from.actor.person.as_ref(),
                from.speaker_is_known,
            )
        }));
        // A vendor tool (Claude Code, Codex) calls our tools through this
        // server, on the loopback address.
        let tool_server =
            Arc::new(ToolServer::start(gateway).await.map_err(|e| {
                StartError::Io("the tool server's loopback listener".to_string(), e)
            })?);
        tool_server.set_outside_read_marks(conversations.clone());
        let vendor_turns = Arc::new(ServerVendorTurns::new(
            database.clone(),
            clock.clone(),
            config.data_dir.clone(),
            tool_server.clone(),
        ));
        conversations.set_vendor_turns(vendor_turns.clone());
        let (settled_sender, settled_receiver) = tokio::sync::mpsc::unbounded_channel();
        let approval_items = Arc::new(NotificationApprovalItems::new(
            database.clone(),
            notifications.clone(),
            identity.clone(),
            cards.clone(),
        ));
        let approvals = Arc::new(ApprovalService::new(
            database.clone(),
            clock.clone(),
            approval_items.clone(),
            Arc::new(ConversationApprovalTurns::new(settled_sender)),
        )?);
        conversations.set_tool_input_watcher(cards.clone());
        let shown_cards = cards.clone();
        conversations.set_unsent_on_cards(Box::new(move |conversation_id, actor| {
            shown_cards.unsent_on_cards(conversation_id, actor)
        }));
        conversations.set_approval_asker(Arc::new(TurnApprovalAsker::new(
            approvals.clone(),
            identity.clone(),
        )));
        conversations.set_entry_marks(email.entry_marks());
        conversations.set_reminder_hook(Arc::new(ApprovalReminders::new(
            database.clone(),
            approvals.clone(),
            identity.clone(),
            clock.clone(),
        )));
        let settings = Arc::new(SettingsService::new(
            database.clone(),
            event_log.clone(),
            clock.clone(),
            Arc::new(DeviceAccessOwners::new(Arc::new(identity.clone()))),
        ));
        let told = notifications.clone();
        settings.on_say_more_written(move |person| told.say_more_changed(person));
        // A new zone is stored together with the alarms that move to it.
        let (zone_calendar, zone_timers) = (notification_calendar.clone(), timers.clone());
        settings.change_time_zone_with(move |name, write| {
            let new = HouseholdCalendar::new();
            new.set_zone(name);
            zone_timers.change_zone(&new, write, || zone_calendar.set_zone(name))
        });
        let waiting_devices = Arc::new(WaitingDevices::new(database.clone(), clock.clone()));
        let sign_in_codes = Arc::new(SignInCodes::new(database.clone(), clock.clone()));
        let device_invites = DeviceInvites::new(database.clone(), clock.clone());
        let access_log = AccessLog::new(database.clone(), clock.clone());
        let admin = Arc::new(Admin::new(
            identity.clone(),
            connections.clone(),
            assistants.clone(),
            settings.clone(),
            vault.clone(),
            feedback.clone(),
            sign_in_codes.clone(),
            device_invites.clone(),
            database.clone(),
            clock.clone(),
            config.data_dir.clone(),
            module_names,
            providers,
            access_log.clone(),
        ));
        let admin_logs = Arc::new(AdminLogs::new(
            database.clone(),
            settings.clone(),
            access_log.clone(),
            connections.clone(),
            clock.clone(),
        ));
        admin.set_timers(timers.clone());
        admin.set_clipboard(clipboard.clone());
        admin.set_lists(lists.clone());
        let wallpapers = Arc::new(WallpaperService::new(
            database.clone(),
            identity.clone(),
            settings.clone(),
            connections.clone(),
            access_log.clone(),
            clock.clone(),
            config.data_dir.clone(),
        ));
        let vendor_tools = Arc::new(VendorTools::new(
            database.clone(),
            connections.clone(),
            clock.clone(),
            Arc::new(HttpReleaseSource::new()),
            config.data_dir.clone(),
        ));
        admin.set_vendor_tools(vendor_tools.clone());
        let usage_calendar = notification_calendar.clone();
        let (usage_notifications, usage_people) = (notifications.clone(), identity.clone());
        let usage_limits = Arc::new(UsageLimitsService::new(
            database.clone(),
            vault.clone(),
            vendor_tools.clone(),
            connections.clone(),
            clock.clone(),
            move || usage_calendar.zone_name(),
            move |title, text, mark_told| {
                let admins = usage_people
                    .list_people()?
                    .into_iter()
                    .filter(|person| person.role == heem_protocol::people::Role::Admin)
                    .map(|admin| admin.id)
                    .collect();
                usage_notifications.post_to_people_from(
                    admins,
                    USAGE_LIMITS_SOURCE,
                    title,
                    text,
                    mark_told,
                )
            },
        ));
        let google_sign_in = Arc::new(GoogleSignIn::new(
            database.clone(),
            vault.clone(),
            identity.clone(),
            notifications.clone(),
            connections.clone(),
            clock.clone(),
        ));
        let update = Arc::new(UpdateService::new(
            &config,
            Arc::new(SqliteUpdateStateStore::new(database.clone())),
            notifications.clone(),
            identity.clone(),
            connections.clone(),
            clock.clone(),
        ));
        let models = Arc::new(Models::new(
            database.clone(),
            models_dir(&config.data_dir),
            connections.clone(),
        ));
        let summoning_log = Arc::new(SqliteSummoningLog::new(database.clone()));
        let summoner = Arc::new(Mutex::new(build_summoner(
            clock.clone(),
            summoning_log.clone(),
        )));
        let voice_store = Arc::new(DatabaseVoiceStore::new(database.clone()));
        voice_store.clear_abandoned_attempts_at_start_up();
        let wrong_match_log = Arc::new(DatabaseWrongMatchLog::new(database.clone(), clock.clone()));
        let turn_speakers = Arc::new(TurnSpeakers::new());
        let speaker_reports = Arc::new(SpeakerReports::new(
            turn_speakers.clone(),
            summoner.clone(),
            WrongMatchReporter::new(
                wrong_match_log.clone(),
                notifications.clone(),
                clock.clone(),
            ),
            SqliteSettingStore::new(database.clone()),
            clock.clone(),
        ));
        let wake_sensitivity = Arc::new(RwLock::new(default_wake_sensitivity()));
        let voice = Arc::new(VoiceWiring::new(
            database.clone(),
            clock.clone(),
            identity.clone(),
            assistants.clone(),
            conversations.clone(),
            summoner.clone(),
            voice_store.clone(),
            turn_speakers,
            wake_sensitivity.clone(),
        ));
        voice.set_request_screens(cards.clone());
        admin.set_summoner(summoner.clone());
        admin.set_notifications(notifications.clone());
        // Weak, as the voice wiring holds the cards.
        let voice_of_cards = Arc::downgrade(&voice);
        cards.set_person_check(Box::new(move |device, person| {
            voice_of_cards
                .upgrade()
                .is_some_and(|voice| voice.may_show_person(device, person))
        }));
        // Weak for the same reason: the voice wiring holds the conversations too.
        let voice_of_conversations = Arc::downgrade(&voice);
        let person_settings = SqliteSettingStore::new(database.clone());
        conversations.set_tools_told_check(Box::new(move |actor| {
            let Some(person) = &actor.person else {
                return false;
            };
            let owner = SettingOwner::Person(person.clone());
            let is_on = person_settings
                .value(&owner, CHAT_HISTORY_ADVANCED_MODE)
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "cannot read who has the advanced mode on");
                    None
                })
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            is_on
                && voice_of_conversations
                    .upgrade()
                    .is_some_and(|voice| voice.may_show_person(&actor.device, person))
        }));
        let speech_path: Arc<dyn SpeechPath> = Arc::new(VoiceSpeechPath::new(
            voice.clone(),
            assistants.clone(),
            identity.clone(),
            SqliteSettingStore::new(database.clone()),
            connections.clone(),
        ));
        notifications.set_speech_path(Arc::downgrade(&speech_path));
        Ok(Self {
            voice,
            speech_path,
            cards,
            admin,
            access_log,
            admin_logs,
            wallpapers,
            vendor_tools,
            usage_limits,
            google_sign_in,
            tool_server,
            vendor_turns,
            update,
            models,
            voice_store,
            wrong_match_log,
            speaker_reports,
            summoning_log,
            summoner,
            wake_sensitivity,
            settings,
            layouts,
            notifications,
            notification_calendar,
            feedback,
            approvals,
            approval_items,
            approval_turn_inbox: Arc::new(Mutex::new(Some(settled_receiver))),
            assistants,
            figures: FigureCatalog::shipped_shared(),
            conversations,
            config: Arc::new(config),
            device_invites,
            sign_in_codes,
            sign_in_limits: Arc::new(SignInLimits::new(clock.clone())),
            confirmation_codes: Arc::new(ConfirmationCodes::new(clock.clone())),
            database,
            vault,
            server_key_fingerprint: server_key_fingerprint.into(),
            ca_certificate_pem: ca_certificate_pem.into(),
            ca_certificate_fingerprint: ca_certificate_fingerprint.into(),
            https_addr,
            server_addresses: CurrentAddresses::default(),
            address_watch: SharedAddressWatch::default(),
            clock,
            identity,
            permissions,
            waiting_devices,
            connections,
            event_log,
            positions,
            shared_history: sqlite_log,
            clipboard,
            timers,
            email,
            digests,
            media,
            live_information,
            lists,
            announcer: Announcer::new(https_addr.port(), server_key_fingerprint),
            write_lock: Arc::new(tokio::sync::Mutex::new(())),
        })
    }

    /// The port the HTTPS listener is bound to.
    pub fn https_port(&self) -> u16 {
        self.https_addr.port()
    }
}
