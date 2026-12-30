//! The update service: the check, the notices and the accepted install.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_core::version::Version;
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationId, NotificationKind, NotificationOwner,
    Section,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::update::{
    COPY_REMOVAL_CHOICES_DAYS, CopyRemoval, CopyRemovalGet, CopyRemovalSet, DatabaseCopies,
    DatabaseCopiesList, DatabaseCopyRemove, UpdateRefused,
};
use heem_protocol::{Envelope, Message, MessageIds};

use super::copies::{list_copies, remove_copy, remove_expired};
use super::layout::{not_installed_path, rolled_back_path};
use super::releases::{Release, ReleaseFeed, archive_name};
use super::running_version;
use super::signature::verify_archive;
use super::store::UpdateStateStore;
use crate::bootstrap::ServerConfig;
use crate::connection::{ConnectionId, Registry};
use crate::identity::Identity;
use crate::notifications::NotificationService;

/// Puts a verified release in place and makes the server run it. The real one
/// unpacks the archive, makes a database copy and asks the supervisor to start
/// the new program.
#[async_trait::async_trait]
pub trait Installer: Send + Sync {
    /// Install `version` from the bytes of its `.tar.gz`, which are verified.
    async fn apply(&self, version: &str, archive_bytes: Vec<u8>) -> Result<(), PortError>;
}

/// The handlers of the update messages and the update notices.
pub struct UpdateService {
    releases_url: Option<String>,
    public_key: Option<String>,
    http: reqwest::Client,
    store: Arc<dyn UpdateStateStore>,
    notifications: Arc<NotificationService>,
    identity: Identity,
    registry: Arc<Registry>,
    data_dir: PathBuf,
    clock: Arc<dyn Clock>,
    installer: OnceLock<Arc<dyn Installer>>,
    ids: Mutex<MessageIds>,
    /// Held while the check posts notices, so two checks do not post twice.
    check_lock: tokio::sync::Mutex<()>,
    /// The version an accept is working on. One at a time.
    accepting: Mutex<Option<String>>,
    /// Held while a skip is recorded and while an accept decides to install,
    /// so a skip and an accept cannot both win.
    decision_lock: tokio::sync::Mutex<()>,
    /// Set once an install was staged: no second install after it.
    installing: AtomicBool,
}

impl UpdateService {
    pub fn new(
        config: &ServerConfig,
        store: Arc<dyn UpdateStateStore>,
        notifications: Arc<NotificationService>,
        identity: Identity,
        registry: Arc<Registry>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let data_dir = config.data_dir.clone();
        Self {
            releases_url: config.update_releases_url.clone(),
            public_key: config.update_public_key.clone(),
            http: reqwest::Client::builder()
                .user_agent("heem-server")
                .build()
                .unwrap_or_default(),
            store,
            notifications,
            identity,
            registry,
            data_dir,
            clock,
            installer: OnceLock::new(),
            ids: Mutex::new(MessageIds::new()),
            check_lock: tokio::sync::Mutex::new(()),
            accepting: Mutex::new(None),
            decision_lock: tokio::sync::Mutex::new(()),
            installing: AtomicBool::new(false),
        }
    }

    /// Say how a verified release is installed. Set once.
    pub fn set_installer(&self, installer: Arc<dyn Installer>) {
        if self.installer.set(installer).is_err() {
            tracing::warn!("the installer was already set");
        }
    }

    /// Whether update checking is on: the releases address and the public key are both set.
    pub fn is_enabled(&self) -> bool {
        self.releases_url.is_some() && self.public_key.is_some()
    }

    fn feed(&self) -> Result<ReleaseFeed, PortError> {
        let url = self
            .releases_url
            .clone()
            .ok_or_else(|| PortError::other("update checking is off"))?;
        Ok(ReleaseFeed::new(self.http.clone(), url))
    }

