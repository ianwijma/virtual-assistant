//! The update notice over real connections: every admin is told of a newer
//! release, skipping a version announces the next one, an accepted update
//! reaches the installer, and the database copies are listed for an admin only.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::SmtpSink;
use common::client::TestClient;
use common::update_feed::UpdateFeed;
use heem_core::ports::PortError;
use heem_protocol::health::{Ping, Pong};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationDelivered, NotificationKind,
};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceForm;
use heem_protocol::update::{
    CopyRemoval, CopyRemovalGet, CopyRemovalSet, DatabaseCopies, DatabaseCopiesList,
    DatabaseCopyRemove, UpdateRefused,
};
use heem_server::update::copies::make_copy;
use heem_server::update::running_version;
use heem_server::update::{Installer, SqliteUpdateStateStore, UpdateStateStore};
use heem_server::{AppState, RunningServer, ServerConfig, start};

const MEMBER_EMAIL: &str = "member@example.org";

async fn start_with_feed(folder: &std::path::Path, feed: &UpdateFeed) -> RunningServer {
    let mut config = ServerConfig::new(folder);
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    config.update_releases_url = Some(feed.releases_url.clone());
    config.update_public_key = Some(feed.public_key.clone());
    start(config).await.expect("the server starts")
}

async fn admin_and_member(server: &RunningServer) -> (TestClient, TestClient) {
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    // A phone: with no routing rule a personal notice goes to the owner's phone.
    admin
        .sign_in_personal_as(
            &sink,
            "admin@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    admin.invite_person(MEMBER_EMAIL, Role::Member).await;
    let mut member = TestClient::connect(server).await;
    member.hello(None).await;
    member.sign_in_personal(&sink, MEMBER_EMAIL).await;
    (admin, member)
}

/// Records the installs, and makes the database copy as the real installer does.
struct RecordingInstaller {
    state: AppState,
    installed: Arc<Mutex<Vec<(String, usize)>>>,
}

#[async_trait::async_trait]
impl Installer for RecordingInstaller {
    async fn apply(&self, version: &str, archive_bytes: Vec<u8>) -> Result<(), PortError> {
        let state = &self.state;
        make_copy(
            &state.database,
            &state.config.data_dir,
            &running_version(),
            state.clock.now(),
        )?;
        self.installed
            .lock()
            .unwrap()
            .push((version.to_owned(), archive_bytes.len()));
        Ok(())
    }
}

#[tokio::test]
async fn admin_gets_notice_and_skip_announces_next() {
    let folder = tempfile::tempdir().unwrap();
    let feed = UpdateFeed::start().await;
    feed.add_release("9.0.0-rc.1", b"first candidate");
    let server = start_with_feed(folder.path(), &feed).await;
    let (mut admin, mut member) = admin_and_member(&server).await;

    server.state.update.check().await.unwrap();
    let (first, _) = admin.expect::<NotificationDelivered>().await;
    assert_eq!(first.notification.kind, NotificationKind::UpdateNotice);
    assert_eq!(first.notification.title, "Heem 9.0.0-rc.1 is ready");
    assert!(first.notification.needs_answer);

    // Looking again does not announce the same version twice.
    server.state.update.check().await.unwrap();

    feed.add_release("9.0.0-rc.2", b"second candidate");
    admin
        .send(&NotificationActed {
            notification_id: first.notification.notification_id,
            action: NotificationAction::SkipVersion,
            acted_at: None,
        })
        .await;
    let (second, _) = admin.expect::<NotificationDelivered>().await;
    assert_eq!(second.notification.title, "Heem 9.0.0-rc.2 is ready");

    // The member was told nothing.
    member.send(&Ping {}).await;
    member.expect::<Pong>().await;
    assert!(!member.has_seen::<NotificationDelivered>());

    server.shutdown().await;
}

#[tokio::test]
async fn database_copies_listed_for_admin_refused_for_member() {
    let folder = tempfile::tempdir().unwrap();
    let feed = UpdateFeed::start().await;
    feed.add_release("9.0.0-rc.1", b"first candidate");
    let server = start_with_feed(folder.path(), &feed).await;
    let (mut admin, mut member) = admin_and_member(&server).await;
    let installed = Arc::new(Mutex::new(Vec::new()));
    server
        .state
        .update
        .set_installer(Arc::new(RecordingInstaller {
            state: server.state.clone(),
            installed: installed.clone(),
        }));

    server.state.update.check().await.unwrap();
    let (notice, _) = admin.expect::<NotificationDelivered>().await;
    admin
        .send(&NotificationActed {
            notification_id: notice.notification.notification_id,
            action: NotificationAction::Accept,
            acted_at: None,
        })
        .await;
    for _ in 0..100 {
        if !installed.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        installed.lock().unwrap().as_slice(),
        [("9.0.0-rc.1".to_owned(), b"first candidate".len())]
    );

    let copies: DatabaseCopies = admin.ask(&DatabaseCopiesList {}).await;
    assert_eq!(copies.copies.len(), 1);
    // The copy holds the database of the version that runs, not the new one.
    assert_eq!(copies.copies[0].version, running_version());
    assert!(copies.copies[0].size_bytes > 0);

    let id = member.send(&DatabaseCopiesList {}).await;
    let (denied, envelope) = member.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    assert!(!denied.reason.is_empty());

    server.shutdown().await;
}

#[tokio::test]
async fn admin_removes_a_database_copy_and_member_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let feed = UpdateFeed::start().await;
    let server = start_with_feed(folder.path(), &feed).await;
    let (mut admin, mut member) = admin_and_member(&server).await;
    let copies_folder = folder.path().join("database-copies");
    std::fs::create_dir_all(&copies_folder).unwrap();
    let name = "heem-0.1.0-20261219T101010Z.db";
    std::fs::write(copies_folder.join(name), b"copy").unwrap();

    let before: DatabaseCopies = admin.ask(&DatabaseCopiesList {}).await;
    assert_eq!(before.copies.len(), 1);

    let id = member
        .send(&DatabaseCopyRemove {
            file_name: name.to_owned(),
        })
        .await;
    let (_, envelope) = member.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    assert!(copies_folder.join(name).exists());

    let after: DatabaseCopies = admin
        .ask(&DatabaseCopyRemove {
            file_name: name.to_owned(),
        })
        .await;
    assert!(after.copies.is_empty());
    assert!(!copies_folder.join(name).exists());

    server.shutdown().await;
}

