//! Signing in with a fake Google on this machine.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use heem_core::fakes::FakeClock;
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::Envelope;
use heem_protocol::google_sign_in::{
    GoogleAccountLinkCancel, GoogleAccountLinkCheck, GoogleAccounts, GoogleRefusedReason,
    GoogleSettings, GoogleSettingsWrite,
};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceKind, RefusedReason};
use heem_protocol::{Message, MessageId};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::google::account_of;
use super::{Checked, GoogleSignIn};
use crate::bootstrap::HouseholdCalendar;
use crate::bootstrap::notifications::{RegistryDeviceSender, TableDirectory};
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::identity::{Identity, NewDevice};
use crate::notifications::NotificationService;
use crate::vault::Vault;

const NOW: i64 = 1_798_459_200_000;
const CLIENT_ID: &str = "123-abc.apps.googleusercontent.com";

fn id_token(claims: &Value) -> String {
    format!("x.{}.x", URL_SAFE_NO_PAD.encode(claims.to_string()))
}

fn claims(id: &str, email: &str) -> Value {
    json!({
        "iss": "https://accounts.google.com",
        "aud": CLIENT_ID,
        "exp": NOW / 1000 + 3600,
        "sub": id,
        "email": email,
        "email_verified": true,
    })
}

/// What the fake Google answers to the next questions: an account, or an error.
type Next = Arc<Mutex<Result<Value, &'static str>>>;

async fn device_code(body: String) -> Response {
    if body.contains("client_id=123-abc") {
        json!({
            "device_code": "secret-device-code",
            "user_code": "GQVQ-JKEC",
            "verification_url": "https://www.google.com/device",
            "expires_in": 1800,
            "interval": 5,
        })
        .to_string()
        .into_response()
    } else {
        let error = json!({"error": "invalid_client"}).to_string();
        (StatusCode::UNAUTHORIZED, error).into_response()
    }
}

/// Holds the answers of the fake Google back.
#[derive(Clone, Default)]
struct Gate {
    is_asked: Arc<Notify>,
    /// Locked: nothing is answered.
    closed: Arc<tokio::sync::Mutex<()>>,
}

async fn token(State((next, gate)): State<(Next, Gate)>, body: String) -> Response {
    assert!(body.contains("client_secret=app-secret"));
    assert!(body.contains("device_code=secret-device-code"));
    gate.is_asked.notify_one();
    let _open = gate.closed.lock().await;
    match &*next.lock().unwrap() {
        Ok(claims) => json!({"access_token": "x", "id_token": id_token(claims)})
            .to_string()
            .into_response(),
        Err(error) => {
            let error = json!({"error": error}).to_string();
            (StatusCode::PRECONDITION_REQUIRED, error).into_response()
        }
    }
}

struct World {
    google: Arc<GoogleSignIn>,
    next: Next,
    gate: Gate,
    clock: Arc<FakeClock>,
    identity: Identity,
    replies: UnboundedReceiver<Command>,
    sam: PersonId,
    robin: PersonId,
    _dir: tempfile::TempDir,
}

/// Sam is an admin at `sam@gmail.com`, and Robin has an address that is not Google's.
async fn world() -> World {
    let next: Next = Arc::new(Mutex::new(Err("authorization_pending")));
    let gate = Gate::default();
    let app = Router::new()
        .route("/device/code", post(device_code))
        .route("/token", post(token))
        .with_state((next.clone(), gate.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(NOW)));
    let identity = Identity::new(db.clone(), clock.clone());
    let sam = identity
        .create_first_admin("sam@gmail.com")
        .unwrap()
        .unwrap()
        .id;
    let robin = identity
        .invite_person("robin@home.example", heem_protocol::people::Role::Member)
        .unwrap()
        .id;
    for (id, person) in [("panel", &robin), ("sam-panel", &sam)] {
        let device = NewDevice {
            id: DeviceId(id.into()),
            kind: DeviceKind::Personal,
            person: Some(person.clone()),
            name: "Browser".into(),
            room: None,
            capabilities: Capabilities::default(),
        };
        identity.register_device(device).unwrap();
    }
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    registry.set_device(connection, DeviceId("panel".into()));
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            clock.clone(),
            Arc::new(TableDirectory::new(db.clone())),
            Arc::new(HouseholdCalendar::new()),
            Arc::new(RegistryDeviceSender::new(registry.clone())),
        )
        .unwrap(),
    );
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().join("vault.json")).unwrap();
    let mut google = GoogleSignIn::new(
        db,
        vault,
        identity.clone(),
        notifications,
        registry,
        clock.clone(),
    );
    google.base_url = base_url;
    World {
        google: Arc::new(google),
        next,
        gate,
        clock,
        identity,
        replies,
        sam,
        robin,
        _dir: dir,
    }
}