    /// Look for a newer release and tell every admin. A version that was
    /// skipped, or that an admin already has a notice for, is not announced again.
    pub async fn check(&self) -> Result<(), PortError> {
        if !self.is_enabled() {
            return Ok(());
        }
        let _held = self.check_lock.lock().await;
        let Some(newest) = self.feed()?.newest().await? else {
            return Ok(());
        };
        let version_text = newest.version.to_string();
        let running = Version::parse(&running_version());
        if running.is_some_and(|running| newest.version <= running) {
            return Ok(());
        }
        if self.store.is_skipped(&version_text)? {
            return Ok(());
        }
        let announced = self.notice_ids_of(&version_text)?;
        let admins =
            self.identity.list_people()?.into_iter().filter(|person| {
                person.role == heem_protocol::people::Role::Admin && !person.removed
            });
        for admin in admins {
            let owner = NotificationOwner::Person {
                person: admin.id.clone(),
            };
            let has_notice = announced.iter().any(|id| {
                self.notifications
                    .notification(id)
                    .is_some_and(|notice| notice.owner == owner)
            });
            if has_notice {
                continue;
            }
            let id = self.notifications.post_update_notice(
                admin.id.clone(),
                &format!("Heem {version_text} is ready"),
                &format!(
                    "Accept to install it, or skip this version. You run {}.",
                    running_version()
                ),
            );
            self.store.link_notice(&id, &version_text, &admin.id)?;
        }
        Ok(())
    }

    /// After a rollback, tell every admin which version could not start, then
    /// remove the note the supervisor left.
    pub fn tell_rolled_back(&self) {
        let path = rolled_back_path(&self.data_dir);
        let Ok(failed_version) = std::fs::read_to_string(&path) else {
            return;
        };
        let failed_version = failed_version.trim();
        let admins = match self.identity.list_people() {
            Ok(people) => people,
            Err(error) => {
                tracing::error!("cannot tell the admins about the rollback: {error}");
                return;
            }
        };
        for admin in admins
            .into_iter()
            .filter(|person| person.role == heem_protocol::people::Role::Admin && !person.removed)
        {
            self.notifications.post_to_person_from(
                admin.id,
                "update",
                &format!(
                    "Heem {failed_version} could not start and was rolled back to {}",
                    running_version()
                ),
                "The database of the earlier version was put back.",
            );
        }
        let _ = std::fs::remove_file(path);
    }

    /// After the supervisor gave up an update because the database could not
    /// be copied, tell every admin, then remove the note it left.
    pub fn tell_not_installed(&self) {
        let path = not_installed_path(&self.data_dir);
        let Ok(version) = std::fs::read_to_string(&path) else {
            return;
        };
        let version = version.trim();
        let admins = match self.identity.list_people() {
            Ok(people) => people,
            Err(error) => {
                tracing::error!("cannot tell the admins the update was not installed: {error}");
                return;
            }
        };
        for admin in admins
            .into_iter()
            .filter(|person| person.role == heem_protocol::people::Role::Admin && !person.removed)
        {
            self.notifications.post_to_person_from(
                admin.id,
                "update",
                &format!("Heem {version} was not installed: the database could not be copied"),
                &format!("You still run {}.", running_version()),
            );
        }
        let _ = std::fs::remove_file(path);
    }