#[tokio::test]
async fn skipped_version_stays_skipped_after_restart() {
    let folder = tempfile::tempdir().unwrap();
    let feed = UpdateFeed::start().await;
    feed.add_release("9.0.0-rc.1", b"first candidate");
    let server = start_with_feed(folder.path(), &feed).await;
    let (mut admin, member) = admin_and_member(&server).await;

    server.state.update.check().await.unwrap();
    let (notice, _) = admin.expect::<NotificationDelivered>().await;
    admin
        .send(&NotificationActed {
            notification_id: notice.notification.notification_id,
            action: NotificationAction::SkipVersion,
            acted_at: None,
        })
        .await;
    // The server answers in order: the skip is done when the pong comes.
    admin.send(&Ping {}).await;
    admin.expect::<Pong>().await;
    drop((admin, member));
    server.shutdown().await;

    let server = start_with_feed(folder.path(), &feed).await;
    let notices = || {
        server
            .state
            .notifications
            .ids_where(|n| n.kind == NotificationKind::UpdateNotice)
            .len()
    };
    let before = notices();
    server.state.update.check().await.unwrap();
    assert_eq!(notices(), before);
    let store = SqliteUpdateStateStore::new(server.state.database.clone());
    assert_eq!(
        store.ignored_version().unwrap().as_deref(),
        Some("9.0.0-rc.1")
    );

    server.shutdown().await;
}

#[tokio::test]
async fn copy_removal_set_by_admin_refused_for_member() {
    let folder = tempfile::tempdir().unwrap();
    let feed = UpdateFeed::start().await;
    let server = start_with_feed(folder.path(), &feed).await;
    let (mut admin, mut member) = admin_and_member(&server).await;

    let by_default: CopyRemoval = admin.ask(&CopyRemovalGet {}).await;
    assert_eq!(by_default.removal_after_days, Some(90));
    let set: CopyRemoval = admin
        .ask(&CopyRemovalSet {
            removal_after_days: Some(30),
        })
        .await;
    assert_eq!(set.removal_after_days, Some(30));
    let read: CopyRemoval = admin.ask(&CopyRemovalGet {}).await;
    assert_eq!(read.removal_after_days, Some(30));

    admin
        .send(&CopyRemovalSet {
            removal_after_days: Some(45),
        })
        .await;
    admin.expect::<UpdateRefused>().await;

    let id = member
        .send(&CopyRemovalSet {
            removal_after_days: Some(180),
        })
        .await;
    let (_, envelope) = member.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    let read: CopyRemoval = admin.ask(&CopyRemovalGet {}).await;
    assert_eq!(read.removal_after_days, Some(30));

    server.shutdown().await;
}
