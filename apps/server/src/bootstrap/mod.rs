//! Starting the server: its data folder, certificates, vault and listeners.

pub(crate) mod addresses;
mod approvals;
mod device_control;
mod log_expiry;
mod lone_wake;
pub(crate) mod notifications;
mod panel_pages;
mod routes;
mod speech;
mod spoken_notifications;
mod state;
mod voice;
pub(crate) mod voice_session;
mod web_app;

use std::fmt;
use std::io;
use std::net::{Ipv6Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum_server::Handle;
use heem_core::approvals::ApprovalOrigin;
use heem_core::ports::tool::Tool;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

pub use approvals::send_due_approval_reminders;
pub use notifications::{
    HOUSEHOLD_TIME_ZONE_SETTING, HouseholdCalendar, NOTIFICATION_ROUTING_RULES_SETTING,
    QUIET_HOURS_SETTING, TIME_ZONE_FROM_DEVICE_SETTING, is_known_time_zone,
};
pub(crate) use routes::{INSTALLED_ADMIN_DIR_NAME, served_admin_dir};
pub use routes::{http_router, https_router};
pub use state::AppState;
pub use voice::WAKE_WORD_SENSITIVITY_SETTING;
pub use voice_session::{SummonerCheck, VoiceEngines, VoiceWiring, is_stop_word};
pub(crate) use web_app::{INSTALLED_WEB_APP_DIR_NAME, served_web_app_dir};

use crate::db::Database;
use crate::settings::SqliteSettingStore;
use crate::tls::{self, TlsError};
use crate::vault::{Vault, VaultError};

/// How the server is started.
#[derive(Clone)]
pub struct ServerConfig {
    /// The folder that holds the database, the vault and the certificates.
    pub data_dir: PathBuf,
    /// The port of the HTTPS listener. 0 picks a free port.
    pub https_port: u16,
    /// The port of the plain HTTP listener. 0 picks a free port.
    pub http_port: u16,
    /// Whether the server announces itself on the home network (mDNS).
    pub announce_on_mdns: bool,
    /// The folder with the admin panel's build. When set, the HTTPS listener
    /// serves it. Otherwise it serves the installed build, the `admin` folder
    /// next to the server program, when that holds an `index.html`, and the
    /// test page when neither exists.
    pub admin_dir: Option<PathBuf>,
    /// The folder with the web app's build, served at `/app`. When not set, the
    /// `web-app` folder next to the server program is served when it holds an
    /// `index.html`.
    pub web_app_dir: Option<PathBuf>,
    /// Tools added at start-up, besides the modules' tools. Used by tests.
    pub extra_tools: Vec<Arc<dyn Tool>>,
    /// The address of the releases list (a GitHub releases page as JSON). Update
    /// checking is on only when this and `update_public_key` are both set.
    pub update_releases_url: Option<String>,
    /// The minisign public key (base64) the releases are signed with.
    pub update_public_key: Option<String>,
}

impl fmt::Debug for ServerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerConfig")
            .field("data_dir", &self.data_dir)
            .field("https_port", &self.https_port)
            .field("http_port", &self.http_port)
            .field("announce_on_mdns", &self.announce_on_mdns)
            .field("admin_dir", &self.admin_dir)
            .field("web_app_dir", &self.web_app_dir)
            .field("extra_tools", &self.extra_tools.len())
            .field("update_releases_url", &self.update_releases_url)
            .finish()
    }
}

impl ServerConfig {
    /// A configuration with the usual ports (443 and 80), mDNS on and no admin
    /// panel folder set (the installed build next to the program is used).
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            https_port: 443,
            http_port: 80,
            announce_on_mdns: true,
            admin_dir: None,
            web_app_dir: None,
            extra_tools: Vec::new(),
            update_releases_url: None,
            update_public_key: None,
        }
    }
}