impl World {
    async fn send<M: Message>(&mut self, role: Role, message: &M) -> Envelope {
        let person = match role {
            Role::Admin => &self.sam,
            _ => &self.robin,
        };
        let actor = Actor {
            device: DeviceId("panel".into()),
            person: Some(person.clone()),
            role: Some(role),
        };
        let envelope = Envelope::new(MessageId(1), message).unwrap();
        assert!(self.google.handle(&actor, &envelope).await);
        match self.replies.try_recv().unwrap() {
            Command::Send(reply) => reply,
            _ => panic!("not a reply"),
        }
    }

    async fn set_up(&mut self) {
        let settings = GoogleSettingsWrite {
            client_id: Some(CLIENT_ID.into()),
            client_secret: Some("app-secret".into()),
        };
        let reply = self.send(Role::Admin, &settings).await;
        let settings: GoogleSettings = reply.decode().unwrap().unwrap();
        assert!(settings.has_client_secret);
        assert!(!reply.body.to_string().contains("app-secret"));
    }

    /// The person is done on Google's page with this account.
    fn chosen(&self, id: &str, email: &str) {
        *self.next.lock().unwrap() = Ok(claims(id, email));
    }

    /// Check a link from the person's own browser.
    async fn check_link(&self, person: &PersonId, token: &str) -> Checked<GoogleAccounts> {
        let device = if *person == self.robin {
            "panel"
        } else {
            "sam-panel"
        };
        let device = DeviceId(device.into());
        self.google.check_link(&device, person, token).await
    }

    /// Sign in with what Google answers now: who it is, or why not.
    async fn sign_in(&self) -> Result<PersonId, GoogleRefusedReason> {
        let code = self.google.start_sign_in().await?;
        self.clock.advance(5000);
        match self.google.check_sign_in(&code.attempt_token).await {
            Checked::Done(person) => Ok(person.id),
            Checked::Refused(reason) => Err(reason),
            Checked::Waiting => panic!("still waiting"),
        }
    }
}

#[tokio::test]
async fn a_person_signs_in_with_the_google_account_of_their_address() {
    let mut world = world().await;
    assert_eq!(world.sign_in().await, Err(GoogleRefusedReason::NotSetUp));
    world.set_up().await;
    let code = world.google.start_sign_in().await.unwrap();
    assert_eq!(code.user_code, "GQVQ-JKEC");
    let check = || world.google.check_sign_in(&code.attempt_token);
    world.clock.advance(5000);
    assert_eq!(check().await, Checked::Waiting);
    world.chosen("g-sam", "Sam@gmail.com");
    // Google is not asked more often than it wants.
    assert_eq!(check().await, Checked::Waiting);
    world.clock.advance(5000);
    assert!(matches!(check().await, Checked::Done(person) if person.id == world.sam));

    // The answer is there for a device that lost its connection, for a short while.
    assert!(matches!(check().await, Checked::Done(_)));
    world.clock.advance(3 * 60 * 1000);
    assert_eq!(
        check().await,
        Checked::Refused(GoogleRefusedReason::Expired)
    );

    world.chosen("g-stranger", "stranger@gmail.com");
    let unknown = Err(GoogleRefusedReason::UnknownAccount);
    assert_eq!(world.sign_in().await, unknown);
    // Google does not hand out this address, so it proves nothing by itself.
    world.chosen("g-robin", "robin@home.example");
    assert_eq!(world.sign_in().await, unknown);
}

