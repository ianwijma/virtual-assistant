//! An update on the real program, run by `heem-server supervise`: an admin
//! accepts a release and the server comes back as the new version; a version
//! whose migrations fail is rolled back with the database of before, and the
//! admins are told.
//!
//! The candidates are shell scripts that start the real program under another
//! version (`HEEM_TEST_VERSION`), signed like a release. Each release has a web
//! app page that names its version, to see which page is served.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::SmtpSink;
use common::client::TestClient;
use common::update_feed::UpdateFeed;
use flate2::Compression;
use flate2::write::GzEncoder;
use heem_protocol::ids::Credential;
use heem_protocol::notifications::{NotificationActed, NotificationAction, NotificationDelivered};
use heem_protocol::people::{ListPeople, PeopleListed, Role};
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::DeviceForm;
use heem_protocol::update::{DatabaseCopies, DatabaseCopiesList};
use tokio::net::TcpStream;

/// The version the first server runs as: older than every candidate.
const FIRST_VERSION: &str = "0.0.0-rc.0";
const ADMIN_EMAIL: &str = "admin@example.org";
const MEMBER_EMAIL: &str = "member@example.org";
const MARKER_EMAIL: &str = "marker@example.org";
/// How long the server has to come up, after an update or a rollback.
const COMES_UP_WITHIN: Duration = Duration::from_secs(90);

/// A program that is stopped when it goes out of scope. The supervisor stops
/// its child when it is told to stop.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-TERM", &self.0.id().to_string()])
            .status();
        let _ = self.0.wait();
    }
}

/// A data folder, two ports and a releases list: what both tests start from.
struct Setup {
    folder: tempfile::TempDir,
    feed: UpdateFeed,
    https_port: u16,
    http_port: u16,
}

impl Setup {
    async fn new() -> Self {
        // On the disk of the build, so the program is linked and not copied.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        // The first version is installed in a folder of its own, as a package is.
        let installed = folder.path().join("installed");
        std::fs::create_dir_all(installed.join("web-app")).unwrap();
        std::fs::write(installed.join("web-app/index.html"), FIRST_VERSION).unwrap();
        let program = installed.join("heem-server");
        if std::fs::hard_link(env!("CARGO_BIN_EXE_heem-server"), &program).is_err() {
            std::fs::copy(env!("CARGO_BIN_EXE_heem-server"), &program).unwrap();
        }
        Self {
            folder,
            feed: UpdateFeed::start().await,
            https_port: free_port(),
            http_port: free_port(),
        }
    }

    /// The web app page the running server serves.
    async fn page(&self) -> String {
        let response = common::https_request_to_port(
            self.https_port,
            &self.ca_pem(),
            "GET",
            "/app/",
            &[],
            &[],
        )
        .await;
        assert_eq!(response.status, 200, "{}", self.log());
        response.body
    }

