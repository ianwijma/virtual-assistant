//! Digests over the real lists, notifications and settings, sent to a fake mail server.

use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use heem_core::fakes::FakeClock;
use heem_core::lists::ListEditor;
use heem_core::ports::clock::Clock;
use heem_core::ports::lists::{ListKind, Lists};
use heem_core::ports::permission::{Actor, Owner, Role};
use heem_protocol::Envelope;
use heem_protocol::ids::{DeviceId, ListId, PersonId, Timestamp};
use heem_protocol::notifications::{NotificationId, NotificationOwner};
use rusqlite::params;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use super::DigestService;
use crate::bootstrap::HouseholdCalendar;
use crate::bootstrap::notifications::TableDirectory;
use crate::db::Database;
use crate::identity::Identity;
use crate::lists::{ListService, SqliteListStore};
use crate::mail::{MailAccount, MailSecurity};
use crate::notifications::{DeviceSender, EMAIL_SOURCE, NotificationService};
use crate::vault::Vault;

/// 28 December 2026, 14:00 UTC: a Monday.
const TWO_O_CLOCK: i64 = 1_798_466_400_000;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

struct NoDevices;

impl DeviceSender for NoDevices {
    fn send(&self, _: &DeviceId, _: Envelope) {}
}

/// What the fake mail server got, and with what it refuses a mail, when it does.
#[derive(Clone, Default)]
struct MailServer {
    mails: Arc<Mutex<Vec<String>>>,
    refusal: Arc<Mutex<Option<&'static str>>>,
}

impl MailServer {
    fn refuse_with(&self, refusal: Option<&'static str>) {
        *self.refusal.lock().unwrap() = refusal;
    }

    async fn start(&self) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = self.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(server.clone().talk(stream));
            }
        });
        port
    }

    async fn talk(self, stream: TcpStream) {
        let (read, mut write) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let _ = write.write_all(b"220 fake\r\n").await;
        let mut mail: Option<String> = None;
        while let Ok(Some(line)) = lines.next_line().await {
            let refusal = *self.refusal.lock().unwrap();
            let answer = match &mut mail {
                Some(text) if line == "." => {
                    self.mails.lock().unwrap().push(std::mem::take(text));
                    mail = None;
                    "250 taken\r\n"
                }
                Some(text) => {
                    text.push_str(&line);
                    text.push('\n');
                    continue;
                }
                None if line.starts_with("RCPT") && refusal.is_some() => {
                    refusal.unwrap_or_default()
                }
                None if line == "DATA" => {
                    mail = Some(String::new());
                    "354 go on\r\n"
                }
                None => "250 fine\r\n",
            };
            let _ = write.write_all(answer.as_bytes()).await;
        }
    }

    /// The mails since the last call.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.mails.lock().unwrap())
    }
}

/// The plain text of a digest.
fn plain_text(mail: &str) -> String {
    part_of(mail, 1)
}

/// A part of a digest: 1 is the plain text, 2 the page.
fn part_of(mail: &str, number: usize) -> String {
    let part = mail
        .split("Content-Transfer-Encoding: base64")
        .nth(number)
        .unwrap();
    let encoded: String = part
        .split("--=")
        .next()
        .unwrap()
        .split_whitespace()
        .collect();
    String::from_utf8(STANDARD.decode(encoded).unwrap()).unwrap()
}

fn header<'a>(mail: &'a str, name: &str) -> &'a str {
    mail.lines()
        .find_map(|line| line.strip_prefix(name))
        .unwrap()
}

struct World {
    db: Database,
    clock: Arc<FakeClock>,
    identity: Identity,
    vault: Vault,
    calendar: Arc<HouseholdCalendar>,
    notifications: Arc<NotificationService>,
    lists: Arc<ListService>,
    list_store: Arc<SqliteListStore>,
    digests: DigestService,
    mail_server: MailServer,
    sam: PersonId,
    robin: PersonId,
    _dir: tempfile::TempDir,
}