/// Why the server could not start.
#[derive(Debug)]
pub enum StartError {
    /// The data folder or a listener could not be set up.
    Io(String, io::Error),
    /// The database could not be opened.
    Database(String),
    /// The certificates could not be set up.
    Tls(TlsError),
    /// The vault could not be opened.
    Vault(VaultError),
    /// The supervisor did not commit this version as the update that stays.
    NotCommitted(String),
    /// A setting that only a debug build reads cannot be used.
    TestSetting(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(what, error) => write!(f, "{what}: {error}"),
            Self::Database(reason) => write!(f, "database: {reason}"),
            Self::Tls(error) => write!(f, "{error}"),
            Self::Vault(error) => write!(f, "{error}"),
            Self::NotCommitted(version) => {
                write!(f, "the update to {version} was not committed in time")
            }
            Self::TestSetting(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for StartError {}

/// The stores and services are set up on the database: their errors are its.
impl From<heem_core::ports::PortError> for StartError {
    fn from(error: heem_core::ports::PortError) -> Self {
        Self::Database(error.to_string())
    }
}

/// A server that is running. Stop it with [`RunningServer::shutdown`].
pub struct RunningServer {
    /// The address the HTTPS listener is bound to (the real port when 0 was asked).
    pub https_addr: SocketAddr,
    /// The address the plain HTTP listener is bound to.
    pub http_addr: SocketAddr,
    /// The fingerprint of the server's key, as lowercase hex.
    pub server_key_fingerprint: String,
    /// The certificate authority's certificate, in PEM.
    pub ca_certificate_pem: String,
    /// The SHA-256 of the authority's certificate, as upper-case hex with colons.
    pub ca_certificate_fingerprint: String,
    /// The shared state of the running server.
    pub state: AppState,
    /// Notified when an installed update needs the server to stop, so the
    /// supervisor starts the new program.
    pub stop_requested: Arc<Notify>,
    https_handle: Handle<SocketAddr>,
    http_handle: Handle<SocketAddr>,
    tasks: Vec<JoinHandle<()>>,
    // Loops that never end by themselves: stopped at shutdown.
    background_tasks: Vec<JoinHandle<()>>,
}

impl RunningServer {
    /// Stop the listeners and the announcement, and wait until they are done.
    pub async fn shutdown(self) {
        self.state.announcer.stop();
        for task in &self.background_tasks {
            task.abort();
        }
        self.https_handle
            .graceful_shutdown(Some(Duration::from_secs(2)));
        self.http_handle
            .graceful_shutdown(Some(Duration::from_secs(2)));
        for task in self.tasks {
            let _ = task.await;
        }
        // An open connection (a WebSocket outlives its listener) goes on serving its
        // device until it ends: end each of them and wait, so nothing is accepted
        // once this returns.
        let connections = &self.state.connections;
        for device in connections.connected_devices() {
            connections.close_device(&device);
        }
        for _ in 0..40 {
            if connections.connected_devices().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // The vendor tools' processes end, and the tool server lets its
        // loopback port go.
        self.state.vendor_turns.close_all().await;
        self.state.tool_server.shutdown().await;
    }
}

/// How long a new version waits for the supervisor to commit it.
const COMMIT_WAIT: Duration = Duration::from_secs(60);

/// Start the server. From an empty data folder it sets itself up: the folder,
/// the database, the certificate authority and the vault are made when missing.
pub async fn start(config: ServerConfig) -> Result<RunningServer, StartError> {
    #[cfg(debug_assertions)]
    crate::conversation::providers::check_test_addresses().map_err(StartError::TestSetting)?;
    crate::files::create_private_dir(&config.data_dir)
        .map_err(|e| StartError::Io(format!("data folder {}", config.data_dir.display()), e))?;
    crate::update::layout::clear_ready(&config.data_dir);

    let database = Database::open(config.data_dir.join("heem.db"))
        .map_err(|e| StartError::Database(e.to_string()))?;
    let identity = tls::load_or_create(&config.data_dir).map_err(StartError::Tls)?;
    let vault = Vault::open(config.data_dir.join("vault.json")).map_err(StartError::Vault)?;

    let https_listener = bind(config.https_port)?;
    let http_listener = bind(config.http_port)?;
    let https_addr = local_addr(&https_listener)?;
    let http_addr = local_addr(&http_listener)?;

    let state = AppState::new(
        config,
        database,
        vault,
        &identity.server_key_fingerprint,
        &identity.ca_certificate_pem,
        &identity.ca_certificate_fingerprint,
        https_addr,
    )
    .await?;

    // The migrations ran: say so, then wait until the supervisor has committed
    // this version (written `committed`), so no client reaches it before it is
    // the one that stays. The wait is bounded: past the bound the process exits
    // without serving.
    crate::update::layout::write_ready(&state.config.data_dir);
    if std::env::var_os("HEEM_SUPERVISED").is_some() {
        let data_dir = &state.config.data_dir;
        let pending = crate::update::layout::pending_path(data_dir);
        let committed = crate::update::layout::committed_path(data_dir);
        let running = crate::update::running_version();
        let candidate = std::fs::read_to_string(&pending)
            .ok()
            .and_then(|text| crate::update::layout::PendingUpdate::parse(&text))
            .is_some_and(|update| update.target == running);
        if candidate {
            let deadline = tokio::time::Instant::now() + COMMIT_WAIT;
            while std::fs::read_to_string(&committed)
                .ok()
                .as_deref()
                .map(str::trim)
                != Some(running.as_str())
            {
                if tokio::time::Instant::now() >= deadline {
                    return Err(StartError::NotCommitted(running));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }

    load_time_zone(&state);
    load_notification_settings(&state);
    load_voice_settings(&state);
    let stop_requested = Arc::new(Notify::new());
    crate::update::start_updates(&state, stop_requested.clone());

    // Without models the server still starts: the speech tests are refused.
    let models = speech::models_dir(&state.config.data_dir);
    state
        .admin
        .set_voice_loader(speech::voice_loader(models.clone(), state.vault.clone()));
    let speech_reloads = speech::spawn_speech_engine_reloads_with_voice(
        state.database.clone(),
        state.admin.clone(),
        state.voice.clone(),
        models,
        state.settings.household_settings_written(),
        state.models.installed_notice(),
    );

    let https_handle = Handle::new();
    let http_handle = Handle::new();
    let household =
        crate::pairing::household_address::stored(&SqliteSettingStore::new(state.database.clone()))
            .map_err(|e| StartError::Database(e.to_string()))?;
    let watch =
        addresses::AddressWatch::start(identity.signer, household).map_err(StartError::Tls)?;
    watch.keep(&state);
    let served = watch.served();
    // Set here once, before anything can ask for it.
    let _ = state.address_watch.set(tokio::sync::Mutex::new(watch));
    let https_server = axum_server::from_tcp_rustls(https_listener, served)
        .map_err(|e| StartError::Io("HTTPS listener".to_string(), e))?
        .handle(https_handle.clone());
    let http_server = axum_server::from_tcp(http_listener)
        .map_err(|e| StartError::Io("HTTP listener".to_string(), e))?
        .handle(http_handle.clone());

    let background_tasks = vec![
        spawn_notification_ticks(state.clone()),
        spawn_timer_ticks(state.clone()),
        crate::glance::spawn_glance_ticks(state.clone()),
        tokio::spawn(state.email.clone().run_watch(Duration::from_secs(60))),
        tokio::spawn(state.digests.clone().run()),
        spawn_approval_turns(state.clone()),
        voice::spawn_summoning_ticks(state.clone()),
        spawn_approval_reminder_ticks(state.clone()),
        spawn_clipboard_expiry(state.clone()),
        log_expiry::spawn_log_expiry(state.clone()),
        spawn_update_check(state.clone()),
        tokio::spawn(state.usage_limits.clone().run()),
        spawn_database_copy_removal(state.clone()),
        addresses::AddressWatch::spawn(state.clone()),
        speech_reloads,
        // Models that are in place without a row, from an earlier build or by hand.
        tokio::spawn({
            let models = state.models.clone();
            async move { models.adopt_unrecorded().await }
        }),
    ];
    complete_owed_approval_follow_ups(&state).await;
    let tasks = vec![
        spawn_listener(
            "HTTPS",
            https_router(state.clone()),
            // With the address each connection comes from, for the sign-in limits.
            move |router| async move {
                https_server
                    .serve(router.into_make_service_with_connect_info::<SocketAddr>())
                    .await
            },
        ),
        spawn_listener(
            "HTTP",
            http_router(state.clone()),
            move |router| async move { http_server.serve(router.into_make_service()).await },
        ),
    ];

    if state.config.announce_on_mdns {
        // The name is read under the announcer's mutex, like a rename, so this
        // cannot overwrite a newer name.
        state.announcer.rename(state.identity.clone()).await;
    }

    tracing::info!("HTTPS on {https_addr}, HTTP on {http_addr}");
    Ok(RunningServer {
        stop_requested,
        https_addr,
        http_addr,
        server_key_fingerprint: identity.server_key_fingerprint,
        ca_certificate_pem: identity.ca_certificate_pem,
        ca_certificate_fingerprint: identity.ca_certificate_fingerprint,
        state,
        https_handle,
        http_handle,
        tasks,
        background_tasks,
    })
}

/// How often the notification settings are read again and time passes for notifications.
const NOTIFICATION_TICK: Duration = Duration::from_secs(60);

/// Read the notification settings into the running server. Done at start and
/// every minute; public so a test can store a setting and load it at once.
pub fn load_notification_settings(state: &AppState) {
    notifications::load_notification_settings(
        &SqliteSettingStore::new(state.database.clone()),
        &state.notifications,
        &notifications::TableDirectory::new(state.database.clone()),
    );
}

/// Read the household's time zone, once, at start. After that only a save changes it
/// (see `SettingsService`), so nothing read earlier can put an old zone back.
fn load_time_zone(state: &AppState) {
    notifications::load_time_zone(
        &SqliteSettingStore::new(state.database.clone()),
        &state.notification_calendar,
    );
    state.timers.follow_zone(&state.notification_calendar);
}

/// Read the wake sensitivity and the turn-taking numbers into the running server. Done at
/// start and every minute; public so a test can store a setting and load it at once.
pub fn load_voice_settings(state: &AppState) {
    voice::load_wake_sensitivity(
        &SqliteSettingStore::new(state.database.clone()),
        &notifications::TableDirectory::new(state.database.clone()),
        &state.wake_sensitivity,
    );
    state.voice.follow_turn_taking_settings();
}

/// Every second: ring the timers that are due.
fn spawn_timer_ticks(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            // A ring is a new event: the followers read it now.
            if state.timers.tick().await {
                state.connections.wake_all();
            }
            // A snooze returns at the time the person chose, within a second.
            state.notifications.return_due_snoozes();
            // What waited for the end of a conversation is spoken now.
            state.notifications.speak_waiting();
        }
    })
}

/// Every minute: read the settings again, let time pass for notifications, and
/// settle the approvals that ran out of time.
fn spawn_notification_ticks(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(NOTIFICATION_TICK);
        // The first tick is at once, and the settings were just loaded.
        interval.tick().await;
        loop {
            interval.tick().await;
            load_notification_settings(&state);
            load_voice_settings(&state);
            state.notifications.tick();
            if let Err(error) = state.approvals.settle_expired().await {
                tracing::error!("cannot settle the expired approvals: {error}");
            }
            complete_owed_approval_follow_ups(&state).await;
        }
    })
}

/// How long the server waits between two looks for a newer release.
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// At start, then once a day: look for a newer release, when update checking
/// is on. (Skipping a version looks again on its own.)
fn spawn_update_check(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(UPDATE_CHECK_INTERVAL);
        loop {
            interval.tick().await;
            if let Err(error) = state.update.check().await {
                tracing::error!("cannot check for an update: {error}");
            }
        }
    })
}

