//! The email service through the real database, vault and registry.

use std::sync::Arc;

use async_trait::async_trait;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{FixedOffsetCalendar, MemoryDirectory};
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::email::{
    EmailLoginCodeGet, EmailMailboxSet, EmailMailboxesList, EmailNotificationLevel, ImapSecurity,
    SmtpSecurity,
};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{Notification, NotificationOwner};
use heem_protocol::{Envelope, Message, MessageId};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use heem_core::fakes::FakePermissionCheck;
use heem_core::ports::ai::ToolCall;
use heem_modules::{AssistantModules, Caller, Gateway, ToolOutcome};
use heem_protocol::ids::AssistantId;

use super::testing::{FakeImap, FakeSmtp};
use super::{EmailAi, EmailService, NoEmailAi, app_password_name, email_tools};
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::notifications::{DeviceSender, NotificationService};
use crate::vault::Vault;

const APP_PASSWORD: &str = "abcd-efgh-ijkl-mnop";

struct NoDevices;

impl DeviceSender for NoDevices {
    fn send(&self, _device: &DeviceId, _envelope: Envelope) {}
}

/// An AI with fixed answers.
struct FakeAi {
    summary: Option<String>,
    login_code: Option<String>,
}

#[async_trait]
impl EmailAi for FakeAi {
    async fn summarise(&self, _email_text: &str) -> Option<String> {
        self.summary.clone()
    }

    async fn find_login_code(&self, _email_text: &str) -> Option<String> {
        self.login_code.clone()
    }
}

struct World {
    service: Arc<EmailService>,
    notifications: Arc<NotificationService>,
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
    world_with(Arc::new(NoEmailAi))
}