fn digests_over(
    db: &Database,
    identity: &Identity,
    notifications: &Arc<NotificationService>,
    vault: &Vault,
    clock: &Arc<FakeClock>,
    calendar: &Arc<HouseholdCalendar>,
) -> DigestService {
    DigestService::new(
        db.clone(),
        identity.clone(),
        notifications.clone(),
        vault.clone(),
        clock.clone(),
        calendar.clone(),
    )
}

/// Sam is an admin, and Robin gets a digest every hour. It is 14:00 in UTC.
async fn world() -> World {
    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(TWO_O_CLOCK)));
    let identity = Identity::new(db.clone(), clock.clone());
    let sam = identity
        .create_first_admin("sam@home.example")
        .unwrap()
        .unwrap()
        .id;
    let robin = identity
        .invite_person("robin@home.example", heem_protocol::people::Role::Member)
        .unwrap()
        .id;
    identity.set_person_name(&sam, "Sam").unwrap();
    identity.set_person_name(&robin, "Robin").unwrap();
    let calendar = Arc::new(HouseholdCalendar::new());
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            clock.clone(),
            Arc::new(TableDirectory::new(db.clone())),
            calendar.clone(),
            Arc::new(NoDevices),
        )
        .unwrap(),
    );
    let list_store = Arc::new(SqliteListStore::new(db.clone(), clock.clone()));
    let lists = Arc::new(ListService::new(list_store.clone()));
    lists.set_notifications(notifications.clone());
    lists.create_household_shopping().unwrap();
    let mail_server = MailServer::default();
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().join("vault.json")).unwrap();
    MailAccount {
        host: "127.0.0.1".to_owned(),
        port: mail_server.start().await,
        security: MailSecurity::None,
        username: String::new(),
        password: String::new(),
        from_address: "heem@home.example".to_owned(),
    }
    .save(&vault)
    .unwrap();
    let digests = digests_over(&db, &identity, &notifications, &vault, &clock, &calendar);
    let world = World {
        db,
        clock,
        identity,
        vault,
        calendar,
        notifications,
        lists,
        list_store,
        digests,
        mail_server,
        sam,
        robin,
        _dir: dir,
    };
    world.choose(&world.robin, "hourly");
    // From now on Robin gets one.
    assert_eq!(world.digests_at(0).await, Vec::<String>::new());
    world
}

impl World {
    fn choose(&self, person: &PersonId, frequency: &str) {
        self.db
            .with(|connection| {
                connection.execute(
                    "INSERT INTO person_settings (person_id, digest_frequency) VALUES (?1, ?2) \
                     ON CONFLICT (person_id) DO UPDATE SET digest_frequency = ?2",
                    params![person.0, frequency],
                )
            })
            .unwrap();
    }

    fn set_minutes_after_two(&self, minutes: i64) {
        self.clock.set(Timestamp(TWO_O_CLOCK + minutes * MINUTE));
    }

    /// The mails that went when the server looked at this time.
    async fn digests_at(&self, minutes_after_two: i64) -> Vec<String> {
        self.set_minutes_after_two(minutes_after_two);
        self.digests.send_due().await.unwrap();
        self.mail_server.take()
    }

    fn actor(&self, person: &PersonId) -> Actor {
        Actor {
            device: DeviceId("phone".to_owned()),
            person: Some(person.clone()),
            role: Some(Role::Member),
        }
    }

    async fn add(&self, person: &PersonId, list: &ListId, item_text: &str) {
        self.lists
            .add_item(&self.actor(person), list, item_text)
            .await
            .unwrap();
    }

