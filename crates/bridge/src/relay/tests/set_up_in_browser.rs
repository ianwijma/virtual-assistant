//! What the web app's relay does more: it holds a grant the browser did not
//! store, and asks whether its tab may still connect.

use heem_core::fakes::{MemoryLastPage, MemorySignIn, memory_sync_stores};
use heem_protocol::ids::PersonId;
use heem_protocol::sync::Follow;

use super::*;

const ADDRESS: &str = "wss://example/connection";

/// A sign-in store that keeps nothing while it is full.
#[derive(Default)]
struct FullSignIn {
    kept: MemorySignIn,
    is_full: AtomicBool,
}

#[async_trait::async_trait]
impl SignInStore for FullSignIn {
    async fn kept(&self) -> Result<Option<KeptSignIn>, PortError> {
        self.kept.kept().await
    }

    async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError> {
        if self.is_full.load(Ordering::SeqCst) {
            return Err(PortError::other("full"));
        }
        self.kept.keep(sign_in).await
    }

    async fn forget(&self) -> Result<(), PortError> {
        self.kept.forget().await
    }
}

fn from_ui(kind: &str, id: u32) -> String {
    format!(r#"{{"type":"{kind}","id":{id},"body":{{}}}}"#)
}

/// The last message of this type that the UI got.
fn last_of(got: &Arc<Mutex<Vec<Envelope>>>, kind: &str) -> Envelope {
    let got = got.lock().unwrap();
    let last = got.iter().rfind(|envelope| envelope.kind == kind);
    last.cloned().unwrap()
}

#[test]
fn a_grant_that_is_not_stored_is_held_until_the_store_takes_it() {
    // What makes the store be asked again at the end: the UI, or home that
    // names the device on a new connection.
    for the_ui_asks in [true, false] {
        let store = Arc::new(FullSignIn::default());
        store.is_full.store(true, Ordering::SeqCst);
        let network = Arc::new(FakeNetwork::new());
        let mut relay = RelayCore::new(network.clone(), ADDRESS)
            .with_stores(store.clone(), Arc::new(MemoryLastPage::new()))
            .with_sync(SyncClient::new(memory_sync_stores()))
            .holding_unkept_grants();
        relay.outbox_interval = Duration::from_millis(10);
        let relay = Arc::new(relay);
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let welcome = Envelope::new(
            MessageId(9),
            &Welcome {
                version: PROTOCOL_VERSION,
                server_version: "1".to_owned(),
                household_name: "Home".to_owned(),
                device: Some(DeviceId("d1".to_owned())),
                person: Some(PersonId("sam".to_owned())),
                role: None,
            },
        )
        .unwrap()
        .to_json()
        .unwrap();

        block_on(async {
            // A ping that comes through shows that nothing of sync went first.
            let nothing_synced = async |server: &mut ServerEnd| {
                bridge.send(&from_ui(Ping::TYPE, 50)).await.unwrap();
                assert_eq!(text(server.recv().await).kind, Ping::TYPE);
            };
            let connect_again = async || {
                let welcomes = count_of(&got, Welcome::TYPE);
                network.cut();
                wait_until(|| relay.retry_now()).await;
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let mut server = network.take_server_end().unwrap();
                let hello = text(server.recv().await).decode::<Hello>();
                let credential = hello.unwrap().unwrap().credential;
                assert_eq!(credential, Some(Credential("new".to_owned())));
                server.send(Frame::Text(welcome.clone())).unwrap();
                wait_until(|| count_of(&got, Welcome::TYPE) > welcomes).await;
                server
            };
            let script = async {
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                bridge.send(&from_ui(ListRooms::TYPE, 7)).await.unwrap();
                let asked = text(server.recv().await).id;
                let granted = Granted {
                    credential: Credential("new".to_owned()),
                    device: DeviceId("d1".to_owned()),
                    person: Some(PersonId("sam".to_owned())),
                    role: None,
                };
                let granted = Envelope::reply(MessageId(1), asked, &granted).unwrap();
                server
                    .send(Frame::Text(granted.to_json().unwrap()))
                    .unwrap();

                // In place of the grant, as the answer to the same request.
                wait_until(|| count_of(&got, SignInNotSaved::TYPE) == 1).await;
                assert_eq!(last_of(&got, SignInNotSaved::TYPE).re, Some(MessageId(7)));
                nothing_synced(&mut server).await;
                let again = from_ui(KeepSignInAgain::TYPE, 8);
                bridge.send(&again).await.unwrap();
                assert_eq!(last_of(&got, SignInNotSaved::TYPE).re, Some(MessageId(8)));

                // A new connection signs nobody in while the store is full.
                let mut server = connect_again().await;
                let told = last_of(&got, Welcome::TYPE).decode::<Welcome>();
                let told = told.unwrap().unwrap();
                assert_eq!((told.device, told.person), (None, None));
                nothing_synced(&mut server).await;
                assert_eq!(count_of(&got, Granted::TYPE), 0);

                store.is_full.store(false, Ordering::SeqCst);
                let mut server = if the_ui_asks {
                    let again = from_ui(KeepSignInAgain::TYPE, 9);
                    bridge.send(&again).await.unwrap();
                    let granted = last_of(&got, Granted::TYPE);
                    assert_eq!(granted.re, Some(MessageId(9)));
                    server
                } else {
                    let server = connect_again().await;
                    let told = last_of(&got, Welcome::TYPE).decode::<Welcome>();
                    assert!(told.unwrap().unwrap().device.is_some());
                    server
                };
                assert!(text(server.recv().await).is::<Follow>());
                assert!(lock(&relay.state).signed_in);
                let kept = store.kept().await.unwrap().unwrap();
                assert_eq!(kept.credential, Credential("new".to_owned()));
                // Nothing is held any more.
                let again = from_ui(KeepSignInAgain::TYPE, 10);
                assert!(bridge.send(&again).await.is_err());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }
}

#[test]
fn a_grant_that_was_kept_late_signs_in_no_later_connection() {
    let network = Arc::new(FakeNetwork::new());
    let mut relay = RelayCore::new(network.clone(), ADDRESS)
        .with_sync(SyncClient::new(memory_sync_stores()))
        .holding_unkept_grants();
    relay.outbox_interval = Duration::from_millis(5);
    let relay = Arc::new(relay);
    let bridge = Bridge::new(relay.clone());
    let got = collect(&bridge);
    let granted = Granted {
        credential: Credential("new".to_owned()),
        device: DeviceId("d1".to_owned()),
        person: None,
        role: None,
    };
    // It was kept just as the connection before was lost.
    lock(&relay.state).grant_kept_late = Envelope::new(MessageId(1), &granted).ok();
    block_on(async {
        let script = async {
            wait_until(|| lock(&relay.state).ready.is_some()).await;
            let mut server = network.take_server_end().unwrap();
            assert_eq!(text(server.recv().await).kind, "session.hello");
            // Several steps, before and after home says that it knows nobody.
            Delay::new(Duration::from_millis(50)).await;
            assert!(!lock(&relay.state).signed_in);
            let welcome = r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#;
            server.send(Frame::Text(welcome.to_owned())).unwrap();
            wait_until(|| count_of(&got, Welcome::TYPE) == 1).await;
            Delay::new(Duration::from_millis(50)).await;
            assert!(!lock(&relay.state).signed_in);
            bridge.send(&from_ui(Ping::TYPE, 2)).await.unwrap();
            assert_eq!(text(server.recv().await).kind, Ping::TYPE);
        };
        run_until_done(relay.run(bridge.ui()), script).await;
    });
}

/// Gives these answers, one for each time it is asked.
struct Answers(Mutex<Vec<bool>>);

#[async_trait::async_trait]
impl ConnectCheck for Answers {
    async fn may_connect(&self) -> bool {
        self.0.lock().unwrap().remove(0)
    }
}

#[test]
fn a_program_that_may_not_connect_says_no_hello_and_never_tries_again() {
    for (answers, dials) in [(vec![false], false), (vec![true, false], true)] {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), ADDRESS)
                .retrying_start_address()
                .with_connect_check(Arc::new(Answers(Mutex::new(answers)))),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        block_on(async {
            // It ends by itself, where it would else try again.
            relay.run(bridge.ui()).await;
            let server = network.take_server_end();
            assert_eq!(server.is_some(), dials);
            if let Some(mut server) = server {
                assert!(server.recv().await.is_none());
            }
        });
        assert_eq!(count_of(&got, ConnectFailed::TYPE), 1);
    }
}