fn world_with(ai: Arc<dyn EmailAi>) -> World {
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
    let service = Arc::new(EmailService::new(
        database,
        clock,
        vault.clone(),
        registry,
        notifications.clone(),
        ai,
    ));
    World {
        service,
        notifications,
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

impl World {
    /// Set up Bob's mailbox on the fake server. Returns its id.
    async fn watch(&mut self, imap: &FakeImap, level: EmailNotificationLevel) -> String {
        let reply = self
            .send(
                &actor("ann", Role::Admin),
                EmailMailboxSet {
                    imap_host: "127.0.0.1".into(),
                    imap_port: imap.port,
                    imap_security: ImapSecurity::None,
                    notification_level: level,
                    ..new_mailbox()
                },
            )
            .await;
        reply.body["mailboxes"][0]["mailbox_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// What Bob's list holds, newest first.
    fn bobs_notifications(&self) -> Vec<Notification> {
        let bob = PersonId("bob".into());
        self.notifications.list_for(
            &NotificationOwner::Person {
                person: bob.clone(),
            },
            Some(&bob),
        )
    }
}

/// Check the mailbox, add an email, check again: the one notification.
async fn notification_of_new_email(
    level: EmailNotificationLevel,
    ai: Arc<dyn EmailAi>,
) -> Notification {
    let mut world = world_with(ai);
    let imap = FakeImap::start().await;
    imap.add(
        "Old <old@example.com>",
        "Already there",
        "Before the watch.",
    );
    let mailbox_id = world.watch(&imap, level).await;

    assert_eq!(world.service.check_mailbox(&mailbox_id).await.unwrap(), 0);
    assert!(world.bobs_notifications().is_empty());

    imap.add(
        "Carol <carol@example.com>",
        "Lunch tomorrow",
        "Shall we eat at noon?",
    );
    assert_eq!(world.service.check_mailbox(&mailbox_id).await.unwrap(), 1);
    assert_eq!(world.service.check_mailbox(&mailbox_id).await.unwrap(), 0);
    let mut notifications = world.bobs_notifications();
    assert_eq!(notifications.len(), 1);
    notifications.remove(0)
}

#[tokio::test]
async fn a_title_notification_names_the_sender_and_the_subject() {
    let notification =
        notification_of_new_email(EmailNotificationLevel::Title, Arc::new(NoEmailAi)).await;
    assert!(notification.title.contains("Carol"));
    assert!(notification.body.contains("Lunch tomorrow"));
}

#[tokio::test]
async fn a_least_notification_only_says_there_is_a_new_email() {
    let notification =
        notification_of_new_email(EmailNotificationLevel::Least, Arc::new(NoEmailAi)).await;
    let text = format!("{} {}", notification.title, notification.body);
    assert!(text.contains("You have a new email"));
    assert!(!text.contains("Lunch tomorrow"));
    assert!(!text.contains("Carol"));
}

#[tokio::test]
async fn a_summary_notification_carries_the_summary_of_the_ai() {
    let ai = FakeAi {
        summary: Some("Carol suggests lunch at noon.".into()),
        login_code: None,
    };
    let notification =
        notification_of_new_email(EmailNotificationLevel::Summary, Arc::new(ai)).await;
    assert_eq!(notification.body, "Carol suggests lunch at noon.");
}

#[tokio::test]
async fn a_reply_is_sent_only_after_approval_and_is_read_back() {
    let mut world = world();
    let imap = FakeImap::start().await;
    let smtp = FakeSmtp::start().await;
    let reply = world
        .send(
            &actor("ann", Role::Admin),
            EmailMailboxSet {
                imap_host: "127.0.0.1".into(),
                imap_port: imap.port,
                imap_security: ImapSecurity::None,
                smtp_host: "127.0.0.1".into(),
                smtp_port: smtp.port,
                smtp_security: SmtpSecurity::None,
                ..new_mailbox()
            },
        )
        .await;
    let mailbox_id = reply.body["mailboxes"][0]["mailbox_id"].as_str().unwrap();
    world.service.check_mailbox(mailbox_id).await.unwrap();
    imap.add("Carol <carol@example.com>", "Lunch tomorrow", "Noon?");
    world.service.check_mailbox(mailbox_id).await.unwrap();

    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    for tool in email_tools(world.service.clone()) {
        gateway.register(tool);
    }
    let caller = Caller {
        actor: actor("bob", Role::Member),
        assistant: AssistantId("assistant-1".into()),
        assistant_modules: AssistantModules::All,
        guest_assistant: false,
        capabilities: Default::default(),
    };
    let call = ToolCall {
        id: "call-1".into(),
        name: "email_reply".into(),
        args: serde_json::json!({ "text": "Noon is fine." }),
    };

    let read_back = gateway.approval_read_back(&caller, &call).unwrap();
    assert!(read_back.contains("carol@example.com"));
    assert!(read_back.contains("Re: Lunch tomorrow"));
    assert!(read_back.contains("Noon is fine."));

    let outcome = gateway.call(&caller, &call).await;
    assert!(
        matches!(outcome, ToolOutcome::NeedsApproval { .. }),
        "{outcome:?}"
    );
    assert!(smtp.messages().is_empty());

    let outcome = gateway.call_approved(&caller, &call).await;
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
    let sent = smtp.messages();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("To: <carol@example.com>"));
    assert!(sent[0].contains("Subject: Re: Lunch tomorrow"));
    assert!(sent[0].contains("In-Reply-To: <1@example.com>"));
    assert!(sent[0].contains("Noon is fine."));
}

#[tokio::test]
async fn only_the_owner_gets_the_login_code_of_an_email() {
    let mut world = world();
    let imap = FakeImap::start().await;
    let mailbox_id = world.watch(&imap, EmailNotificationLevel::Title).await;
    world.service.check_mailbox(&mailbox_id).await.unwrap();
    imap.add(
        "Shop <shop@example.com>",
        "Sign in",
        "Your verification code is 482913. It expires soon.",
    );
    world.service.check_mailbox(&mailbox_id).await.unwrap();
    let notification_id = world.bobs_notifications()[0].notification_id.clone();

    let ask = EmailLoginCodeGet { notification_id };
    let own = world.send(&actor("bob", Role::Member), ask.clone()).await;
    assert_eq!(own.kind, "email.login_code");
    assert_eq!(own.body["login_code"], "482913");
    let other = world.send(&actor("ann", Role::Admin), ask).await;
    assert_eq!(other.body["login_code"], serde_json::Value::Null);
}
