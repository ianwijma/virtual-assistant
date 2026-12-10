//! The Heem app (desktop and Android): the page talks to the bridge, and the
//! bridge to the real relay core, which talks to the server over a TLS
//! connection pinned to the server's key. A fake core that answers by rules
//! stands in for screenshot walks (`HEEM_CLIENT_WALK`) and for
//! `HEEM_CLIENT_FAKE=1`.

mod fake_core;
mod storage;
mod stored_server;

use std::error::Error;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use fake_core::FakeCore;
use heem_bridge::Bridge;
use heem_bridge::native_network::PinnedNetwork;
use heem_bridge::relay::{RelayCore, connection_url};
use heem_core::fakes::reference_conversation;
use heem_core::ports::PortError;
use heem_core::ports::network::{Connection, Network};
use heem_protocol::ids::Credential;
use storage::DeviceStore;
use stored_server::StoredServer;
use tauri::{App, Manager, WebviewUrl, WebviewWindowBuilder};

/// The page, for `HEEM_CLIENT_WALK`: the page walks itself through the
/// screens, for screenshots. Empty or `1` is the plain walk, anything else
/// names a variant, such as `refused` or `household`.
fn page() -> String {
    match std::env::var("HEEM_CLIENT_WALK") {
        Err(_) => "index.html".to_owned(),
        Ok(walk) if walk.is_empty() || walk == "1" => "index.html?walk".to_owned(),
        Ok(walk) => format!("index.html?walk={walk}"),
    }
}

/// Whether the fake core answers: for a walk, or when asked for.
fn use_fake_core() -> bool {
    std::env::var_os("HEEM_CLIENT_WALK").is_some()
        || std::env::var("HEEM_CLIENT_FAKE").is_ok_and(|value| value == "1")
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The bridge in front of the fake core.
fn fake_bridge() -> Bridge {
    let run = futures::executor::block_on(reference_conversation())
        .expect("the reference conversation runs");
    Bridge::new(Arc::new(FakeCore::new(run.steps)))
}

/// The pinned network, which tells the host after every connection it made.
struct KeepingNetwork {
    inner: Arc<PinnedNetwork>,
    on_connected: Box<dyn Fn() + Send + Sync>,
}

#[async_trait::async_trait]
impl Network for KeepingNetwork {
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
        let connection = self.inner.connect(address).await?;
        (self.on_connected)();
        Ok(connection)
    }
}

/// The pin for a server the page chose. A fingerprint from the page wins. The
/// stored address without one keeps its stored pin; a new address starts with
/// none (trust on first use).
fn chosen_pin(stored: &StoredServer, address: &str, fingerprint: Option<String>) -> Option<String> {
    match fingerprint {
        Some(fingerprint) => Some(fingerprint),
        None if stored.address == address => stored.pin.clone(),
        None => None,
    }
}

/// The credential a connection keeps: the stored one, when the address and the
/// verified key are the ones it was stored with. Never for another key.
fn credential_to_keep(
    saved: &StoredServer,
    address: &str,
    verified_key: Option<&str>,
) -> Option<String> {
    if saved.address == address && saved.pin.is_some() && saved.pin.as_deref() == verified_key {
        saved.credential.clone()
    } else {
        None
    }
}

/// Opens the device store in the app data folder, creating the folder first.
fn open_device_store(data_dir: &Path) -> Result<Arc<DeviceStore>, Box<dyn Error>> {
    std::fs::create_dir_all(data_dir)?;
    let store = DeviceStore::open(data_dir.join("device.sqlite")).map_err(|e| e.to_string())?;
    Ok(Arc::new(store))
}