    /// The open (not settled) update notices of a version. A settled one is an
    /// answered offer, so the version can be offered again.
    fn notice_ids_of(&self, version: &str) -> Result<Vec<NotificationId>, PortError> {
        let mut ids = Vec::new();
        for id in self.notifications.ids_where(|n| {
            n.kind == NotificationKind::UpdateNotice && n.section != Section::Settled
        }) {
            if self.store.notice_version(&id)?.as_deref() == Some(version) {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// Skip the version a notice offers, and look again for a newer one.
    async fn skip(
        &self,
        notification_id: &NotificationId,
        skipped_by: Option<&heem_protocol::ids::PersonId>,
    ) -> Result<(), PortError> {
        let Some(version) = self.store.notice_version(notification_id)? else {
            return Ok(());
        };
        {
            let _decision = self.decision_lock.lock().await;
            self.store
                .skip_version(&version, skipped_by, self.clock.now())?;
            self.settle_notices(&version, "Skipped")?;
        }
        self.check().await
    }

    /// Download, verify and install the version a notice offers. Done in the
    /// background: the caller is not kept waiting for the download. A failure
    /// is told to the admin who accepted.
    fn accept(
        self: &Arc<Self>,
        notification_id: &NotificationId,
        accepted_by: Option<heem_protocol::ids::PersonId>,
    ) {
        let Ok(Some(version)) = self.store.notice_version(notification_id) else {
            return;
        };
        {
            let mut accepting = self.accepting.lock().unwrap();
            if accepting.is_some() {
                tracing::warn!("an update is already being installed");
                return;
            }
            *accepting = Some(version.clone());
        }
        let service = self.clone();
        tokio::spawn(async move {
            let result = service.download_and_install(&version).await;
            *service.accepting.lock().unwrap() = None;
            if let Err(error) = result {
                tracing::error!("cannot install {version}: {error}");
                if let Some(person) = accepted_by {
                    service.notifications.post_to_person_from(
                        person,
                        "update",
                        &format!("Heem {version} could not be installed"),
                        &error.to_string(),
                    );
                }
            }
        });
    }

    async fn download_and_install(&self, version: &str) -> Result<(), PortError> {
        let installer = self
            .installer
            .get()
            .ok_or_else(|| PortError::other("this server cannot install updates"))?;
        let public_key = self
            .public_key
            .as_deref()
            .ok_or_else(|| PortError::other("update checking is off"))?;
        let feed = self.feed()?;
        let Release {
            version: release_version,
            archive_url,
            signature_url,
        } = feed
            .release_of(version)
            .await?
            .ok_or_else(|| PortError::other(format!("release {version} is not on the list")))?;
        let archive_bytes = feed.download(&archive_url).await?;
        let signature_bytes = feed.download(&signature_url).await?;
        let signature_text = String::from_utf8(signature_bytes)
            .map_err(|_| PortError::other("the release signature is not text"))?;
        verify_archive(
            public_key,
            &archive_bytes,
            &signature_text,
            &archive_name(&release_version),
        )?;
        // Decide under the lock: a skip that came in during the download wins.
        let _decision = self.decision_lock.lock().await;
        if let Some(reason) = self.not_acceptable(version)? {
            return Err(PortError::other(reason));
        }
        if self.installing.load(Ordering::SeqCst) {
            return Err(PortError::other("an update is already being installed"));
        }
        installer.apply(version, archive_bytes).await?;
        self.installing.store(true, Ordering::SeqCst);
        // Only now, so a failed download or unpack leaves the offer open.
        self.settle_all_notices("Accepted");
        Ok(())
    }

    /// Why a version may not be installed now: it is not newer than the
    /// running version, or it is the ignored version.
    fn not_acceptable(&self, version_text: &str) -> Result<Option<String>, PortError> {
        let offered = Version::parse(version_text);
        let running = Version::parse(&running_version());
        if let (Some(offered), Some(running)) = (offered, running)
            && offered <= running
        {
            return Ok(Some(format!(
                "Heem {version_text} is not newer than the running version"
            )));
        }
        if self.store.is_skipped(version_text)? {
            return Ok(Some(format!("Heem {version_text} was skipped")));
        }
        Ok(None)
    }

    /// Settle every open update notice of every version, so no admin answers
    /// an older offer after an install has begun.
    fn settle_all_notices(&self, outcome: &str) {
        for id in self
            .notifications
            .ids_where(|n| n.kind == NotificationKind::UpdateNotice)
        {
            if let Err(error) = self.notifications.settle_item(&id, outcome, false) {
                tracing::warn!("cannot settle an update notice: {error}");
            }
        }
    }

    /// Settle every notice of a version, so no admin answers it again.
    fn settle_notices(&self, version: &str, outcome: &str) -> Result<(), PortError> {
        for id in self.notice_ids_of(version)? {
            if let Err(error) = self.notifications.settle_item(&id, outcome, false) {
                tracing::warn!("cannot settle an update notice: {error}");
            }
        }
        Ok(())
    }

    /// An action on an update notice. Returns false when the message is not
    /// an accept or a skip on an update notice, so the notification service
    /// handles it (and refuses what it cannot do).
    pub async fn act(
        self: &Arc<Self>,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let Some(Ok(acted)) = envelope.decode::<NotificationActed>() else {
            return Ok(false);
        };
        if !matches!(
            acted.action,
            NotificationAction::Accept | NotificationAction::SkipVersion
        ) || self.store.notice_version(&acted.notification_id)?.is_none()
        {
            return Ok(false);
        }
        let open = self
            .notifications
            .notification(&acted.notification_id)
            .is_some_and(|notice| notice.section != heem_protocol::notifications::Section::Settled);
        if actor.role != Some(Role::Admin) || !open {
            self.deny(
                connection,
                envelope,
                "only an admin may answer an open update notice",
            );
            return Ok(true);
        }
        match acted.action {
            NotificationAction::Accept => {
                if let Some(version) = self.store.notice_version(&acted.notification_id)?
                    && let Some(reason) = self.not_acceptable(&version)?
                {
                    self.refuse(connection, envelope, &reason);
                    return Ok(true);
                }
                self.accept(&acted.notification_id, actor.person.clone())
            }
            _ => {
                self.skip(&acted.notification_id, actor.person.as_ref())
                    .await?
            }
        }
        Ok(true)
    }

    /// The update messages of an admin. Returns true when it handled the message.
    pub async fn handle(
        &self,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if ![
            DatabaseCopiesList::TYPE,
            DatabaseCopyRemove::TYPE,
            CopyRemovalGet::TYPE,
            CopyRemovalSet::TYPE,
        ]
        .contains(&envelope.kind.as_str())
        {
            return Ok(false);
        }
        if actor.role != Some(Role::Admin) {
            self.deny(connection, envelope, "only an admin may manage updates");
            return Ok(true);
        }
        if envelope.kind == DatabaseCopyRemove::TYPE {
            let Some(Ok(remove)) = envelope.decode::<DatabaseCopyRemove>() else {
                self.refuse(connection, envelope, "the copy has no file name");
                return Ok(true);
            };
            if let Err(reason) = remove_copy(&self.data_dir, &remove.file_name) {
                self.refuse(connection, envelope, &reason);
                return Ok(true);
            }
            self.reply(
                connection,
                envelope,
                &DatabaseCopies {
                    copies: list_copies(&self.data_dir),
                },
            );
            return Ok(true);
        }
        if envelope.kind == CopyRemovalGet::TYPE {
            let removal_after_days = self.store.copy_removal_after_days()?;
            self.reply(connection, envelope, &CopyRemoval { removal_after_days });
            return Ok(true);
        }
        if envelope.kind == CopyRemovalSet::TYPE {
            let Some(Ok(set)) = envelope.decode::<CopyRemovalSet>() else {
                self.refuse(connection, envelope, "the days are not a number");
                return Ok(true);
            };
            if set
                .removal_after_days
                .is_some_and(|days| !COPY_REMOVAL_CHOICES_DAYS.contains(&days))
            {
                self.refuse(
                    connection,
                    envelope,
                    "copies are removed after 30, 90, 180 or 365 days, or never",
                );
                return Ok(true);
            }
            self.store.set_copy_removal_after_days(
                set.removal_after_days,
                actor.person.as_ref(),
                self.clock.now(),
            )?;
            self.reply(
                connection,
                envelope,
                &CopyRemoval {
                    removal_after_days: set.removal_after_days,
                },
            );
            return Ok(true);
        }
        if envelope
            .decode::<DatabaseCopiesList>()
            .is_none_or(|m| m.is_err())
        {
            return Ok(true);
        }
        self.reply(
            connection,
            envelope,
            &DatabaseCopies {
                copies: list_copies(&self.data_dir),
            },
        );
        Ok(true)
    }

    /// Remove the database copies that are older than the admins chose.
    pub fn remove_expired_copies(&self) -> Result<usize, PortError> {
        let days = self.store.copy_removal_after_days()?;
        Ok(remove_expired(&self.data_dir, self.clock.now(), days))
    }

    fn refuse(&self, connection: ConnectionId, envelope: &Envelope, reason: &str) {
        self.reply(
            connection,
            envelope,
            &UpdateRefused {
                reason: reason.to_string(),
            },
        );
    }

    fn deny(&self, connection: ConnectionId, envelope: &Envelope, reason: &str) {
        self.reply(
            connection,
            envelope,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }

    fn reply<M: Message>(&self, connection: ConnectionId, envelope: &Envelope, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(reply) = Envelope::reply(id, envelope.id, message) {
            self.registry.send_to_connection(connection, reply);
        }
    }
}