#[tokio::test]
async fn a_linked_account_signs_in_its_person_until_it_is_unlinked() {
    let mut world = world().await;
    world.set_up().await;
    let code = world.google.start(Some(world.robin.clone())).await.unwrap();
    world.chosen("g-robin", "robin.private@gmail.com");
    world.clock.advance(5000);
    // The token of a link signs nobody in, and links to nobody else.
    let expired = GoogleRefusedReason::Expired;
    assert_eq!(
        world.google.check_sign_in(&code.attempt_token).await,
        Checked::Refused(expired)
    );
    let other = world.check_link(&world.sam, &code.attempt_token);
    assert_eq!(other.await, Checked::Refused(expired));
    let linked = world.check_link(&world.robin, &code.attempt_token);
    let Checked::Done(GoogleAccounts { accounts, .. }) = linked.await else {
        panic!("not linked");
    };
    assert_eq!(accounts[0].account_email, "robin.private@gmail.com");
    assert_eq!(world.sign_in().await.as_ref(), Ok(&world.robin));

    // Nobody else can link it, nor the account of Sam's own address.
    for (person, id, email) in [
        (&world.sam, "g-robin", "robin.private@gmail.com"),
        (&world.robin, "g-sam", "sam@gmail.com"),
    ] {
        world.chosen(id, email);
        let code = world.google.start(Some(person.clone())).await.unwrap();
        world.clock.advance(5000);
        assert_eq!(
            world.check_link(person, &code.attempt_token).await,
            Checked::Refused(GoogleRefusedReason::AccountTaken)
        );
    }

    world.chosen("g-robin", "robin.private@gmail.com");
    world.google.store.unlink(&world.robin, "g-robin").unwrap();
    let unknown = Err(GoogleRefusedReason::UnknownAccount);
    assert_eq!(world.sign_in().await, unknown);
    // Somebody who was removed does not get in.
    world.chosen("g-sam", "sam@gmail.com");
    assert_eq!(world.sign_in().await.as_ref(), Ok(&world.sam));
    let second = world
        .identity
        .invite_person("kim@gmail.com", heem_protocol::people::Role::Member)
        .unwrap()
        .id;
    world.identity.remove_person(&second).unwrap();
    world.chosen("g-kim", "kim@gmail.com");
    assert_eq!(world.sign_in().await, unknown);
}

#[tokio::test]
async fn an_attempt_links_once_also_when_it_is_checked_again() {
    let mut world = world().await;
    world.set_up().await;
    let code = world.google.start(Some(world.robin.clone())).await.unwrap();
    world.chosen("g-robin", "robin.private@gmail.com");
    world.clock.advance(5000);
    let check = || world.check_link(&world.robin, &code.attempt_token);
    assert!(matches!(check().await, Checked::Done(linked) if linked.accounts.len() == 1));
    world.google.store.unlink(&world.robin, "g-robin").unwrap();
    assert!(matches!(check().await, Checked::Done(linked) if linked.accounts.is_empty()));
    let unknown = Err(GoogleRefusedReason::UnknownAccount);
    assert_eq!(world.sign_in().await, unknown);
}

#[tokio::test]
async fn a_sign_in_registers_one_device_and_none_once_google_is_turned_off() {
    let mut world = world().await;
    world.set_up().await;
    world.chosen("g-sam", "sam@gmail.com");
    let first = world.google.start_sign_in().await.unwrap().attempt_token;
    let second = world.google.start_sign_in().await.unwrap().attempt_token;
    world.clock.advance(5000);
    // Two connections hear of the same sign-in: the second after a lost one.
    for token in [&first, &first, &second] {
        let checked = world.google.check_sign_in(token).await;
        assert!(matches!(checked, Checked::Done(_)));
    }
    // Naming the device may take a while.
    world.clock.advance(10 * 60 * 1000);
    world.google.start_sign_in().await.unwrap();
    // Asking does not use it up, nor does a device that is refused or not written: it is
    // tried again.
    assert!(world.google.sign_in_stands(&first).await);
    let online = RefusedReason::DeviceIsOnline;
    let refused = world.google.register_with::<()>(&first, || Ok(Err(online)));
    assert_eq!(refused, Ok(Err(online)));
    let failed = || Err(PortError::other("the disk is full"));
    assert!(world.google.register_with::<()>(&first, failed).is_err());
    assert!(world.google.sign_in_stands(&first).await);
    let registered = world.google.register_with(&first, || Ok(Ok("device")));
    assert_eq!(registered, Ok(Ok("device")));
    assert!(!world.google.sign_in_stands(&first).await);
    let expired = GoogleRefusedReason::Expired;
    let again = world.google.check_sign_in(&first).await;
    assert_eq!(again, Checked::Refused(expired));

    let off = GoogleSettingsWrite {
        client_id: None,
        client_secret: None,
    };
    // Turned off after the sign-in was looked at, and before its device is written.
    assert!(world.google.sign_in_stands(&second).await);
    world.send(Role::Admin, &off).await;
    let late = world
        .google
        .register_with::<()>(&second, || panic!("nothing is written"));
    assert_eq!(late, Ok(Err(RefusedReason::Expired)));
    assert!(!world.google.sign_in_stands(&second).await);
    let again = world.google.check_sign_in(&second).await;
    assert!(matches!(again, Checked::Refused(_)));
}

