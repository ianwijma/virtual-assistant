//! The email service through the real database, vault and registry.

use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_core::notifications::{FixedOffsetCalendar, MemoryDirectory};
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::email::{
    EmailMailboxSet, EmailMailboxesList, EmailNotificationLevel, ImapSecurity, SmtpSecurity,
};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::{Envelope, Message, MessageId};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::{EmailService, NoEmailAi, app_password_name};
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::notifications::{DeviceSender, NotificationService};
use crate::vault::Vault;

const APP_PASSWORD: &str = "abcd-efgh-ijkl-mnop";

struct NoDevices;

impl DeviceSender for NoDevices {
    fn send(&self, _device: &DeviceId, _envelope: Envelope) {}
}

struct World {
    service: EmailService,
    vault: Vault,
    replies: UnboundedReceiver<Command>,
    _dir: tempfile::TempDir,
}

fn actor(person: &str, role: Role) -> Actor {
    Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId(person.into())),
        role: Some(role),
    }
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let database = Database::open_in_memory().unwrap();
    database
        .with(|connection| {
            connection.execute(
                "INSERT INTO people (person_id, email, role, invited_at) \
                 VALUES ('ann', 'ann@example.com', 'admin', 0), \
                 ('bob', 'bob@example.com', 'member', 0)",
                [],
            )
        })
        .unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let vault = Vault::open(dir.path().join("vault.json")).unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    registry.set_device(connection, DeviceId("d1".into()));
    let notifications = Arc::new(
        NotificationService::new(
            database.clone(),
            clock.clone(),
            Arc::new(MemoryDirectory::new()),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            Arc::new(NoDevices),
        )
        .unwrap(),
    );
    let service = EmailService::new(
        database,
        clock,
        vault.clone(),
        registry,
        notifications,
        Arc::new(NoEmailAi),
    );
    World {
        service,
        vault,
        replies,
        _dir: dir,
    }
}

impl World {
    async fn send<M: Message>(&mut self, actor: &Actor, message: M) -> Envelope {
        let envelope = Envelope::new(MessageId(1), &message).unwrap();
        assert!(self.service.handle(actor, &envelope).await.unwrap());
        match self.replies.try_recv().unwrap() {
            Command::Send(reply) => reply,
            other => panic!("not a reply: {other:?}"),
        }
    }
}

fn new_mailbox() -> EmailMailboxSet {
    EmailMailboxSet {
        mailbox_id: None,
        owner_person_id: PersonId("bob".into()),
        email_address: "bob@example.com".into(),
        imap_host: "imap.example.com".into(),
        imap_port: 993,
        imap_security: ImapSecurity::Tls,
        smtp_host: "smtp.example.com".into(),
        smtp_port: 465,
        smtp_security: SmtpSecurity::Tls,
        login_name: "bob@example.com".into(),
        notification_level: EmailNotificationLevel::Title,
        kept_for_days: 7,
        app_password: Some(APP_PASSWORD.into()),
    }
}

#[tokio::test]
async fn an_admin_sets_a_mailbox_and_its_password_never_comes_back() {
    let mut world = world();
    let admin = actor("ann", Role::Admin);
    let member = actor("bob", Role::Member);

    let refused = world.send(&member, new_mailbox()).await;
    assert_eq!(refused.kind, "permission.denied");
    assert!(world.vault.names().is_empty());

    let saved = world.send(&admin, new_mailbox()).await;
    let listed = world.send(&admin, EmailMailboxesList {}).await;
    assert_eq!(listed.kind, "email.mailboxes");
    let mailbox = &listed.body["mailboxes"][0];
    assert_eq!(listed.body["mailboxes"].as_array().unwrap().len(), 1);
    assert_eq!(mailbox["owner_person_id"], "bob");
    assert_eq!(mailbox["imap_host"], "imap.example.com");
    assert_eq!(mailbox["imap_security"], "tls");
    assert_eq!(mailbox["notification_level"], "title");
    assert_eq!(mailbox["has_app_password"], true);
    let mailbox_id = mailbox["mailbox_id"].as_str().unwrap();
    assert_eq!(
        world.vault.get(&app_password_name(mailbox_id)).as_deref(),
        Some(APP_PASSWORD)
    );
    for reply in [saved, listed] {
        assert!(!reply.to_json().unwrap().contains(APP_PASSWORD));
    }
}
