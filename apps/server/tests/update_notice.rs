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
use heem_protocol::update::{DatabaseCopies, DatabaseCopiesList};
use heem_server::update::Installer;
use heem_server::update::copies::make_copy;
use heem_server::update::running_version;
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