/// Every hour: remove the database copies that are older than the admins chose.
fn spawn_database_copy_removal(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            interval.tick().await;
            match state.update.remove_expired_copies() {
                Ok(0) => {}
                Ok(removed) => tracing::info!("removed {removed} old database copies"),
                Err(error) => tracing::error!("cannot remove old database copies: {error}"),
            }
        }
    })
}

/// Every hour: remove the clipboard history that has passed its limit.
fn spawn_clipboard_expiry(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            interval.tick().await;
            if let Err(error) = state.clipboard.prune_expired() {
                tracing::error!("cannot expire the clipboard history: {error}");
            }
        }
    })
}

/// How often the approval reminders look at the silence.
const APPROVAL_REMINDER_TICK: Duration = Duration::from_secs(5);

/// Every few seconds, and at once at start: let the approvals of conversations that
/// stopped run out, remind the conversations that are silent, and forget the ones
/// that stopped or have nothing left to answer.
fn spawn_approval_reminder_ticks(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(APPROVAL_REMINDER_TICK);
        loop {
            interval.tick().await;
            settle_ignored_approvals_of_stopped_conversations(&state).await;
            send_due_approval_reminders(&state);
        }
    })
}

/// The approvals nobody answered run out with their conversation, of every kind.
/// Public so a test can run the step at once.
pub async fn settle_ignored_approvals_of_stopped_conversations(state: &AppState) {
    let pending = match state.approvals.pending() {
        Ok(pending) => pending,
        Err(error) => {
            tracing::error!("cannot read the pending approvals: {error}");
            return;
        }
    };
    let mut conversations: Vec<String> = pending
        .into_iter()
        .filter_map(|approval| match approval.request.origin {
            ApprovalOrigin::Conversation {
                conversation_id, ..
            } => Some(conversation_id),
            ApprovalOrigin::Background => None,
        })
        .collect();
    conversations.sort();
    conversations.dedup();
    for conversation_id in conversations {
        match state.conversations.has_stopped(&conversation_id) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) => {
                tracing::error!("cannot tell if conversation {conversation_id} stopped: {error}");
                continue;
            }
        }
        match state.approvals.conversation_stopped(&conversation_id).await {
            Ok(report) => {
                for (approval_id, error) in report.failed {
                    // One that was answered at this very moment is settled: it stands.
                    tracing::warn!("approval {approval_id} did not run out: {error}");
                }
            }
            Err(error) => tracing::error!("cannot settle the ignored approvals: {error}"),
        }
    }
}