    /// An email the watch kept and told of now. `owner` None: the household's mailbox.
    fn new_email(
        &self,
        owner: Option<&PersonId>,
        name: &str,
        from: &str,
        subject: &str,
        message_id: &str,
    ) -> NotificationId {
        let mailbox_id = owner.map_or("household", |owner| owner.0.as_str());
        let now = self.clock.now().0;
        self.db
            .with(|connection| {
                connection.execute(
                    "INSERT OR IGNORE INTO email_mailboxes (mailbox_id, owner_person_id, \
                     email_address, imap_host, imap_port, imap_security, smtp_host, smtp_port, \
                     smtp_security, login_name, created_at) \
                     VALUES (?1, ?2, 'x', 'x', 1, 'tls', 'x', 1, 'tls', 'x', 0)",
                    params![mailbox_id, owner.map(|owner| &owner.0)],
                )?;
                connection.execute(
                    "INSERT INTO emails (email_id, mailbox_id, imap_uid, uid_validity, \
                     message_id_header, from_address, from_display, reply_address, to_addresses, \
                     subject, body_text, attachment_count, received_at, notification_id, \
                     notified_at) VALUES (?1, ?2, (SELECT COUNT(*) FROM emails), 1, ?3, 'x', ?4, \
                     'x', 'x', ?5, 'secret words', 0, ?6, ?1, ?6)",
                    params![name, mailbox_id, message_id, from, subject, now],
                )
            })
            .unwrap();
        let owner = owner.map_or(NotificationOwner::Household, |owner| {
            NotificationOwner::Person {
                person: owner.clone(),
            }
        });
        let id = NotificationId(name.to_owned());
        self.notifications
            .post_email(
                id.clone(),
                owner,
                EMAIL_SOURCE,
                from,
                "",
                false,
                false,
                |_| Ok(()),
            )
            .unwrap();
        id
    }

    fn seen(&self, person: &PersonId, id: &NotificationId) {
        self.db
            .with(|connection| {
                connection.execute(
                    "INSERT INTO notification_seen_marks (notification_id, person_id) \
                     VALUES (?1, ?2)",
                    params![id.0, person.0],
                )
            })
            .unwrap();
    }

    /// The server starts again over the same data.
    fn restart(&mut self) {
        self.notifications = Arc::new(
            NotificationService::new(
                self.db.clone(),
                self.clock.clone(),
                Arc::new(TableDirectory::new(self.db.clone())),
                self.calendar.clone(),
                Arc::new(NoDevices),
            )
            .unwrap(),
        );
        self.digests = digests_over(
            &self.db,
            &self.identity,
            &self.notifications,
            &self.vault,
            &self.clock,
            &self.calendar,
        );
    }
}

fn shopping() -> ListId {
    ListId(heem_core::lists::FIRST_SHOPPING_LIST.to_owned())
}

#[tokio::test]
async fn an_hourly_digest_is_a_timeline_of_what_others_did_and_what_came_in() {
    let world = world().await;
    world.set_minutes_after_two(6);
    world.add(&world.sam, &shopping(), "milk").await;
    world.set_minutes_after_two(8);
    world.add(&world.sam, &shopping(), "eggs").await;
    world.set_minutes_after_two(15);
    world.new_email(
        Some(&world.robin),
        "mail-1",
        "Primary <school>",
        "Parent evening moves",
        "<1@school.example>",
    );
    world.new_email(None, "mail-2", "Energy company", "Your bill", "<2@energy>");
    world
        .notifications
        .post_to_person(world.robin.clone(), "Water the plants", "In the kitchen");
    // Not for Robin: Sam's own mailbox and notification.
    world.new_email(Some(&world.sam), "mail-3", "Bank", "Private", "<3@bank>");
    world
        .notifications
        .post_to_person(world.sam.clone(), "Only for Sam", "");

    assert_eq!(world.digests_at(59).await.len(), 0);
    let mails = world.digests_at(60).await;
    assert_eq!(mails.len(), 1);
    let mail = &mails[0];
    assert_eq!(header(mail, "To: "), "<robin@home.example>");
    assert_eq!(
        header(mail, "Subject: "),
        "1 list changed, 2 new emails, 1 notification"
    );
    let text = plain_text(mail);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[0], "14:00 to 15:00");
    assert_eq!(lines[2], "14:08  Sam added milk and eggs to Shopping");
    for line in [
        "14:15  Email from Primary <school>",
        "       Parent evening moves",
        "14:15  Email from Energy company",
        "14:15  Water the plants",
    ] {
        assert!(lines.contains(&line), "{line} is not in {text}");
    }
    // Neither the text of an email or a notification, nor anything of Sam's.
    for hidden in [
        "secret words",
        "In the kitchen",
        "Bank",
        "Private",
        "Only for Sam",
    ] {
        assert!(!text.contains(hidden), "{hidden} is in {text}");
    }
    // What somebody wrote is never read as a part of the page.
    let page = part_of(mail, 2);
    assert!(page.contains("<strong>Primary &lt;school&gt;</strong>")); // Nothing happened after that: no email.
    assert_eq!(world.digests_at(120).await.len(), 0);
}

