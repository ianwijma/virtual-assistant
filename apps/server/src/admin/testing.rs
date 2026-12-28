//! An [`Admin`] over an in-memory database, for the tests of the admin handlers.

use std::sync::{Arc, Mutex};

use heem_core::fakes::FakeClock;
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::{Envelope, Message, MessageId};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::Admin;
use crate::access_log::AccessLog;
use crate::assistants::AssistantStore;
use crate::connection::{Command, Registry};
use crate::conversation::AiProviders;
use crate::db::Database;
use crate::db::event_log::SqliteEventLog;
use crate::feedback::{
    DeviceDetails, FeedbackService, GitHubIssues, KeepReport, ReportAttachments, ReportNotifier,
};
use crate::identity::Identity;
use crate::pairing::{DeviceInvites, SignInCodes};
use crate::settings::{DeviceAccessOwners, SettingsService};
use crate::vault::Vault;

struct NoReportAttachments;

#[async_trait::async_trait]
impl ReportAttachments for NoReportAttachments {
    async fn device_details(&self, _actor: &Actor) -> DeviceDetails {
        DeviceDetails::default()
    }

    fn server_log_lines(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Stores the report and tells nobody.
struct NoNotifier(Database);

impl ReportNotifier for NoNotifier {
    fn report_filed(
        &self,
        _title: &str,
        _body: &str,
        _report_key: &str,
        keep: &mut KeepReport<'_>,
    ) -> Result<(), PortError> {
        self.0.with(|connection| {
            let transaction = connection.transaction()?;
            keep(&transaction)?;
            transaction.commit()
        })
    }

    fn reports_changed(&self) {}
}

/// An admin handler, and the device its replies go to.
pub struct Harness {
    pub admin: Admin,
    /// An admin, on the connected device.
    pub as_admin: Actor,
    /// A member, on the connected device.
    pub as_member: Actor,
    /// The time the admin handler sees.
    pub clock: Arc<FakeClock>,
    replies: Mutex<UnboundedReceiver<Command>>,
    _dir: tempfile::TempDir,
}

impl Harness {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let database = Database::open_in_memory().unwrap();
        let fake_clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let clock: Arc<dyn Clock> = fake_clock.clone();
        let identity = Identity::new(database.clone(), clock.clone());
        let event_log = Arc::new(SqliteEventLog::new(
            database.clone(),
            Arc::new(identity.clone()),
            clock.clone(),
        ));
        let vault = Vault::open(dir.path().join("vault.json")).unwrap();
        let vault_for_providers = vault.clone();
        let registry = Arc::new(Registry::new());
        let (commands, replies) = unbounded_channel();
        let connection = registry.register(commands);
        registry.set_device(connection, DeviceId("d1".into()));
        registry.set_host(connection, "heem.local".into());
        let admin = Admin::new(
            identity.clone(),
            registry,
            Arc::new(AssistantStore::new(database.clone(), clock.clone())),
            Arc::new(SettingsService::new(
                database.clone(),
                event_log,
                clock.clone(),
                Arc::new(DeviceAccessOwners::new(Arc::new(identity))),
            )),
            vault.clone(),
            Arc::new(FeedbackService::new(
                database.clone(),
                clock.clone(),
                Arc::new(NoReportAttachments),
                Arc::new(NoNotifier(database.clone())),
                vault,
                // Nothing listens there: no test reaches the real GitHub.
                Arc::new(GitHubIssues::new("http://127.0.0.1:1")),
                dir.path(),
            )),
            Arc::new(SignInCodes::new(database.clone(), clock.clone())),
            DeviceInvites::new(database.clone(), clock.clone()),
            database.clone(),
            clock.clone(),
            dir.path().to_path_buf(),
            vec!["lists".into(), "timers".into()],
            AiProviders::new(vault_for_providers),
            AccessLog::new(database, clock),
        );
        let actor = |person: &str, role| Actor {
            device: DeviceId("d1".into()),
            person: Some(PersonId(person.into())),
            role: Some(role),
        };
        Self {
            admin,
            as_admin: actor("ann", Role::Admin),
            as_member: actor("bob", Role::Member),
            clock: fake_clock,
            replies: Mutex::new(replies),
            _dir: dir,
        }
    }

    /// Send a message as `actor`. Panics when the message is not an admin message.
    pub async fn send<M: Message>(&self, actor: &Actor, message: M) {
        let envelope = Envelope::new(MessageId(1), &message).unwrap();
        assert!(self.admin.handle(actor, &envelope).await.unwrap());
    }

    /// The next command sent to the connection, a reply or not. Panics when there is none.
    pub fn next_command(&self) -> Command {
        self.replies.lock().unwrap().try_recv().unwrap()
    }

    /// The next reply sent to the device. Panics when there is none.
    pub fn next(&self) -> Envelope {
        loop {
            match self.replies.lock().unwrap().try_recv().unwrap() {
                Command::Send(envelope) => return envelope,
                Command::Wake | Command::PeopleChanged => {}
                other => panic!("not a reply: {other:?}"),
            }
        }
    }
}