/// Do the steps after asking or settling an approval that are still owed.
async fn complete_owed_approval_follow_ups(state: &AppState) {
    match state.approvals.complete_owed_follow_ups().await {
        Ok(report) => {
            for (approval_id, follow_up, error) in report.failed {
                tracing::error!("approval {approval_id} step {follow_up:?} failed: {error}");
            }
        }
        Err(error) => tracing::error!("cannot read the owed approval steps: {error}"),
    }
}

/// Start the turn of each approval that gets settled, one task for each.
fn spawn_approval_turns(state: AppState) -> JoinHandle<()> {
    let inbox = state.approval_turn_inbox.lock().unwrap().take();
    tokio::spawn(async move {
        let Some(mut inbox) = inbox else {
            return;
        };
        while let Some(settled) = inbox.recv().await {
            tokio::spawn(approvals::run_approval_turn(state.clone(), settled));
        }
    })
}

/// Run a listener in its own task, and log when it stops with an error.
fn spawn_listener<F, Fut>(name: &'static str, router: Router, serve: F) -> JoinHandle<()>
where
    F: FnOnce(Router) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = io::Result<()>> + Send + 'static,
{
    tokio::spawn(async move {
        if let Err(error) = serve(router).await {
            tracing::error!("{name} listener stopped: {error}");
        }
    })
}

/// Bind a listener on every address of the machine, IPv4 and IPv6: one
/// IPv6 wildcard socket that also takes IPv4. Where IPv6 cannot be bound (for
/// example switched off), fall back to IPv4 only, with a warning.
fn bind(port: u16) -> Result<TcpListener, StartError> {
    match bind_dual_stack(port) {
        Ok(listener) => Ok(listener),
        // A port that is taken or not allowed is a real failure, not a
        // machine without IPv6: falling back would leave IPv6 to another program.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
            ) =>
        {
            Err(StartError::Io(
                format!("cannot listen on port {port}"),
                error,
            ))
        }
        Err(error) => {
            tracing::warn!("cannot listen on IPv6 port {port} ({error}); using IPv4 only");
            TcpListener::bind(("0.0.0.0", port))
                .map_err(|e| StartError::Io(format!("cannot listen on port {port}"), e))
        }
    }
}

fn bind_dual_stack(port: u16) -> io::Result<TcpListener> {
    let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_only_v6(false)?;
    // Like std's TcpListener::bind, so a restart does not wait for old connections.
    socket.set_reuse_address(true)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    socket.listen(128)?;
    Ok(socket.into())
}

fn local_addr(listener: &TcpListener) -> Result<SocketAddr, StartError> {
    listener
        .local_addr()
        .map_err(|e| StartError::Io("listener address".to_string(), e))
}