#[tokio::test]
async fn an_accepted_sign_in_ends_after_an_hour() {
    let mut world = world().await;
    world.set_up().await;
    world.chosen("g-sam", "sam@gmail.com");
    let token = world.google.start_sign_in().await.unwrap().attempt_token;
    world.clock.advance(5000);
    let checked = world.google.check_sign_in(&token).await;
    assert!(matches!(checked, Checked::Done(_)));
    assert!(world.google.sign_in_stands(&token).await);
    world.clock.advance(61 * 60 * 1000);
    assert!(!world.google.sign_in_stands(&token).await);
}

#[tokio::test]
async fn a_link_ends_with_the_device_and_with_the_person_that_asked() {
    for is_person_removed in [false, true] {
        let mut world = world().await;
        world.set_up().await;
        let code = world.google.start(Some(world.robin.clone())).await.unwrap();
        world.chosen("g-robin", "robin.private@gmail.com");
        world.clock.advance(5000);
        let closed = world.gate.closed.clone().lock_owned().await;
        let check = world.check_link(&world.robin, &code.attempt_token);
        let meanwhile = async {
            world.gate.is_asked.notified().await;
            if is_person_removed {
                world.identity.remove_person(&world.robin).unwrap();
            } else {
                let panel = DeviceId("panel".into());
                assert!(world.identity.revoke_device(&panel).unwrap());
            }
            drop(closed);
        };
        let (checked, ()) = tokio::join!(check, meanwhile);
        let expired = GoogleRefusedReason::Expired;
        assert_eq!(checked, Checked::Refused(expired));
        assert_eq!(world.google.store.accounts_of(&world.robin).unwrap(), []);
    }
}

#[tokio::test]
async fn a_link_that_is_cancelled_while_google_is_asked_links_nothing() {
    let mut world = world().await;
    world.set_up().await;
    let code = world.google.start(Some(world.robin.clone())).await.unwrap();
    world.chosen("g-robin", "robin.private@gmail.com");
    world.clock.advance(5000);
    let actor = Actor {
        device: DeviceId("panel".into()),
        person: Some(world.robin.clone()),
        role: Some(Role::Member),
    };
    let attempt_token = code.attempt_token;
    let check = GoogleAccountLinkCheck {
        attempt_token: attempt_token.clone(),
    };
    let check = Envelope::new(MessageId(1), &check).unwrap();
    let cancel = GoogleAccountLinkCancel { attempt_token };
    let cancel = Envelope::new(MessageId(2), &cancel).unwrap();

    let closed = world.gate.closed.clone().lock_owned().await;
    assert!(world.google.handle(&actor, &check).await);
    world.gate.is_asked.notified().await;
    assert!(world.google.handle(&actor, &cancel).await);
    drop(closed);
    let Some(Command::Send(reply)) = world.replies.recv().await else {
        panic!("not a reply");
    };
    assert_eq!(reply.kind, "signin.google_refused");
    assert_eq!(world.google.store.accounts_of(&world.robin).unwrap(), []);
}

#[tokio::test]
async fn only_an_admin_sets_google_up() {
    let mut world = world().await;
    let wrong = GoogleSettingsWrite {
        client_id: Some("robin@gmail.com".into()),
        client_secret: Some("app-secret".into()),
    };
    assert_eq!(
        world.send(Role::Member, &wrong).await.kind,
        "permission.denied"
    );
    assert_eq!(world.send(Role::Admin, &wrong).await.kind, "admin.refused");
    assert!(!world.google.is_set_up());
    world.set_up().await;
    assert!(world.google.is_set_up());
    let nothing = GoogleSettingsWrite {
        client_id: None,
        client_secret: None,
    };
    world.send(Role::Admin, &nothing).await;
    assert!(!world.google.is_set_up());
}

#[test]
fn a_token_for_another_app_or_from_somebody_else_is_refused() {
    let read = |field: &str, value: Value| {
        let mut claims = claims("g-1", "sam@gmail.com");
        claims[field] = value;
        account_of(&id_token(&claims), CLIENT_ID, Timestamp(NOW))
    };
    assert!(read("sub", json!("g-1")).unwrap().is_address_certain);
    assert!(read("aud", json!("another-app")).is_err());
    assert!(read("iss", json!("https://evil.example")).is_err());
    assert!(read("exp", json!(NOW / 1000 - 3600)).is_err());
    assert!(
        !read("email_verified", json!(false))
            .unwrap()
            .is_address_certain
    );
}