#[tokio::test]
async fn what_was_seen_or_done_by_oneself_does_not_come() {
    let mut world = world().await;
    world.set_minutes_after_two(5);
    world.add(&world.sam, &shopping(), "milk").await;
    // Robin changes the list, so they have seen it.
    world.add(&world.robin, &shopping(), "bread").await;
    let seen = world.new_email(Some(&world.robin), "mail-1", "School", "Trip", "<1@school>");
    // A digest that comes in to a watched mailbox is no news of its own.
    world.new_email(
        Some(&world.robin),
        "mail-2",
        "Heem",
        "1 list changed",
        "<heem-digest-abc@home.example>",
    );
    world.seen(&world.robin, &seen);
    world.restart();
    assert_eq!(world.digests_at(60).await.len(), 0);
}

#[tokio::test]
async fn a_list_shared_in_the_hour_is_told_without_what_came_before() {
    let world = world().await;
    let sam = world.actor(&world.sam);
    let list = world
        .lists
        .create_list(
            &sam,
            "Holiday packing",
            ListKind::Checklist,
            Owner::Person(world.sam.clone()),
        )
        .await
        .unwrap()
        .id;
    world.set_minutes_after_two(10);
    world.add(&world.sam, &list, "a surprise").await;
    assert!(world.digests_at(60).await.is_empty());

    world.set_minutes_after_two(70);
    world
        .list_store
        .share(&list, &world.sam, &world.robin, true)
        .unwrap();
    world.set_minutes_after_two(75);
    world.add(&world.sam, &list, "socks").await;
    let mails = world.digests_at(120).await;
    let text = plain_text(&mails[0]);
    assert!(text.contains("15:10  Sam shared the list Holiday packing"));
    assert!(text.contains("15:15  Sam added socks to Holiday packing"));
    assert!(!text.contains("surprise"));

    // After the share ended nothing of it is told, also not what happened before that.
    world.set_minutes_after_two(130);
    world.add(&world.sam, &list, "sunscreen").await;
    world
        .list_store
        .end_share(&list, &world.sam, &world.robin, &world.sam)
        .unwrap();
    assert!(world.digests_at(180).await.is_empty());
}

#[tokio::test]
async fn an_outage_and_a_restart_lose_nothing_and_send_nothing_twice() {
    let mut world = world().await;
    world.set_minutes_after_two(5);
    world.add(&world.sam, &shopping(), "milk").await;
    world.mail_server.refuse_with(Some("451 later\r\n"));
    assert!(world.digests_at(60).await.is_empty());
    world.restart();
    world.mail_server.refuse_with(None);
    // What happens meanwhile is for the next one.
    world.set_minutes_after_two(61);
    world.add(&world.sam, &shopping(), "eggs").await;
    let mails = world.digests_at(62).await;
    assert_eq!(mails.len(), 1);
    let text = plain_text(&mails[0]);
    assert!(text.contains("milk") && !text.contains("eggs"));
    assert!(header(&mails[0], "Message-ID: ").starts_with("<heem-digest-"));

    world.restart();
    assert!(world.digests_at(63).await.is_empty());
    let mails = world.digests_at(120).await;
    assert!(plain_text(&mails[0]).contains("Sam added eggs to Shopping"));
}

#[tokio::test]
async fn one_that_was_refused_for_good_is_told_by_the_next() {
    let world = world().await;
    world.set_minutes_after_two(5);
    world.add(&world.sam, &shopping(), "milk").await;
    world
        .mail_server
        .refuse_with(Some("550 no such mailbox\r\n"));
    assert!(world.digests_at(60).await.is_empty());
    world.mail_server.refuse_with(None);
    // The same again would not help, so it is not tried.
    assert!(world.digests_at(90).await.is_empty());
    world.add(&world.sam, &shopping(), "eggs").await;
    let mails = world.digests_at(120).await;
    assert_eq!(mails.len(), 1);
    let text = plain_text(&mails[0]);
    assert!(text.starts_with("14:00 to 16:00"));
    assert!(text.contains("milk") && text.contains("eggs"));
}