    fn data_dir(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    /// Start the program, under the supervisor or not, with update checking
    /// on or not.
    fn start(&self, supervised: bool, update_checking: bool) -> Running {
        let log = std::fs::File::create(self.folder.path().join("server.log")).unwrap();
        let mut command = Command::new(self.folder.path().join("installed/heem-server"));
        if supervised {
            command.arg("supervise");
        }
        command
            .arg("--data-dir")
            .arg(self.data_dir())
            .args(["--https-port", &self.https_port.to_string()])
            .args(["--http-port", &self.http_port.to_string()])
            .env("HEEM_TEST_VERSION", FIRST_VERSION)
            .env_remove("HEEM_ADMIN_DIR")
            // The tracing output goes to stdout.
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(log);
        if update_checking {
            command
                .env("HEEM_UPDATE_RELEASES_URL", &self.feed.releases_url)
                .env("HEEM_UPDATE_PUBLIC_KEY", &self.feed.public_key);
        } else {
            command
                .env_remove("HEEM_UPDATE_RELEASES_URL")
                .env_remove("HEEM_UPDATE_PUBLIC_KEY");
        }
        Running(command.spawn().expect("the program starts"))
    }

    fn ca_pem(&self) -> String {
        std::fs::read_to_string(self.data_dir().join("ca.crt")).expect("the authority exists")
    }

    /// The server's log, for a failed test.
    fn log(&self) -> String {
        std::fs::read_to_string(self.folder.path().join("server.log")).unwrap_or_default()
    }

    /// Wait until the server accepts connections.
    async fn wait_until_listening(&self) {
        let start = Instant::now();
        while TcpStream::connect(("127.0.0.1", self.https_port))
            .await
            .is_err()
        {
            assert!(
                start.elapsed() < COMES_UP_WITHIN,
                "the server did not listen:\n{}",
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Sign the admin in on a server that has none, and stop that server. A
    /// check at start finds an admin only on a later start.
    async fn make_admin(&self) -> Admin {
        let sink = SmtpSink::start().await;
        let first = self.start(false, false);
        self.wait_until_listening().await;
        let mut client = TestClient::connect_to_port(self.https_port, &self.ca_pem()).await;
        client.hello(None).await;
        client.set_mail_account(&sink).await;
        let granted = client
            .sign_in_personal_as(
                &sink,
                ADMIN_EMAIL,
                DeviceForm::Phone,
                Capabilities::default(),
            )
            .await;
        client.invite_person(MEMBER_EMAIL, Role::Member).await;
        drop(client);
        drop(first);
        Admin {
            credential: granted.credential,
        }
    }
}

/// The admin's phone, which signs in again after each start of the server.
struct Admin {
    credential: Credential,
}

/// An admin's connection and what the server sent while it said hello.
struct Connected {
    client: TestClient,
    server_version: String,
    delivered: Vec<NotificationDelivered>,
}

impl Admin {
    /// Connect and say hello with the credential. Gives what the server sent
    /// on the way, notices included.
    async fn connect(&self, setup: &Setup) -> Connected {
        let mut client = TestClient::connect_to_port(setup.https_port, &setup.ca_pem()).await;
        client
            .send(&Hello {
                version: PROTOCOL_VERSION,
                app_version: "test".to_string(),
                credential: Some(self.credential.clone()),
                capabilities: Capabilities::default(),
                time_zone: None,
            })
            .await;
        let mut delivered = Vec::new();
        let server_version = loop {
            let envelope = client.next_envelope().await.expect("the server answers");
            if let Some(Ok(welcome)) = envelope.decode::<Welcome>() {
                break welcome.server_version;
            }
            if let Some(Ok(notice)) = envelope.decode::<NotificationDelivered>() {
                delivered.push(notice);
            }
        };
        Connected {
            client,
            server_version,
            delivered,
        }
    }

    /// Connect until the server runs `version`.
    async fn connect_when_running(&self, setup: &Setup, version: &str) -> Connected {
        let start = Instant::now();
        loop {
            if TcpStream::connect(("127.0.0.1", setup.https_port))
                .await
                .is_ok()
            {
                let connected = self.connect(setup).await;
                if connected.server_version == version {
                    return connected;
                }
            }
            assert!(
                start.elapsed() < COMES_UP_WITHIN,
                "the server did not run {version}:\n{}",
                setup.log()
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

impl Connected {
    /// The notice with this title: one that came with hello, or the next to come.
    async fn notice_titled(&mut self, title: &str) -> NotificationDelivered {
        if let Some(position) = self
            .delivered
            .iter()
            .position(|notice| notice.notification.title == title)
        {
            return self.delivered.remove(position);
        }
        loop {
            let (notice, _) = self.client.expect::<NotificationDelivered>().await;
            if notice.notification.title == title {
                return notice;
            }
        }
    }
}

/// A port the server can bind later. The ports of the operating system's
/// own choice (`bind` on port 0) come from the range that outgoing
/// connections and other tests use, so another one can take the port before
/// the server binds it. These ports lie below that range, spread by process
/// id, and are checked to be free when handed out.
fn free_port() -> u16 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    loop {
        let step = NEXT.fetch_add(1, Ordering::Relaxed);
        let port = 15_000 + (std::process::id().wrapping_mul(37) + step * 101) % 15_000;
        let port = u16::try_from(port).unwrap();
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

/// A release that is a script starting the real program as `version`.
fn candidate_archive(version: &str, fails_to_migrate: bool) -> Vec<u8> {
    let fail = if fails_to_migrate {
        "export HEEM_TEST_FAIL_MIGRATION=1\n"
    } else {
        ""
    };
    // The real program gets a second name in the version's own folder, so it
    // serves the web app that lies there.
    let script = format!(
        "#!/bin/sh\nexport HEEM_TEST_VERSION={version}\n{fail}\
         program=\"$(dirname \"$0\")/heem-server-program\"\n\
         [ -e \"$program\" ] || ln {real} \"$program\" || cp {real} \"$program\"\n\
         exec \"$program\" \"$@\"\n",
        real = env!("CARGO_BIN_EXE_heem-server")
    );
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for (name, content) in [
        ("heem-server", script.as_str()),
        ("web-app/index.html", version),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o755);
        builder
            .append_data(&mut header, name, content.as_bytes())
            .unwrap();
    }
    let mut encoder = builder.into_inner().unwrap();
    encoder.flush().unwrap();
    encoder.finish().unwrap()
}

fn current_version(data_dir: &Path) -> Option<PathBuf> {
    std::fs::read_link(data_dir.join("versions/current")).ok()
}

#[tokio::test]
async fn accept_moves_to_next_candidate() {
    let setup = Setup::new().await;
    let admin = setup.make_admin().await;
    setup
        .feed
        .add_release("9.0.0-rc.1", &candidate_archive("9.0.0-rc.1", false));

    let supervisor = setup.start(true, true);
    setup.wait_until_listening().await;
    let mut first = admin.connect_when_running(&setup, FIRST_VERSION).await;
    assert_eq!(setup.page().await, FIRST_VERSION);
    let notice = first.notice_titled("Heem 9.0.0-rc.1 is ready").await;
    setup
        .feed
        .add_release("9.0.0-rc.2", &candidate_archive("9.0.0-rc.2", false));
    let mut second = accept_and_wait(&setup, &admin, first, notice, "9.0.0-rc.1").await;
    assert_eq!(setup.page().await, "9.0.0-rc.1");

    // The server that runs rc.1 announces rc.2 by itself; move on to it.
    let notice = second.notice_titled("Heem 9.0.0-rc.2 is ready").await;
    let mut third = accept_and_wait(&setup, &admin, second, notice, "9.0.0-rc.2").await;
    assert_eq!(
        current_version(&setup.data_dir()),
        Some(PathBuf::from("9.0.0-rc.2"))
    );
    // Each copy was made of the database of the version that ran.
    let copies: DatabaseCopies = third.client.ask(&DatabaseCopiesList {}).await;
    let versions: Vec<&str> = copies
        .copies
        .iter()
        .map(|copy| copy.version.as_str())
        .collect();
    assert_eq!(versions, ["9.0.0-rc.1", FIRST_VERSION]);
    drop(supervisor);
}

/// Accept an update notice on a connection, wait for the server to stop and
/// come back as `comes_back_as`, and give the new connection.
async fn accept_and_wait(
    setup: &Setup,
    admin: &Admin,
    mut connected: Connected,
    notice: NotificationDelivered,
    comes_back_as: &str,
) -> Connected {
    connected
        .client
        .send(&NotificationActed {
            notification_id: notice.notification.notification_id,
            action: NotificationAction::Accept,
            acted_at: None,
        })
        .await;
    // The server stops for the new program and the supervisor starts it.
    connected.client.expect_closed().await;
    admin.connect_when_running(setup, comes_back_as).await
}

#[tokio::test]
async fn failed_migration_rolls_back_and_tells_admins() {
    let setup = Setup::new().await;
    let admin = setup.make_admin().await;
    setup
        .feed
        .add_release("8.0.0-rc.1", &candidate_archive("8.0.0-rc.1", true));

    let supervisor = setup.start(true, true);
    setup.wait_until_listening().await;
    let mut first = admin.connect_when_running(&setup, FIRST_VERSION).await;
    let notice = first.notice_titled("Heem 8.0.0-rc.1 is ready").await;
    setup
        .feed
        .add_release("9.0.0-rc.1", &candidate_archive("9.0.0-rc.1", false));
    // The very first update fails: the installed version runs again, with the
    // page it came with.
    let mut first = accept_and_wait(&setup, &admin, first, notice, FIRST_VERSION).await;
    first
        .notice_titled(&format!(
            "Heem 8.0.0-rc.1 could not start and was rolled back to {FIRST_VERSION}"
        ))
        .await;
    assert_eq!(setup.page().await, FIRST_VERSION);

    let notice = first.notice_titled("Heem 9.0.0-rc.1 is ready").await;
    setup
        .feed
        .add_release("9.0.0-rc.2", &candidate_archive("9.0.0-rc.2", true));
    let mut second = accept_and_wait(&setup, &admin, first, notice, "9.0.0-rc.1").await;

    // Take the notice first: a request skips the messages that come before
    // its answer.
    let notice = second.notice_titled("Heem 9.0.0-rc.2 is ready").await;
    // Written while rc.1 runs: the copy for the rollback has it.
    second
        .client
        .invite_person(MARKER_EMAIL, Role::Member)
        .await;
    // Three starts of rc.2 fail, then rc.1 runs again.
    let mut after = accept_and_wait(&setup, &admin, second, notice, "9.0.0-rc.1").await;
    after
        .notice_titled("Heem 9.0.0-rc.2 could not start and was rolled back to 9.0.0-rc.1")
        .await;
    assert_eq!(setup.page().await, "9.0.0-rc.1");
    let people: PeopleListed = after.client.ask(&ListPeople {}).await;
    for email in [MEMBER_EMAIL, MARKER_EMAIL] {
        assert!(people.people.iter().any(|person| person.email == email));
    }
    assert_eq!(
        current_version(&setup.data_dir()),
        Some(PathBuf::from("9.0.0-rc.1"))
    );
    assert!(!setup.data_dir().join("update/pending").exists());
    assert!(!setup.data_dir().join("update/rolled-back").exists());
    // The failing candidate committed a table to the live file before it
    // failed. The rollback put the copy back, so the table is gone.
    drop(after);
    drop(supervisor);
    let database = rusqlite::Connection::open_with_flags(
        setup.data_dir().join("heem.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let marker_tables: i64 = database
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'failed_candidate_marker'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(marker_tables, 0, "the live database was not restored");
}