/// The bridge in front of the real relay core. With a `server.json`, it
/// connects to that server at once, with its pin and credential. Without,
/// it waits for the page's `session.connect`. It keeps the address and pin
/// in `server.json` after the first successful connection, and the
/// credential when the server grants it.
fn relay_bridge(app: &App) -> Result<Bridge, Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    let file = stored_server::path(&data_dir);
    let store = open_device_store(&data_dir)?;
    let stored = stored_server::read(&file);

    let pinned = Arc::new(PinnedNetwork::new(
        stored.as_ref().and_then(|server| server.pin.clone()),
    ));
    // The server the page chose last, and the last one written to disk. The
    // stored one stays until another server has actually connected, so a failed
    // connect to another address does not lose it.
    let kept = Arc::new(Mutex::new(stored.clone().unwrap_or_default()));
    let saved = Arc::new(Mutex::new(stored.clone().unwrap_or_default()));
    // The first successful connection has shown the server's key: keep the
    // address and the pin, before any credential is granted.
    let network = Arc::new(KeepingNetwork {
        inner: pinned.clone(),
        on_connected: {
            let pinned = pinned.clone();
            let kept = kept.clone();
            let saved = saved.clone();
            let file = file.clone();
            Box::new(move || {
                let mut server = lock(&kept);
                let mut saved = lock(&saved);
                server.pin = pinned.pinned();
                server.credential =
                    credential_to_keep(&saved, &server.address, server.pin.as_deref());
                match stored_server::write(&file, &server) {
                    Ok(()) => *saved = server.clone(),
                    Err(error) => eprintln!("heem: could not keep server.json: {error}"),
                }
            })
        },
    });
    let core = match &stored {
        Some(server) => {
            let core = RelayCore::new(network.clone(), connection_url(&server.address));
            match &server.credential {
                Some(credential) => core.with_credential(
                    connection_url(&server.address),
                    server.pin.clone(),
                    Credential(credential.clone()),
                ),
                None => core,
            }
        }
        None => RelayCore::waiting(network.clone()),
    };
    // The relay keeps the sign-in and the last page in the device store.
    let core = core.with_stores(store.clone(), store.clone());
    // A credential goes only with the key it was granted under.
    let core = core.with_connection_key({
        let pinned = pinned.clone();
        move || pinned.pinned()
    });

    // The page chose a server: pin its key (none: trust the first connection).
    core.on_connect({
        let pinned = pinned.clone();
        let kept = kept.clone();
        let saved = saved.clone();
        move |connect| {
            let mut server = lock(&kept);
            let pin = chosen_pin(
                &lock(&saved),
                &connect.address,
                connect.server_key_fingerprint.clone(),
            );
            pinned.set_pinned(pin.clone());
            // The one stored server is replaced by another address or key:
            // its credential goes with it.
            if server.address != connect.address || server.pin != pin {
                server.credential = None;
            }
            server.address = connect.address.clone();
            server.pin = pin;
        }
    });
    // The server granted a credential: keep it with the address and the pin.
    core.on_credential({
        let kept = kept.clone();
        let saved = saved.clone();
        move |credential| {
            let mut server = lock(&kept);
            server.pin = pinned.pinned();
            server.credential = Some(credential.0.clone());
            match stored_server::write(&file, &server) {
                Ok(()) => *lock(&saved) = server.clone(),
                Err(error) => eprintln!("heem: could not keep server.json: {error}"),
            }
        }
    });

    let core = Arc::new(core);
    let bridge = Bridge::new(core.clone());
    let ui = bridge.ui();
    tauri::async_runtime::spawn(async move { core.run(ui).await });
    Ok(bridge)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let page = page();
    let fake = use_fake_core();

    tauri::Builder::default()
        .plugin(heem_bridge::tauri::plugin())
        .setup(move |app| {
            let bridge = if fake {
                fake_bridge()
            } else {
                relay_bridge(app)?
            };
            heem_bridge::tauri::attach(app.handle(), bridge);
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.into()));
            #[cfg(desktop)]
            let window = window
                .title("Heem")
                .inner_size(960.0, 640.0)
                .decorations(true);
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            heem_bridge::tauri::bridge_send,
            heem_bridge::tauri::bridge_ready,
            heem_bridge::tauri::bridge_closed
        ])
        .run(tauri::generate_context!())
        .expect("error while running Heem");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored() -> StoredServer {
        StoredServer {
            address: "home.local:8443".to_owned(),
            pin: Some("old-pin".to_owned()),
            credential: None,
        }
    }

    #[test]
    fn a_known_address_without_fingerprint_keeps_its_pin() {
        let pin = chosen_pin(&stored(), "home.local:8443", None);
        assert_eq!(pin.as_deref(), Some("old-pin"));
    }

    #[test]
    fn a_new_address_without_fingerprint_starts_unpinned() {
        assert_eq!(chosen_pin(&stored(), "other.local:8443", None), None);
    }

    #[test]
    fn a_failed_switch_and_back_keeps_the_stored_credential() {
        let saved = StoredServer {
            credential: Some("secret".to_owned()),
            ..stored()
        };
        // A connect to B failed: `saved` is untouched. Back to A, no fingerprint.
        let pin = chosen_pin(&saved, "home.local:8443", None);
        assert_eq!(pin.as_deref(), Some("old-pin"));
        let credential = credential_to_keep(&saved, "home.local:8443", pin.as_deref());
        assert_eq!(credential.as_deref(), Some("secret"));
        // A different verified key, or address, never gets it.
        assert_eq!(
            credential_to_keep(&saved, "home.local:8443", Some("x")),
            None
        );
        assert_eq!(credential_to_keep(&saved, "other:1", Some("old-pin")), None);
    }

    #[test]
    fn the_device_store_keeps_the_saved_copy_and_outbox_over_a_restart() {
        use futures::executor::block_on;
        use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
        use heem_protocol::sync::{Change, LogEvent};

        let dir = tempfile::tempdir().unwrap();
        let store = open_device_store(dir.path()).unwrap();
        let stores = store.sync_stores();
        for id in ["c1", "c2"] {
            block_on(stores.outbox.add(Change {
                change: ChangeId(id.to_owned()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                kind: "list.item_added".to_owned(),
                data: serde_json::json!({ "id": id }),
            }))
            .unwrap();
        }
        let event = LogEvent {
            seq: Seq(1),
            kind: "list.item_added".to_owned(),
            record_key: None,
            by: None,
            at: Timestamp(1),
            data: serde_json::json!({}),
        };
        block_on(stores.saved_events.save(&LogId::Household, vec![event])).unwrap();
        block_on(stores.read_positions.set(&LogId::Household, Seq(1))).unwrap();
        drop(stores);
        drop(store);

        let store = open_device_store(dir.path()).unwrap();
        let stores = store.sync_stores();
        let waiting = block_on(stores.outbox.waiting()).unwrap();
        let ids: Vec<_> = waiting.iter().map(|c| c.change.0.as_str()).collect();
        assert_eq!(ids, ["c1", "c2"]);
        let saved = block_on(stores.saved_events.after(&LogId::Household, Seq(0))).unwrap();
        assert_eq!(saved.len(), 1);
        let position = block_on(stores.read_positions.position(&LogId::Household)).unwrap();
        assert_eq!(position, Some(Seq(1)));
    }

    #[test]
    fn a_given_fingerprint_wins() {
        let pin = chosen_pin(&stored(), "home.local:8443", Some("new".to_owned()));
        assert_eq!(pin.as_deref(), Some("new"));
    }
}