#[tokio::test]
async fn who_is_removed_while_a_digest_waits_gets_none() {
    let world = world().await;
    world.set_minutes_after_two(5);
    world.add(&world.sam, &shopping(), "milk").await;
    world.mail_server.refuse_with(Some("451 later\r\n"));
    assert!(world.digests_at(60).await.is_empty());
    world.mail_server.refuse_with(None);
    world.set_minutes_after_two(62);
    // After the list of people was read, while the digest of somebody else was sent.
    world.identity.remove_person(&world.robin).unwrap();
    world.digests.look_after(&world.robin).await.unwrap();
    assert!(world.mail_server.take().is_empty());
}

#[tokio::test]
async fn the_night_waits_and_one_email_holds_all_of_it() {
    let world = world().await;
    // 22:30.
    world.set_minutes_after_two(8 * 60 + 30);
    world.digests.send_due().await.unwrap();
    world.add(&world.sam, &shopping(), "milk").await;
    for hour in 9..17 {
        assert!(world.digests_at(hour * 60).await.is_empty(), "{hour}");
    }
    // 07:00 the next day.
    let mails = world.digests_at(17 * 60).await;
    assert_eq!(mails.len(), 1);
    assert!(plain_text(&mails[0]).contains("Mon 22:30  Sam added milk to Shopping"));
}

#[tokio::test]
async fn switched_off_nothing_goes_and_later_it_starts_anew() {
    let world = world().await;
    world.choose(&world.robin, "off");
    world.set_minutes_after_two(5);
    world.add(&world.sam, &shopping(), "milk").await;
    assert!(world.digests_at(60).await.is_empty());
    world.choose(&world.robin, "daily");
    assert!(world.digests_at(61).await.is_empty());
    world.set_minutes_after_two(90);
    world.add(&world.sam, &shopping(), "eggs").await;
    // 08:00 the next day, the time until a person chooses one.
    assert!(world.digests_at(HOUR / MINUTE * 18 - 1).await.is_empty());
    let mails = world.digests_at(HOUR / MINUTE * 18).await;
    let text = plain_text(&mails[0]);
    assert!(text.contains("eggs") && !text.contains("milk"));
    assert!(text.starts_with("Monday 15:01 to Tuesday 08:00"));
}

#[tokio::test]
async fn a_login_code_never_leaves_the_house_in_a_digest() {
    let world = world().await;
    world.set_minutes_after_two(5);
    world.new_email(
        Some(&world.robin),
        "mail-1",
        "Shop",
        "Your code is 482913",
        "<1@shop>",
    );
    // Found by nobody, as the digits are not the usual ones.
    let robin = Some(&world.robin);
    world.new_email(robin, "mail-4", "Post", "Login code ４８２９", "<4@post>");
    world.new_email(robin, "mail-5", "Dentist", "Friday at 14:30", "<5@dentist>");
    // Nobody looks for a code in an email of the household, so any digit is a doubt, and
    // so is a word for a code.
    world.new_email(None, "mail-2", "Bank", "k3x9p2 to go on", "<2@bank>");
    world.new_email(None, "mail-3", "School", "Parent evening", "<3@school>");
    world.new_email(
        None,
        "mail-6",
        "Club",
        "Verification code: QXMRTP",
        "<6@club>",
    );
    for title in ["Your sign-in code is 771204", "Dentist at 09:15"] {
        world
            .notifications
            .post_to_person(world.robin.clone(), title, "");
    }
    let text = plain_text(&world.digests_at(60).await[0]);
    for sender in ["Shop", "Post", "Dentist", "Bank", "School", "Club"] {
        assert!(text.contains(&format!("Email from {sender}")), "{text}");
    }
    for code in ["482913", "４８２９", "k3x9p2", "QXMRTP", "771204"] {
        assert!(!text.contains(code), "{code} is in {text}");
    }
    for shown in [
        "Friday at 14:30",
        "Parent evening",
        "A notification",
        "Dentist at 09:15",
    ] {
        assert!(text.contains(shown), "{shown} is not in {text}");
    }
}
